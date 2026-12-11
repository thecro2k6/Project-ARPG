//! Pure Rust combat health, damage, enemy telegraph lifecycle, and picking math.
//!
//! This module contains zero Bevy dependencies so all combat invariants can
//! be tested deterministically in isolation.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{EnemyArchetypeId, LootTableId};
use crate::navigation::{NavGrid2d, PlanarPoint};
use crate::targeting::{AreaShape, shape_hits_target, yaw_toward_point};

/// Provisional default maximum health for the player combatant.
pub const PLAYER_MAX_HEALTH: f32 = 100.0;

/// Provisional planar body hit radius in metres for spatial AoE/cleave checks.
pub const COMBATANT_BODY_RADIUS: f32 = 0.35;

/// Provisional planar distance threshold before replanning an approach path within the same cell.
pub const APPROACH_RETARGET_THRESHOLD: f32 = 0.75;

/// Provisional hit-flash visual feedback duration in seconds.
pub const HIT_FLASH_DURATION_SECS: f32 = 0.12;

/// Provisional attack-cue visual swing duration in seconds.
pub const ATTACK_CUE_DURATION_SECS: f32 = 0.16;

/// Provisional death presentation duration before enemy despawn in seconds.
pub const DEATH_PRESENTATION_DURATION_SECS: f32 = 0.60;

/// Maximum single-frame combat timer delta in seconds (`20 FPS` equivalent floor).
pub const MAX_COMBAT_STEP_DT_SECS: f32 = 0.05;

/// Upper bound applied to finite `action_speed_multiplier` values in combat timing.
pub const MAX_ACTION_SPEED_MULTIPLIER: f32 = 10.0;

/// Validation error returned when constructing combat, skill, or enemy configuration values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatError {
    /// Maximum health was non-finite or non-positive.
    InvalidMaxHealth(&'static str),
    /// Skill definition, shape, timing, or Evade configuration was invalid.
    InvalidSkillConfig(&'static str),
    /// Enemy AI/combat configuration radii, speed, timings, or shape was invalid.
    InvalidEnemyConfig(&'static str),
}

impl fmt::Display for CombatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxHealth(msg) => write!(f, "invalid max health: {msg}"),
            Self::InvalidSkillConfig(msg) => write!(f, "invalid skill config: {msg}"),
            Self::InvalidEnemyConfig(msg) => write!(f, "invalid enemy config: {msg}"),
        }
    }
}

impl std::error::Error for CombatError {}

/// Outcome classification produced by [`Health::apply_damage`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DamageStatus {
    /// Damage was valid and reduced living health.
    Applied,
    /// Damage was finite `0.0`; health remained unchanged.
    ZeroDamage,
    /// Target was already dead; no further damage or death transition occurred.
    AlreadyDead,
    /// Damage was negative or non-finite (`NaN` / `±inf`) and was safely ignored.
    InvalidAmount,
}

/// Deterministic result of applying damage to [`Health`].
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DamageResult {
    /// Classification of the damage application attempt.
    pub status: DamageStatus,
    /// Non-negative finite health points removed (`0.0` if rejected or already dead).
    pub applied_amount: f32,
    /// Resulting clamped current health after the operation.
    pub remaining_health: f32,
    /// `true` exclusively on the hit that transitions health from alive (`> 0`) to dead (`0`).
    pub became_dead: bool,
}

impl DamageResult {
    /// Returns `true` when positive damage was actually applied to a living combatant.
    #[must_use]
    pub const fn was_applied(&self) -> bool {
        matches!(self.status, DamageStatus::Applied)
    }
}

/// Validated combatant health pool strictly bounded inside `0.0..=maximum`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Health {
    current: f32,
    maximum: f32,
}

impl Health {
    /// Constructs a full health pool after validating finite positive `max_health`.
    pub fn new(max_health: f32) -> Result<Self, CombatError> {
        if !max_health.is_finite() || max_health <= 0.0 {
            return Err(CombatError::InvalidMaxHealth(
                "max_health must be finite and greater than zero",
            ));
        }

        Ok(Self {
            current: max_health,
            maximum: max_health,
        })
    }

    /// Returns current remaining health (`0.0..=maximum`).
    #[must_use]
    pub const fn current(&self) -> f32 {
        self.current
    }

    /// Returns configured maximum health (`> 0.0`).
    #[must_use]
    pub const fn maximum(&self) -> f32 {
        self.maximum
    }

    /// Returns normalized remaining health fraction inside `0.0..=1.0`.
    #[must_use]
    pub fn fraction(&self) -> f32 {
        if !self.maximum.is_finite() || self.maximum <= 0.0 {
            return 0.0;
        }
        (self.current / self.maximum).clamp(0.0, 1.0)
    }

    /// Returns `true` while current health is strictly positive.
    #[must_use]
    pub const fn is_alive(&self) -> bool {
        self.current > 0.0
    }

    /// Constructs a validated health pool from explicit `(current, maximum)` parts.
    ///
    /// Rejects non-finite bounds, non-positive `maximum`, negative `current`, and `current > maximum`.
    pub fn from_parts(current: f32, maximum: f32) -> Result<Self, CombatError> {
        if !maximum.is_finite() || maximum <= 0.0 {
            return Err(CombatError::InvalidMaxHealth(
                "max_health must be finite and greater than zero",
            ));
        }
        if !current.is_finite() || current < 0.0 || current > maximum {
            return Err(CombatError::InvalidMaxHealth(
                "current health must be finite and within 0.0..=max_health",
            ));
        }
        Ok(Self { current, maximum })
    }

    /// Updates maximum health cleanly without granting silent healing on gear equip.
    ///
    /// - Rejects non-finite or non-positive `new_max` without mutating state.
    /// - Dead combatants stay at `0.0` current health.
    /// - Living combatants keep their current health clamped to `<= new_max`.
    pub fn reconcile_max_health(&mut self, new_max: f32) -> Result<(), CombatError> {
        if !new_max.is_finite() || new_max <= 0.0 {
            return Err(CombatError::InvalidMaxHealth(
                "max_health must be finite and greater than zero",
            ));
        }
        self.maximum = new_max;
        if self.current <= 0.0 || !self.current.is_finite() {
            self.current = 0.0;
        } else {
            self.current = self.current.min(new_max);
        }
        Ok(())
    }

    /// Restores current health to `maximum` (used exclusively by explicit checkpoint recovery).
    pub fn restore_full(&mut self) {
        if self.maximum.is_finite() && self.maximum > 0.0 {
            self.current = self.maximum;
        }
    }

    /// Returns `true` when health has reached zero.
    #[must_use]
    pub const fn is_dead(&self) -> bool {
        self.current <= 0.0
    }

    /// Applies flat incoming damage cleanly, rejecting invalid values and preventing double death.
    pub fn apply_damage(&mut self, amount: f32) -> DamageResult {
        if !amount.is_finite() || amount < 0.0 {
            return DamageResult {
                status: DamageStatus::InvalidAmount,
                applied_amount: 0.0,
                remaining_health: self.current,
                became_dead: false,
            };
        }

        if self.is_dead() {
            self.current = 0.0;
            return DamageResult {
                status: DamageStatus::AlreadyDead,
                applied_amount: 0.0,
                remaining_health: 0.0,
                became_dead: false,
            };
        }

        if amount == 0.0 {
            return DamageResult {
                status: DamageStatus::ZeroDamage,
                applied_amount: 0.0,
                remaining_health: self.current,
                became_dead: false,
            };
        }

        let previous = self.current;
        let next = (previous - amount).max(0.0);
        let clamped_next = if next.is_finite() { next } else { 0.0 };
        let became_dead = clamped_next <= 0.0;
        self.current = if became_dead { 0.0 } else { clamped_next };

        DamageResult {
            status: DamageStatus::Applied,
            applied_amount: (previous - self.current).max(0.0),
            remaining_health: self.current,
            became_dead,
        }
    }
}

/// Phase 3 explicit combat and telegraph lifecycle states for enemies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EnemyAiState {
    /// Waiting at rest outside aggro range or stopped after player death.
    #[default]
    Idle,
    /// Navigating toward the player inside aggro/leash range.
    Chasing,
    /// Displaying a committed, non-homing ground telegraph before striking.
    Telegraphing,
    /// Executing the active strike window against the committed telegraph geometry.
    Attacking,
    /// Brief post-attack recovery window before resuming pursuit.
    Recovery,
    /// Returning along the navigation grid toward spawn after leashing.
    Returning,
    /// Defeated at zero health; permanently non-targetable and inactive.
    Dead,
}

/// Validated pure-domain configuration for an enemy archetype.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyCombatConfig {
    /// Stable archetype identifier (`enemy.<name>`).
    pub archetype_id: EnemyArchetypeId,
    /// Human-readable display name.
    pub display_name: String,
    /// Maximum enemy health (`> 0.0`).
    pub max_health: f32,
    /// Planar movement speed in metres per second (`> 0.0`).
    pub move_speed: f32,
    /// Aggro acquisition radius in metres (`> 0.0`).
    pub aggro_radius: f32,
    /// Chase leash radius from spawn home position (`>= aggro_radius`).
    pub leash_radius: f32,
    /// Approach replan distance threshold (`>= 0.0`).
    pub retarget_threshold: f32,
    /// Planar distance from player within which the enemy initiates a telegraphed attack (`> 0.0`).
    pub trigger_range: f32,
    /// Flat strike damage (`> 0.0`).
    pub damage: f32,
    /// Pre-commit readable telegraph duration in seconds (`> 0.0`).
    pub telegraph_seconds: f32,
    /// Active strike window duration in seconds (`> 0.0`).
    pub active_seconds: f32,
    /// Post-strike recovery window in seconds (`>= 0.0`).
    pub recovery_seconds: f32,
    /// Cooldown between attacks in seconds (`>= 0.0`).
    pub cooldown_seconds: f32,
    /// Spatial attack geometry locked on entering `Telegraphing`.
    pub attack_shape: AreaShape,
    /// Experience points awarded to the player strictly once when this enemy dies (`1..=100_000`).
    pub xp_reward: u32,
    /// Optional deterministic loot table rolled once on enemy death.
    pub loot_table_id: Option<LootTableId>,
}

impl EnemyCombatConfig {
    /// Validates every field of the enemy archetype configuration.
    pub fn validate(&self) -> Result<(), CombatError> {
        if self.display_name.trim().is_empty() {
            return Err(CombatError::InvalidEnemyConfig(
                "display_name must not be empty",
            ));
        }
        if !self.max_health.is_finite() || self.max_health <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "max_health must be finite and greater than zero",
            ));
        }
        if !self.move_speed.is_finite() || self.move_speed <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "move_speed must be finite and greater than zero",
            ));
        }
        if !self.aggro_radius.is_finite() || self.aggro_radius <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "aggro_radius must be finite and greater than zero",
            ));
        }
        if !self.leash_radius.is_finite() || self.leash_radius < self.aggro_radius {
            return Err(CombatError::InvalidEnemyConfig(
                "leash_radius must be finite and >= aggro_radius",
            ));
        }
        if !self.retarget_threshold.is_finite() || self.retarget_threshold < 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "retarget_threshold must be finite and non-negative",
            ));
        }
        if !self.trigger_range.is_finite() || self.trigger_range <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "trigger_range must be finite and greater than zero",
            ));
        }
        if !self.damage.is_finite() || self.damage <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "damage must be finite and greater than zero",
            ));
        }
        if !self.telegraph_seconds.is_finite() || self.telegraph_seconds <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "telegraph_seconds must be finite and greater than zero",
            ));
        }
        if !self.active_seconds.is_finite() || self.active_seconds <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "active_seconds must be finite and greater than zero",
            ));
        }
        if !self.recovery_seconds.is_finite() || self.recovery_seconds < 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "recovery_seconds must be finite and non-negative",
            ));
        }
        if !self.cooldown_seconds.is_finite() || self.cooldown_seconds < 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "cooldown_seconds must be finite and non-negative",
            ));
        }
        if self.xp_reward == 0 || self.xp_reward > 100_000 {
            return Err(CombatError::InvalidEnemyConfig(
                "xp_reward must be within 1..=100000",
            ));
        }
        self.attack_shape.validate()?;
        Ok(())
    }

    /// Creates the provisional **Ashen Stalker** (`enemy.ashen_stalker`) baseline config.
    #[must_use]
    pub fn ashen_stalker() -> Self {
        Self {
            archetype_id: static_enemy_id("enemy.ashen_stalker"),
            display_name: "Ashen Stalker".to_owned(),
            max_health: 50.0,
            move_speed: 2.8,
            aggro_radius: 9.0,
            leash_radius: 18.0,
            retarget_threshold: APPROACH_RETARGET_THRESHOLD,
            trigger_range: 1.75,
            damage: 8.0,
            telegraph_seconds: 0.55,
            active_seconds: 0.12,
            recovery_seconds: 0.45,
            cooldown_seconds: 1.10,
            attack_shape: AreaShape::MeleeSector {
                range: 1.9,
                half_angle_radians: 55.0_f32.to_radians(),
            },
            xp_reward: 60,
            loot_table_id: Some(static_loot_id("loot.ashen_stalker")),
        }
    }

    /// Creates the provisional **Ashen Mauler** (`enemy.ashen_mauler`) heavier variant config.
    #[must_use]
    pub fn ashen_mauler() -> Self {
        Self {
            archetype_id: static_enemy_id("enemy.ashen_mauler"),
            display_name: "Ashen Mauler".to_owned(),
            max_health: 75.0,
            move_speed: 2.3,
            aggro_radius: 9.5,
            leash_radius: 18.0,
            retarget_threshold: APPROACH_RETARGET_THRESHOLD,
            trigger_range: 2.20,
            damage: 14.0,
            telegraph_seconds: 0.85,
            active_seconds: 0.14,
            recovery_seconds: 0.60,
            cooldown_seconds: 1.65,
            attack_shape: AreaShape::MeleeCapsule {
                range: 2.4,
                half_width: 0.85,
            },
            xp_reward: 110,
            loot_table_id: Some(static_loot_id("loot.ashen_mauler")),
        }
    }
}

fn static_enemy_id(raw: &str) -> EnemyArchetypeId {
    match EnemyArchetypeId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in enemy ID '{raw}': {err}"),
    }
}

fn static_loot_id(raw: &str) -> LootTableId {
    match LootTableId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in loot table ID '{raw}': {err}"),
    }
}

/// Outcome emitted by stepping an [`EnemyCombatRuntime`] for one frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnemyLifecycleOutcome {
    /// AI state before this update.
    pub state_before: EnemyAiState,
    /// AI state after this update.
    pub state_after: EnemyAiState,
    /// `true` on the tick the enemy entered `Telegraphing` and locked its geometry.
    pub entered_telegraph: bool,
    /// `true` at most once per telegraph/attack cycle when spatial hit validation must run.
    pub resolve_strike: bool,
}

/// Mutable combat, telegraph, and leash state for one enemy combatant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnemyCombatRuntime {
    /// Current AI lifecycle phase.
    pub state: EnemyAiState,
    /// Anchor spawn position used for leash and `Returning` navigation.
    pub home_position: PlanarPoint,
    /// Remaining seconds in `Telegraphing`, `Attacking`, or `Recovery`.
    pub phase_remaining: f32,
    /// Remaining attack cooldown in seconds.
    pub cooldown_remaining: f32,
    /// Locked planar origin where the committed telegraph began (no homing after commit).
    pub committed_origin: PlanarPoint,
    /// Locked planar yaw where the committed telegraph began (no homing after commit).
    pub committed_yaw: f32,
    /// Locked spatial geometry for the active telegraph/strike.
    pub committed_shape: AreaShape,
    /// Single-resolution guard ensuring one strike fires per `Telegraphing -> Attacking` cycle.
    pub has_resolved_strike: bool,
}

impl EnemyCombatRuntime {
    /// Creates a new idle enemy runtime anchored at `home_position`.
    #[must_use]
    pub const fn new(home_position: PlanarPoint, initial_shape: AreaShape) -> Self {
        Self {
            state: EnemyAiState::Idle,
            home_position,
            phase_remaining: 0.0,
            cooldown_remaining: 0.0,
            committed_origin: home_position,
            committed_yaw: 0.0,
            committed_shape: initial_shape,
            has_resolved_strike: false,
        }
    }

    /// Resets active timers and marks the enemy permanently [`EnemyAiState::Dead`].
    pub fn mark_dead(&mut self) {
        self.state = EnemyAiState::Dead;
        self.phase_remaining = 0.0;
        self.cooldown_remaining = 0.0;
        self.has_resolved_strike = false;
    }

    /// Evaluates AI state transitions and advances telegraph/attack/recovery/cooldown timers.
    ///
    /// Note: once [`EnemyAiState::Telegraphing`] begins, `committed_origin` and `committed_yaw`
    /// are locked until the cycle completes, preventing unfair post-commit homing.
    pub fn step_lifecycle(
        &mut self,
        dt_seconds: f32,
        enemy_alive: bool,
        enemy_pos: PlanarPoint,
        enemy_yaw: f32,
        player_alive: bool,
        player_pos: PlanarPoint,
        config: &EnemyCombatConfig,
    ) -> EnemyLifecycleOutcome {
        let state_before = self.state;
        let mut outcome = EnemyLifecycleOutcome {
            state_before,
            state_after: state_before,
            entered_telegraph: false,
            resolve_strike: false,
        };

        if !enemy_alive || self.state == EnemyAiState::Dead {
            self.mark_dead();
            outcome.state_after = EnemyAiState::Dead;
            return outcome;
        }

        let dt = sanitize_combat_dt(dt_seconds);
        if dt > 0.0 && self.cooldown_remaining > 0.0 {
            self.cooldown_remaining = (self.cooldown_remaining - dt).max(0.0);
        }

        if !player_alive || !enemy_pos.is_finite() || !player_pos.is_finite() {
            if !matches!(self.state, EnemyAiState::Idle | EnemyAiState::Returning) {
                self.phase_remaining = 0.0;
                self.has_resolved_strike = false;
                self.state = if enemy_pos.distance(self.home_position) <= 0.45 {
                    EnemyAiState::Idle
                } else {
                    EnemyAiState::Returning
                };
            }
            outcome.state_after = self.state;
            return outcome;
        }

        let dist_to_player = enemy_pos.distance(player_pos);
        let dist_from_home = enemy_pos.distance(self.home_position);

        match self.state {
            EnemyAiState::Dead => {}
            EnemyAiState::Idle => {
                if dist_to_player <= config.aggro_radius {
                    if dist_to_player <= config.trigger_range && self.cooldown_remaining <= 0.0 {
                        self.begin_telegraph(enemy_pos, player_pos, enemy_yaw, config);
                        outcome.entered_telegraph = true;
                    } else {
                        self.state = EnemyAiState::Chasing;
                    }
                }
            }
            EnemyAiState::Chasing => {
                if dist_from_home > config.leash_radius || dist_to_player > config.leash_radius {
                    self.state = EnemyAiState::Returning;
                } else if dist_to_player <= config.trigger_range && self.cooldown_remaining <= 0.0 {
                    self.begin_telegraph(enemy_pos, player_pos, enemy_yaw, config);
                    outcome.entered_telegraph = true;
                }
            }
            EnemyAiState::Returning => {
                if dist_to_player <= config.aggro_radius
                    && dist_from_home <= config.leash_radius * 0.75
                {
                    self.state = EnemyAiState::Chasing;
                } else if dist_from_home <= 0.45 {
                    self.state = EnemyAiState::Idle;
                }
            }
            EnemyAiState::Telegraphing => {
                if dt > 0.0 {
                    self.phase_remaining = (self.phase_remaining - dt).max(0.0);
                    if self.phase_remaining <= 0.0 {
                        self.state = EnemyAiState::Attacking;
                        self.phase_remaining = config.active_seconds;
                        if !self.has_resolved_strike {
                            self.has_resolved_strike = true;
                            outcome.resolve_strike = true;
                        }
                    }
                }
            }
            EnemyAiState::Attacking => {
                if dt > 0.0 {
                    self.phase_remaining = (self.phase_remaining - dt).max(0.0);
                    if self.phase_remaining <= 0.0 {
                        self.cooldown_remaining = config.cooldown_seconds;
                        if config.recovery_seconds > 0.0 {
                            self.state = EnemyAiState::Recovery;
                            self.phase_remaining = config.recovery_seconds;
                        } else {
                            self.state = EnemyAiState::Chasing;
                            self.phase_remaining = 0.0;
                        }
                    }
                }
            }
            EnemyAiState::Recovery => {
                if dt > 0.0 {
                    self.phase_remaining = (self.phase_remaining - dt).max(0.0);
                    if self.phase_remaining <= 0.0 {
                        if dist_from_home > config.leash_radius
                            || dist_to_player > config.leash_radius
                        {
                            self.state = EnemyAiState::Returning;
                        } else {
                            self.state = EnemyAiState::Chasing;
                        }
                    }
                }
            }
        }

        outcome.state_after = self.state;
        outcome
    }

    /// Evaluates whether the committed strike geometry hits a living target at `target_pos`
    /// (respecting explicit `target_invulnerable` flag — `false` in Phase 3 Evade).
    #[must_use]
    pub fn committed_strike_hits_target(
        &self,
        target_pos: PlanarPoint,
        target_radius: f32,
        target_invulnerable: bool,
    ) -> bool {
        if target_invulnerable {
            return false;
        }
        shape_hits_target(
            self.committed_origin,
            self.committed_yaw,
            target_pos,
            target_radius,
            self.committed_shape,
        )
    }

    fn begin_telegraph(
        &mut self,
        enemy_pos: PlanarPoint,
        player_pos: PlanarPoint,
        fallback_yaw: f32,
        config: &EnemyCombatConfig,
    ) {
        self.state = EnemyAiState::Telegraphing;
        self.phase_remaining = config.telegraph_seconds;
        self.committed_origin = enemy_pos;
        self.committed_yaw = yaw_toward_point(enemy_pos, player_pos, fallback_yaw);
        self.committed_shape = config.attack_shape;
        self.has_resolved_strike = false;
    }
}

/// Sanitizes an action-speed multiplier to `[0.0, MAX_ACTION_SPEED_MULTIPLIER]`.
#[must_use]
pub fn sanitize_action_speed_multiplier(multiplier: f32) -> f32 {
    if multiplier.is_finite() && multiplier > 0.0 {
        multiplier.min(MAX_ACTION_SPEED_MULTIPLIER)
    } else {
        0.0
    }
}

/// Clamps a combat frame timestep into `[0.0, MAX_COMBAT_STEP_DT_SECS]`.
#[must_use]
pub fn sanitize_combat_dt(dt_seconds: f32) -> f32 {
    if dt_seconds.is_finite() && dt_seconds > 0.0 {
        dt_seconds.min(MAX_COMBAT_STEP_DT_SECS)
    } else {
        0.0
    }
}

/// Returns `true` when planar distance between `attacker` and `target` is within `range`.
#[must_use]
pub fn is_within_melee_range(attacker: PlanarPoint, target: PlanarPoint, range: f32) -> bool {
    if !attacker.is_finite() || !target.is_finite() || !range.is_finite() || range <= 0.0 {
        return false;
    }
    attacker.distance_squared(target) <= range * range
}

/// Returns `true` when an approach route should be replanned for a moving combat target.
///
/// Avoids running A* every frame by replanning only when there is no prior goal, the
/// target enters a new [`NavGrid2d`] cell, or the target moves past `threshold`.
#[must_use]
pub fn needs_approach_retarget(
    target_pos: PlanarPoint,
    last_goal: Option<PlanarPoint>,
    grid: &NavGrid2d,
    threshold: f32,
) -> bool {
    if !target_pos.is_finite() {
        return false;
    }

    let Some(prev) = last_goal else {
        return true;
    };

    let prev_cell = grid.world_to_cell(prev);
    let next_cell = grid.world_to_cell(target_pos);
    if prev_cell != next_cell {
        return true;
    }

    let safe_threshold = if threshold.is_finite() && threshold >= 0.0 {
        threshold
    } else {
        APPROACH_RETARGET_THRESHOLD
    };
    prev.distance_squared(target_pos) >= safe_threshold * safe_threshold
}

/// Intersects a 3D ray with a sphere proxy and returns the nearest non-negative distance along the ray.
///
/// Rejects non-finite vectors, degenerate ray directions, and non-positive sphere radii.
#[must_use]
pub fn ray_sphere_intersection(
    ray_origin: [f32; 3],
    ray_direction: [f32; 3],
    sphere_center: [f32; 3],
    sphere_radius: f32,
) -> Option<f32> {
    if !ray_origin.iter().all(|v| v.is_finite())
        || !ray_direction.iter().all(|v| v.is_finite())
        || !sphere_center.iter().all(|v| v.is_finite())
        || !sphere_radius.is_finite()
        || sphere_radius <= 0.0
    {
        return None;
    }

    let dir_len_sq = ray_direction[0] * ray_direction[0]
        + ray_direction[1] * ray_direction[1]
        + ray_direction[2] * ray_direction[2];
    if !dir_len_sq.is_finite() || dir_len_sq <= 1e-12 {
        return None;
    }
    let inv_len = 1.0 / dir_len_sq.sqrt();
    let dir = [
        ray_direction[0] * inv_len,
        ray_direction[1] * inv_len,
        ray_direction[2] * inv_len,
    ];

    let oc = [
        ray_origin[0] - sphere_center[0],
        ray_origin[1] - sphere_center[1],
        ray_origin[2] - sphere_center[2],
    ];
    let b = oc[0] * dir[0] + oc[1] * dir[1] + oc[2] * dir[2];
    let c = oc[0] * oc[0] + oc[1] * oc[1] + oc[2] * oc[2] - sphere_radius * sphere_radius;
    let discriminant = b * b - c;
    if !discriminant.is_finite() || discriminant < 0.0 {
        return None;
    }

    let sqrt_d = discriminant.sqrt();
    let t1 = -b - sqrt_d;
    if t1.is_finite() && t1 >= 0.0 {
        return Some(t1);
    }

    let t2 = -b + sqrt_d;
    if t2.is_finite() && t2 >= 0.0 {
        return Some(t2);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::navigation::NavGridConfig;

    #[test]
    fn health_construction_validates_bounds_and_rejects_invalid_max() -> Result<(), CombatError> {
        assert_eq!(
            Health::new(0.0),
            Err(CombatError::InvalidMaxHealth(
                "max_health must be finite and greater than zero"
            ))
        );
        assert!(Health::new(-10.0).is_err());
        assert!(Health::new(f32::NAN).is_err());
        assert!(Health::new(f32::INFINITY).is_err());
        assert!(Health::new(f32::NEG_INFINITY).is_err());

        let health = Health::new(PLAYER_MAX_HEALTH)?;
        assert_eq!(health.current(), 100.0);
        assert_eq!(health.maximum(), 100.0);
        assert!((health.fraction() - 1.0).abs() < 1e-6);
        assert!(health.is_alive());
        assert!(!health.is_dead());
        Ok(())
    }

    #[test]
    fn damage_clamps_to_zero_and_reports_lethal_transition_once() -> Result<(), CombatError> {
        let mut health = Health::new(20.0)?;
        let hit1 = health.apply_damage(12.0);
        assert!(hit1.was_applied());
        assert_eq!(hit1.applied_amount, 12.0);
        assert_eq!(hit1.remaining_health, 8.0);
        assert!(!hit1.became_dead);
        assert!(health.is_alive());

        let lethal = health.apply_damage(15.0);
        assert!(lethal.was_applied());
        assert_eq!(lethal.applied_amount, 8.0);
        assert_eq!(lethal.remaining_health, 0.0);
        assert!(lethal.became_dead);
        assert!(health.is_dead());

        let posthumous = health.apply_damage(12.0);
        assert!(!posthumous.was_applied());
        assert_eq!(posthumous.status, DamageStatus::AlreadyDead);
        assert_eq!(posthumous.applied_amount, 0.0);
        assert_eq!(posthumous.remaining_health, 0.0);
        assert!(!posthumous.became_dead);
        Ok(())
    }

    #[test]
    fn zero_negative_nan_and_inf_damage_do_not_corrupt_health() -> Result<(), CombatError> {
        let mut health = Health::new(50.0)?;
        assert_eq!(health.apply_damage(0.0).status, DamageStatus::ZeroDamage);
        assert_eq!(health.current(), 50.0);

        for invalid in [-5.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let result = health.apply_damage(invalid);
            assert_eq!(result.status, DamageStatus::InvalidAmount);
            assert!(!result.was_applied());
            assert_eq!(health.current(), 50.0);
        }
        Ok(())
    }

    #[test]
    fn enemy_combat_config_rejects_invalid_values() {
        let valid = EnemyCombatConfig::ashen_stalker();
        assert!(valid.validate().is_ok());

        let mut bad_leash = valid.clone();
        bad_leash.leash_radius = 4.0;
        assert!(bad_leash.validate().is_err());

        let mut bad_telegraph = valid.clone();
        bad_telegraph.telegraph_seconds = 0.0;
        assert!(bad_telegraph.validate().is_err());

        let mut bad_damage = valid.clone();
        bad_damage.damage = -5.0;
        assert!(bad_damage.validate().is_err());

        let mut bad_xp = valid;
        bad_xp.xp_reward = 0;
        assert!(bad_xp.validate().is_err());
    }

    #[test]
    fn enemy_telegraph_commits_non_homing_geometry_and_dodging_avoids_hit() {
        let cfg = EnemyCombatConfig::ashen_stalker();
        let home = PlanarPoint::new(0.0, 0.0);
        let mut rt = EnemyCombatRuntime::new(home, cfg.attack_shape);

        // Player enters trigger range straight north (-Z) of enemy at (0, -1.5).
        let player_start = PlanarPoint::new(0.0, -1.5);
        let enter = rt.step_lifecycle(0.02, true, home, 0.0, true, player_start, &cfg);
        assert!(enter.entered_telegraph);
        assert_eq!(rt.state, EnemyAiState::Telegraphing);
        let locked_yaw = rt.committed_yaw;

        // Player steps 2.5m east (+X) before telegraph finishes -> committed_yaw must NOT track!
        let dodged_pos = PlanarPoint::new(2.5, -1.5);
        let mut resolved = false;
        for _ in 0..30 {
            let out = rt.step_lifecycle(0.05, true, home, 0.0, true, dodged_pos, &cfg);
            if out.resolve_strike {
                resolved = true;
                assert_eq!(rt.committed_yaw, locked_yaw);
                assert!(!rt.committed_strike_hits_target(dodged_pos, COMBATANT_BODY_RADIUS, false));
                // Standing at original spot WOULD have hit (no silent i-frames!).
                assert!(rt.committed_strike_hits_target(
                    player_start,
                    COMBATANT_BODY_RADIUS,
                    false
                ));
                break;
            }
        }
        assert!(resolved);
        assert_eq!(rt.state, EnemyAiState::Attacking);
    }

    #[test]
    fn enemy_lifecycle_handles_leash_returning_and_death() {
        let cfg = EnemyCombatConfig::ashen_stalker();
        let home = PlanarPoint::new(0.0, 0.0);
        let mut rt = EnemyCombatRuntime::new(home, cfg.attack_shape);

        // Chase player inside aggro.
        let out = rt.step_lifecycle(
            0.02,
            true,
            home,
            0.0,
            true,
            PlanarPoint::new(0.0, -5.0),
            &cfg,
        );
        assert_eq!(out.state_after, EnemyAiState::Chasing);

        // Exceed leash -> Returning; once back near home -> Idle.
        let leash_out = rt.step_lifecycle(
            0.02,
            true,
            PlanarPoint::new(0.0, -19.0),
            0.0,
            true,
            PlanarPoint::new(0.0, -25.0),
            &cfg,
        );
        assert_eq!(leash_out.state_after, EnemyAiState::Returning);

        let arrived_out = rt.step_lifecycle(
            0.02,
            true,
            PlanarPoint::new(0.0, -0.2),
            0.0,
            true,
            PlanarPoint::new(0.0, -25.0),
            &cfg,
        );
        assert_eq!(arrived_out.state_after, EnemyAiState::Idle);

        // Death stays Dead permanently.
        let dead_out = rt.step_lifecycle(0.02, false, home, 0.0, true, home, &cfg);
        assert_eq!(dead_out.state_after, EnemyAiState::Dead);
    }

    #[test]
    fn ray_sphere_intersection_picks_nearest_positive_hit_and_rejects_misses() {
        let hit = ray_sphere_intersection([0.0, 10.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.7);
        let Some(t) = hit else {
            panic!("expected hit against upper-body proxy sphere");
        };
        assert!((t - 8.3).abs() < 1e-4);
        assert!(
            ray_sphere_intersection([0.0, 10.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], 0.7)
                .is_none()
        );
        assert!(
            ray_sphere_intersection([0.0, 10.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0.7)
                .is_none()
        );
    }

    #[test]
    fn approach_retarget_throttles_sub_threshold_same_cell_motion() -> Result<(), CombatError> {
        let Ok(cfg) = NavGridConfig::square_centered(32.0, 0.50, 0.45, 4.0) else {
            return Err(CombatError::InvalidEnemyConfig("grid config must be valid"));
        };
        let Ok(grid) = NavGrid2d::new(cfg, Vec::new()) else {
            return Err(CombatError::InvalidEnemyConfig("grid build must succeed"));
        };

        let p0 = PlanarPoint::new(1.10, 1.10);
        assert!(needs_approach_retarget(p0, None, &grid, 0.75));
        assert!(!needs_approach_retarget(
            PlanarPoint::new(1.30, 1.30),
            Some(p0),
            &grid,
            0.75
        ));
        assert!(needs_approach_retarget(
            PlanarPoint::new(1.60, 1.10),
            Some(p0),
            &grid,
            0.75
        ));
        Ok(())
    }

    #[test]
    fn simultaneous_enemies_and_dead_entity_restrictions() {
        let stalker_cfg = EnemyCombatConfig::ashen_stalker();
        let mauler_cfg = EnemyCombatConfig::ashen_mauler();
        let player_pos = PlanarPoint::new(0.0, 0.0);

        let mut stalker_rt =
            EnemyCombatRuntime::new(PlanarPoint::new(-1.5, 0.0), stalker_cfg.attack_shape);
        let mut mauler_rt =
            EnemyCombatRuntime::new(PlanarPoint::new(1.5, 0.0), mauler_cfg.attack_shape);

        let s_enter = stalker_rt.step_lifecycle(
            0.02,
            true,
            PlanarPoint::new(-1.5, 0.0),
            0.0,
            true,
            player_pos,
            &stalker_cfg,
        );
        let m_enter = mauler_rt.step_lifecycle(
            0.02,
            true,
            PlanarPoint::new(1.5, 0.0),
            0.0,
            true,
            player_pos,
            &mauler_cfg,
        );
        assert!(s_enter.entered_telegraph);
        assert!(m_enter.entered_telegraph);

        // Both telegraph simultaneously; Stalker resolves earlier (0.55s) than Mauler (0.85s).
        let mut stalker_hit = false;
        let mut mauler_hit = false;
        for _ in 0..30 {
            if stalker_rt
                .step_lifecycle(
                    0.05,
                    true,
                    PlanarPoint::new(-1.5, 0.0),
                    0.0,
                    true,
                    player_pos,
                    &stalker_cfg,
                )
                .resolve_strike
                && stalker_rt.committed_strike_hits_target(player_pos, COMBATANT_BODY_RADIUS, false)
            {
                stalker_hit = true;
            }
            if mauler_rt
                .step_lifecycle(
                    0.05,
                    true,
                    PlanarPoint::new(1.5, 0.0),
                    0.0,
                    true,
                    player_pos,
                    &mauler_cfg,
                )
                .resolve_strike
                && mauler_rt.committed_strike_hits_target(player_pos, COMBATANT_BODY_RADIUS, false)
            {
                mauler_hit = true;
            }
        }
        assert!(stalker_hit && mauler_hit);

        // Once player is dead, living enemies stop attacking and enter Idle/Returning.
        let after_player_death = stalker_rt.step_lifecycle(
            0.02,
            true,
            PlanarPoint::new(-1.5, 0.0),
            0.0,
            false,
            player_pos,
            &stalker_cfg,
        );
        assert!(!after_player_death.resolve_strike);
        assert_eq!(after_player_death.state_after, EnemyAiState::Idle);
    }

    #[test]
    fn reconcile_max_health_never_heals_and_clamps_shrinking_cap() -> Result<(), CombatError> {
        let mut health = Health::from_parts(75.0, 100.0)?;
        health.reconcile_max_health(140.0)?;
        assert_eq!(health.maximum(), 140.0);
        assert_eq!(health.current(), 75.0);

        health.reconcile_max_health(60.0)?;
        assert_eq!(health.maximum(), 60.0);
        assert_eq!(health.current(), 60.0);

        assert!(health.reconcile_max_health(0.0).is_err());
        assert!(health.reconcile_max_health(f32::NAN).is_err());
        assert_eq!(health.maximum(), 60.0);
        assert_eq!(health.current(), 60.0);

        let mut dead = Health::from_parts(0.0, 100.0)?;
        dead.reconcile_max_health(130.0)?;
        assert_eq!(dead.current(), 0.0);
        assert_eq!(dead.maximum(), 130.0);
        Ok(())
    }
}
