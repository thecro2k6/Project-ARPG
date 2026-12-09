//! Pure Rust combat health, damage, attack timing, AI state, and picking math.
//!
//! This module contains zero Bevy dependencies so all combat invariants can
//! be tested deterministically in isolation.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::navigation::{NavGrid2d, PlanarPoint};

/// Provisional default maximum health for the player combatant.
pub const PLAYER_MAX_HEALTH: f32 = 100.0;

/// Provisional default maximum health for the Phase 2 melee enemy archetype.
pub const ENEMY_MAX_HEALTH: f32 = 50.0;

/// Provisional flat damage per completed player basic melee attack.
pub const PLAYER_BASIC_ATTACK_DAMAGE: f32 = 12.0;

/// Provisional flat damage per completed enemy basic melee attack.
pub const ENEMY_BASIC_ATTACK_DAMAGE: f32 = 5.0;

/// Provisional planar melee reach in metres for the player basic attack.
pub const PLAYER_MELEE_RANGE: f32 = 2.0;

/// Provisional planar melee reach in metres for the enemy basic attack.
pub const ENEMY_MELEE_RANGE: f32 = 1.7;

/// Provisional player basic attack wind-up duration in seconds.
pub const PLAYER_ATTACK_WIND_UP_SECS: f32 = 0.20;

/// Provisional player basic attack cooldown duration in seconds.
pub const PLAYER_ATTACK_COOLDOWN_SECS: f32 = 0.75;

/// Provisional enemy basic attack wind-up duration in seconds.
pub const ENEMY_ATTACK_WIND_UP_SECS: f32 = 0.35;

/// Provisional enemy basic attack cooldown duration in seconds.
pub const ENEMY_ATTACK_COOLDOWN_SECS: f32 = 1.20;

/// Provisional enemy aggro acquisition radius in metres.
pub const ENEMY_AGGRO_RADIUS: f32 = 9.0;

/// Provisional enemy chase leash radius in metres.
pub const ENEMY_LEASH_RADIUS: f32 = 18.0;

/// Provisional planar distance threshold before replanning an approach path within the same cell.
pub const APPROACH_RETARGET_THRESHOLD: f32 = 0.75;

/// Provisional base movement speed in metres per second for the Phase 2 melee enemy archetype.
pub const ENEMY_DEFAULT_MOVE_SPEED: f32 = 2.8;

/// Provisional hit-flash visual feedback duration in seconds.
pub const HIT_FLASH_DURATION_SECS: f32 = 0.12;

/// Provisional attack-cue visual swing duration in seconds.
pub const ATTACK_CUE_DURATION_SECS: f32 = 0.14;

/// Provisional death presentation duration before enemy despawn in seconds.
pub const DEATH_PRESENTATION_DURATION_SECS: f32 = 0.60;

/// Maximum single-frame combat timer delta in seconds (`20 FPS` equivalent floor).
pub const MAX_COMBAT_STEP_DT_SECS: f32 = 0.05;

/// Upper bound applied to finite `action_speed_multiplier` values in combat timing.
pub const MAX_ACTION_SPEED_MULTIPLIER: f32 = 10.0;

/// Validation error returned when constructing combat configuration or health values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombatError {
    /// Maximum health was non-finite or non-positive.
    InvalidMaxHealth(&'static str),
    /// Attack profile damage, range, wind-up, or cooldown was invalid.
    InvalidAttackProfile(&'static str),
    /// Enemy AI configuration radii, speed, or threshold was invalid.
    InvalidEnemyConfig(&'static str),
}

impl fmt::Display for CombatError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxHealth(msg) => write!(f, "invalid max health: {msg}"),
            Self::InvalidAttackProfile(msg) => write!(f, "invalid attack profile: {msg}"),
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

/// Validated flat-damage melee attack parameters separated from mutable attack state.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AttackProfile {
    damage: f32,
    range: f32,
    wind_up_seconds: f32,
    cooldown_seconds: f32,
}

impl AttackProfile {
    /// Creates a validated melee attack profile.
    pub fn new(
        damage: f32,
        range: f32,
        wind_up_seconds: f32,
        cooldown_seconds: f32,
    ) -> Result<Self, CombatError> {
        let profile = Self {
            damage,
            range,
            wind_up_seconds,
            cooldown_seconds,
        };
        profile.validate()?;
        Ok(profile)
    }

    /// Creates the provisional Phase 2 player basic melee attack profile.
    #[must_use]
    pub const fn player_basic() -> Self {
        Self {
            damage: PLAYER_BASIC_ATTACK_DAMAGE,
            range: PLAYER_MELEE_RANGE,
            wind_up_seconds: PLAYER_ATTACK_WIND_UP_SECS,
            cooldown_seconds: PLAYER_ATTACK_COOLDOWN_SECS,
        }
    }

    /// Creates the provisional Phase 2 enemy basic melee attack profile.
    #[must_use]
    pub const fn enemy_basic() -> Self {
        Self {
            damage: ENEMY_BASIC_ATTACK_DAMAGE,
            range: ENEMY_MELEE_RANGE,
            wind_up_seconds: ENEMY_ATTACK_WIND_UP_SECS,
            cooldown_seconds: ENEMY_ATTACK_COOLDOWN_SECS,
        }
    }

    /// Validates all profile fields for finiteness and positive/non-negative bounds.
    pub fn validate(&self) -> Result<(), CombatError> {
        if !self.damage.is_finite() || self.damage <= 0.0 {
            return Err(CombatError::InvalidAttackProfile(
                "damage must be finite and greater than zero",
            ));
        }
        if !self.range.is_finite() || self.range <= 0.0 {
            return Err(CombatError::InvalidAttackProfile(
                "range must be finite and greater than zero",
            ));
        }
        if !self.wind_up_seconds.is_finite() || self.wind_up_seconds < 0.0 {
            return Err(CombatError::InvalidAttackProfile(
                "wind_up_seconds must be finite and non-negative",
            ));
        }
        if !self.cooldown_seconds.is_finite() || self.cooldown_seconds <= 0.0 {
            return Err(CombatError::InvalidAttackProfile(
                "cooldown_seconds must be finite and greater than zero",
            ));
        }
        Ok(())
    }

    /// Returns flat attack damage per resolved strike.
    #[must_use]
    pub const fn damage(&self) -> f32 {
        self.damage
    }

    /// Returns planar melee attack range in metres.
    #[must_use]
    pub const fn range(&self) -> f32 {
        self.range
    }

    /// Returns attack wind-up duration in seconds before damage resolves.
    #[must_use]
    pub const fn wind_up_seconds(&self) -> f32 {
        self.wind_up_seconds
    }

    /// Returns recovery cooldown duration in seconds started after a strike completes.
    #[must_use]
    pub const fn cooldown_seconds(&self) -> f32 {
        self.cooldown_seconds
    }
}

/// Active timer phase of a basic melee attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AttackPhase {
    /// Not currently winding up; either cooling down or ready to start a new swing.
    #[default]
    Ready,
    /// Actively executing wind-up before delivering one discrete strike.
    WindingUp,
}

/// Result of advancing an [`AttackState`] by one frame delta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttackTickOutcome {
    /// Attack state is idle with zero cooldown remaining and ready to begin.
    Ready,
    /// Attack state is not winding up, with recovery cooldown still remaining.
    CoolingDown,
    /// Attack wind-up timer advanced and is still in progress.
    WindingUp,
    /// Attack wind-up completed on this tick; caller must validate range/target and apply damage once.
    StrikeReady,
}

/// Mutable runtime timers for a combatant's repeatable melee attack.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct AttackState {
    phase: AttackPhase,
    wind_up_remaining: f32,
    cooldown_remaining: f32,
}

impl AttackState {
    /// Constructs a ready attack state with zero cooldown and zero wind-up remaining.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            phase: AttackPhase::Ready,
            wind_up_remaining: 0.0,
            cooldown_remaining: 0.0,
        }
    }

    /// Returns current attack timer phase.
    #[must_use]
    pub const fn phase(&self) -> AttackPhase {
        self.phase
    }

    /// Returns remaining wind-up time in seconds (`0.0` when not winding up).
    #[must_use]
    pub const fn wind_up_remaining(&self) -> f32 {
        self.wind_up_remaining
    }

    /// Returns remaining cooldown time in seconds (`0.0` when ready to attack).
    #[must_use]
    pub const fn cooldown_remaining(&self) -> f32 {
        self.cooldown_remaining
    }

    /// Returns `true` while an attack wind-up is active.
    #[must_use]
    pub const fn is_winding_up(&self) -> bool {
        matches!(self.phase, AttackPhase::WindingUp)
    }

    /// Returns `true` when ready to initiate a new attack wind-up.
    #[must_use]
    pub fn is_ready(&self) -> bool {
        matches!(self.phase, AttackPhase::Ready) && self.cooldown_remaining <= 0.0
    }

    /// Begins a new attack wind-up if ready and `profile` is valid.
    pub fn try_begin_attack(&mut self, profile: &AttackProfile) -> bool {
        if profile.validate().is_err() || !self.is_ready() {
            return false;
        }
        self.phase = AttackPhase::WindingUp;
        self.wind_up_remaining = profile.wind_up_seconds();
        true
    }

    /// Cancels an active wind-up cleanly without resolving a hit or altering cooldown.
    pub fn cancel_wind_up(&mut self) {
        if matches!(self.phase, AttackPhase::WindingUp) {
            self.phase = AttackPhase::Ready;
            self.wind_up_remaining = 0.0;
        }
    }

    /// Resets wind-up and cooldown timers cleanly (for death cleanup).
    pub fn reset_all(&mut self) {
        self.phase = AttackPhase::Ready;
        self.wind_up_remaining = 0.0;
        self.cooldown_remaining = 0.0;
    }

    /// Advances wind-up or cooldown by clamped `dt_seconds` scaled by finite bounded `action_speed_multiplier`.
    ///
    /// At most one transition occurs per call so large frame spikes can never produce
    /// duplicate damage events or skip cooldown enforcement.
    pub fn tick(
        &mut self,
        dt_seconds: f32,
        action_speed_multiplier: f32,
        profile: &AttackProfile,
    ) -> AttackTickOutcome {
        let current_non_advancing = match self.phase {
            AttackPhase::WindingUp => AttackTickOutcome::WindingUp,
            AttackPhase::Ready => {
                if self.cooldown_remaining > 0.0 {
                    AttackTickOutcome::CoolingDown
                } else {
                    AttackTickOutcome::Ready
                }
            }
        };

        if profile.validate().is_err() {
            return current_non_advancing;
        }

        let dt = sanitize_combat_dt(dt_seconds);
        let speed = sanitize_action_speed_multiplier(action_speed_multiplier);
        let effective_dt = dt * speed;
        if !effective_dt.is_finite() || effective_dt <= 0.0 {
            return current_non_advancing;
        }

        match self.phase {
            AttackPhase::WindingUp => {
                self.wind_up_remaining = (self.wind_up_remaining - effective_dt).max(0.0);
                if self.wind_up_remaining <= 0.0 {
                    self.phase = AttackPhase::Ready;
                    self.wind_up_remaining = 0.0;
                    self.cooldown_remaining = profile.cooldown_seconds();
                    AttackTickOutcome::StrikeReady
                } else {
                    AttackTickOutcome::WindingUp
                }
            }
            AttackPhase::Ready => {
                if self.cooldown_remaining > 0.0 {
                    self.cooldown_remaining = (self.cooldown_remaining - effective_dt).max(0.0);
                }
                if self.cooldown_remaining > 0.0 {
                    AttackTickOutcome::CoolingDown
                } else {
                    AttackTickOutcome::Ready
                }
            }
        }
    }
}

/// Behavior states for Phase 2 melee enemies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum EnemyAiState {
    /// Waiting outside aggro range or stopped after player death/leash reset.
    #[default]
    Idle,
    /// Actively pathing toward the player inside aggro/leash range.
    Chasing,
    /// Standing within melee range to wind up and deliver basic attacks.
    Attacking,
    /// Defeated at zero health; permanently non-targetable and inactive.
    Dead,
}

/// Validated behavioral configuration for the Phase 2 melee enemy archetype.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnemyBehaviorConfig {
    aggro_radius: f32,
    leash_radius: f32,
    retarget_threshold: f32,
    move_speed: f32,
}

impl EnemyBehaviorConfig {
    /// Creates a validated enemy behavior configuration.
    pub fn new(
        aggro_radius: f32,
        leash_radius: f32,
        retarget_threshold: f32,
        move_speed: f32,
    ) -> Result<Self, CombatError> {
        let cfg = Self {
            aggro_radius,
            leash_radius,
            retarget_threshold,
            move_speed,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    /// Creates the provisional default Phase 2 melee enemy configuration.
    #[must_use]
    pub const fn enemy_default() -> Self {
        Self {
            aggro_radius: ENEMY_AGGRO_RADIUS,
            leash_radius: ENEMY_LEASH_RADIUS,
            retarget_threshold: APPROACH_RETARGET_THRESHOLD,
            move_speed: ENEMY_DEFAULT_MOVE_SPEED,
        }
    }

    /// Validates all enemy AI radii, thresholds, and movement speed.
    pub fn validate(&self) -> Result<(), CombatError> {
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
        if !self.move_speed.is_finite() || self.move_speed <= 0.0 {
            return Err(CombatError::InvalidEnemyConfig(
                "move_speed must be finite and greater than zero",
            ));
        }
        Ok(())
    }

    /// Returns aggro acquisition distance in metres.
    #[must_use]
    pub const fn aggro_radius(&self) -> f32 {
        self.aggro_radius
    }

    /// Returns chase leash distance in metres.
    #[must_use]
    pub const fn leash_radius(&self) -> f32 {
        self.leash_radius
    }

    /// Returns planar displacement threshold in metres before replanning chase paths.
    #[must_use]
    pub const fn retarget_threshold(&self) -> f32 {
        self.retarget_threshold
    }

    /// Returns base planar chase speed in metres per second.
    #[must_use]
    pub const fn move_speed(&self) -> f32 {
        self.move_speed
    }
}

impl Default for EnemyBehaviorConfig {
    fn default() -> Self {
        Self::enemy_default()
    }
}

/// Evaluates the deterministic state transition for a Phase 2 melee enemy.
#[must_use]
pub fn evaluate_enemy_ai_state(
    current: EnemyAiState,
    enemy_alive: bool,
    player_alive: bool,
    distance_to_player: f32,
    melee_range: f32,
    config: &EnemyBehaviorConfig,
) -> EnemyAiState {
    if !enemy_alive || matches!(current, EnemyAiState::Dead) {
        return EnemyAiState::Dead;
    }

    if !player_alive || !distance_to_player.is_finite() || !melee_range.is_finite() {
        return EnemyAiState::Idle;
    }

    match current {
        EnemyAiState::Dead => EnemyAiState::Dead,
        EnemyAiState::Idle => {
            if distance_to_player <= config.aggro_radius() {
                if distance_to_player <= melee_range {
                    EnemyAiState::Attacking
                } else {
                    EnemyAiState::Chasing
                }
            } else {
                EnemyAiState::Idle
            }
        }
        EnemyAiState::Chasing => {
            if distance_to_player > config.leash_radius() {
                EnemyAiState::Idle
            } else if distance_to_player <= melee_range {
                EnemyAiState::Attacking
            } else {
                EnemyAiState::Chasing
            }
        }
        EnemyAiState::Attacking => {
            if distance_to_player > config.leash_radius() {
                EnemyAiState::Idle
            } else if distance_to_player > melee_range {
                EnemyAiState::Chasing
            } else {
                EnemyAiState::Attacking
            }
        }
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

        // Subsequent hits on an already dead combatant have no effect.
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

        let zero = health.apply_damage(0.0);
        assert_eq!(zero.status, DamageStatus::ZeroDamage);
        assert_eq!(health.current(), 50.0);

        for invalid in [-5.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let result = health.apply_damage(invalid);
            assert_eq!(result.status, DamageStatus::InvalidAmount);
            assert!(!result.was_applied());
            assert!(!result.became_dead);
            assert_eq!(health.current(), 50.0);
            assert!(health.current().is_finite());
        }
        Ok(())
    }

    #[test]
    fn attack_profile_rejects_invalid_values() {
        assert!(AttackProfile::new(0.0, 2.0, 0.2, 0.75).is_err());
        assert!(AttackProfile::new(-1.0, 2.0, 0.2, 0.75).is_err());
        assert!(AttackProfile::new(f32::NAN, 2.0, 0.2, 0.75).is_err());
        assert!(AttackProfile::new(12.0, 0.0, 0.2, 0.75).is_err());
        assert!(AttackProfile::new(12.0, f32::INFINITY, 0.2, 0.75).is_err());
        assert!(AttackProfile::new(12.0, 2.0, -0.05, 0.75).is_err());
        assert!(AttackProfile::new(12.0, 2.0, f32::NAN, 0.75).is_err());
        assert!(AttackProfile::new(12.0, 2.0, 0.2, 0.0).is_err());
        assert!(AttackProfile::new(12.0, 2.0, 0.2, f32::INFINITY).is_err());
        assert!(AttackProfile::new(12.0, 2.0, 0.2, 0.75).is_ok());
    }

    #[test]
    fn wind_up_resolves_once_and_cooldown_gates_subsequent_attacks() -> Result<(), CombatError> {
        let profile = AttackProfile::new(12.0, 2.0, 0.20, 0.75)?;
        let mut state = AttackState::new();
        assert!(state.is_ready());
        assert!(state.try_begin_attack(&profile));
        assert!(state.is_winding_up());

        // Cannot start another attack while winding up.
        assert!(!state.try_begin_attack(&profile));

        // 3 * 0.05 = 0.15s: still winding up.
        for _ in 0..3 {
            assert_eq!(state.tick(0.05, 1.0, &profile), AttackTickOutcome::WindingUp);
        }

        // Next 0.05s completes 0.20s wind-up -> resolves exactly once and enters cooldown.
        assert_eq!(
            state.tick(0.05, 1.0, &profile),
            AttackTickOutcome::StrikeReady
        );
        assert!(!state.is_winding_up());
        assert!(!state.is_ready());
        assert!((state.cooldown_remaining() - 0.75).abs() < 1e-6);

        // Cooldown prevents new attacks until full 0.75s elapses (14 * 0.05 = 0.70s).
        for _ in 0..14 {
            assert_eq!(
                state.tick(0.05, 1.0, &profile),
                AttackTickOutcome::CoolingDown
            );
            assert!(!state.try_begin_attack(&profile));
        }

        // Final 0.05s completes cooldown and permits the next attack.
        assert_eq!(state.tick(0.05, 1.0, &profile), AttackTickOutcome::Ready);
        assert!(state.is_ready());
        assert!(state.try_begin_attack(&profile));
        Ok(())
    }

    #[test]
    fn action_speed_scales_attack_timing_within_bounds_without_changing_damage()
    -> Result<(), CombatError> {
        let profile = AttackProfile::new(12.0, 2.0, 0.20, 0.75)?;
        let mut state = AttackState::new();
        assert!(state.try_begin_attack(&profile));

        // Zero, negative, or NaN action speed halts attack timer progression safely.
        for zero_like in [0.0, -1.5, f32::NAN] {
            assert_eq!(
                state.tick(0.05, zero_like, &profile),
                AttackTickOutcome::WindingUp
            );
            assert!((state.wind_up_remaining() - 0.20).abs() < 1e-6);
        }

        // 2.0x action speed consumes 0.20s wind-up in two 0.05s steps (0.10s real time).
        assert_eq!(state.tick(0.05, 2.0, &profile), AttackTickOutcome::WindingUp);
        assert!((state.wind_up_remaining() - 0.10).abs() < 1e-6);
        assert_eq!(
            state.tick(0.05, 2.0, &profile),
            AttackTickOutcome::StrikeReady
        );
        // Flat attack damage stays unchanged regardless of action speed.
        assert_eq!(profile.damage(), 12.0);

        // Extreme multiplier is bounded to MAX_ACTION_SPEED_MULTIPLIER (10.0x).
        // 0.05s * 10.0 = 0.50s reduces 0.75s cooldown to 0.25s, never NaN or negative.
        assert_eq!(
            state.tick(0.05, 1_000.0, &profile),
            AttackTickOutcome::CoolingDown
        );
        assert!((state.cooldown_remaining() - 0.25).abs() < 1e-5);
        Ok(())
    }

    #[test]
    fn large_and_invalid_timesteps_never_produce_repeated_or_skipped_strikes()
    -> Result<(), CombatError> {
        let profile = AttackProfile::new(12.0, 2.0, 0.20, 0.75)?;
        let mut state = AttackState::new();
        assert!(state.try_begin_attack(&profile));

        // Invalid dt must leave wind-up untouched.
        for bad_dt in [-0.5, 0.0, f32::NAN, f32::INFINITY] {
            assert_eq!(
                state.tick(bad_dt, 1.0, &profile),
                AttackTickOutcome::WindingUp
            );
            assert!((state.wind_up_remaining() - 0.20).abs() < 1e-6);
        }

        // Giant delta clamps to MAX_COMBAT_STEP_DT_SECS (0.05s), advancing cleanly without skipping or multi-striking.
        assert_eq!(
            state.tick(25.0, 1.0, &profile),
            AttackTickOutcome::WindingUp
        );
        assert!((state.wind_up_remaining() - 0.15).abs() < 1e-6);

        // Even with boosted wind-up completion, StrikeReady fires once and enters full cooldown.
        let mut fast = AttackState::new();
        assert!(fast.try_begin_attack(&profile));
        assert_eq!(
            fast.tick(25.0, 4.0, &profile),
            AttackTickOutcome::StrikeReady
        );
        assert_eq!(
            fast.tick(25.0, 4.0, &profile),
            AttackTickOutcome::CoolingDown
        );
        Ok(())
    }

    #[test]
    fn enemy_ai_state_transitions_respect_ranges_leash_and_death() {
        let cfg = EnemyBehaviorConfig::enemy_default();
        let melee_range = ENEMY_MELEE_RANGE;

        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Idle, true, true, 12.0, melee_range, &cfg),
            EnemyAiState::Idle
        );
        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Idle, true, true, 8.5, melee_range, &cfg),
            EnemyAiState::Chasing
        );
        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Chasing, true, true, 1.5, melee_range, &cfg),
            EnemyAiState::Attacking
        );
        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Attacking, true, true, 2.5, melee_range, &cfg),
            EnemyAiState::Chasing
        );
        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Chasing, true, true, 19.0, melee_range, &cfg),
            EnemyAiState::Idle
        );
        // Player death returns living enemies to Idle; enemy death stays permanently Dead.
        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Attacking, true, false, 1.0, melee_range, &cfg),
            EnemyAiState::Idle
        );
        assert_eq!(
            evaluate_enemy_ai_state(EnemyAiState::Chasing, false, true, 1.0, melee_range, &cfg),
            EnemyAiState::Dead
        );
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
        // Behind origin must be rejected.
        assert!(
            ray_sphere_intersection([0.0, 10.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], 0.7)
                .is_none()
        );
        // Non-finite or zero radius must be rejected.
        assert!(
            ray_sphere_intersection([0.0, 10.0, 0.0], [0.0, -1.0, 0.0], [0.0, 1.0, 0.0], 0.0)
                .is_none()
        );
        assert!(
            ray_sphere_intersection(
                [f32::NAN, 10.0, 0.0],
                [0.0, -1.0, 0.0],
                [0.0, 1.0, 0.0],
                0.7
            )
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
        // Small move inside the same 0.50m cell (1.0..1.5) stays below threshold -> no replan.
        let p_same_cell = PlanarPoint::new(1.30, 1.30);
        assert!(!needs_approach_retarget(p_same_cell, Some(p0), &grid, 0.75));
        // Crossing into the adjacent cell triggers replanning.
        let p_next_cell = PlanarPoint::new(1.60, 1.10);
        assert!(needs_approach_retarget(p_next_cell, Some(p0), &grid, 0.75));
        Ok(())
    }
}
