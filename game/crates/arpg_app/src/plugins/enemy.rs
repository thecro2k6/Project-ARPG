//! Phase 3 enemy archetype spawning, readable non-homing telegraph lifecycle, navigation, and combat.

use arpg_domain::action::ActionInterruptReason;
use arpg_domain::campaign::{CampaignRuntimeState, ZoneDefinition};
use arpg_domain::combat::{
    COMBATANT_BODY_RADIUS, EnemyAiState as DomainEnemyAiState, EnemyCombatConfig,
    EnemyCombatRuntime, Health, needs_approach_retarget,
};
use arpg_domain::ids::{EncounterId, EnemyArchetypeId, EnemySpawnId};
use arpg_domain::movement::{
    MovementConfig, MovementModifiers, MovementPhase, PlanarMovementState, RetargetOutcome,
    StepOutcome, direction_to_yaw,
};
use arpg_domain::navigation::{NavGrid2d, PlanarPoint};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use std::collections::BTreeSet;

use crate::plugins::campaign::{CampaignRuntime, GameCampaignCatalog};
use crate::plugins::combat::{
    ActionAnticipationState, ApproachTracker, AttackCueMessage, AttackCueState,
    CombatDamageMessage, CombatDeathMessage, CombatTargetSelection, CombatantDead, CombatantHealth,
    CombatantVisualSpec, DeathPresentationState, Enemy, EnemyTelegraphState, GameCombatCatalog,
    HitFlashState, TargetableProxy, ashen_mauler_id, ashen_stalker_id, spawn_combatant_visuals,
};
use crate::plugins::player::{Player, PlayerActionState, PlayerMovementState};
use crate::plugins::progression::PaidEnemyXpLedger;
use crate::plugins::world::{NavWorld, ZoneScopedEntity};
use crate::plugins::{GameplaySet, SpawnSet};
use crate::states::AppState;

/// Default walkable courtyard spawn coordinates paired with distinct Phase 3 enemy variants.
#[derive(Debug, Clone)]
pub struct EnemyEncounterSlot {
    /// Stable identity for this authored enemy spawn; never derive from vector order.
    pub spawn_id: EnemySpawnId,
    /// Archetype identifier looked up in [`GameCombatCatalog`].
    pub archetype_id: EnemyArchetypeId,
    /// World-space spawn position validated against `NavWorld` before spawning.
    pub spawn_position: Vec3,
}

/// Parses a built-in stable enemy spawn identity.
#[must_use]
fn static_enemy_spawn_id(raw: &str) -> EnemySpawnId {
    match EnemySpawnId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in enemy spawn ID '{raw}': {err}"),
    }
}

/// Configurable encounter slots for the courtyard enemy variants.
#[derive(Resource, Debug, Clone)]
pub struct EnemyEncounterConfig {
    /// Ordered list of enemy variants and spawn positions.
    pub slots: Vec<EnemyEncounterSlot>,
}

impl Default for EnemyEncounterConfig {
    fn default() -> Self {
        Self {
            slots: vec![
                EnemyEncounterSlot {
                    spawn_id: static_enemy_spawn_id("spawn.courtyard_ashen_stalker"),
                    archetype_id: ashen_stalker_id(),
                    spawn_position: Vec3::new(-4.0, 0.0, -5.5),
                },
                EnemyEncounterSlot {
                    spawn_id: static_enemy_spawn_id("spawn.courtyard_ashen_mauler"),
                    archetype_id: ashen_mauler_id(),
                    spawn_position: Vec3::new(2.5, 0.0, -6.0),
                },
            ],
        }
    }
}

/// Configurable movement parameters owned by an enemy entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct EnemyMovementConfig {
    /// Underlying movement tuning parameters.
    pub config: MovementConfig,
}

impl Default for EnemyMovementConfig {
    fn default() -> Self {
        Self {
            config: MovementConfig {
                base_move_speed: EnemyCombatConfig::ashen_stalker().move_speed,
                ..MovementConfig::default()
            },
        }
    }
}

/// Runtime wrapper around pure-domain [`PlanarMovementState`] for enemy chase/return locomotion.
#[derive(Component, Debug, Clone)]
pub struct EnemyMovementState {
    /// Underlying pure-domain movement state.
    pub state: PlanarMovementState,
}

/// Validated Phase 3 archetype combat and telegraph configuration owned by an enemy entity.
#[derive(Component, Debug, Clone)]
pub struct EnemyCombatConfigComponent {
    /// Pure-domain enemy combat, range, telegraph, and leash settings.
    pub config: EnemyCombatConfig,
}

/// Mutable Phase 3 combat, telegraph commitment, and leash state for an enemy entity.
#[derive(Component, Debug, Clone, Copy)]
pub struct EnemyCombatState {
    /// Pure-domain enemy combat and telegraph runtime.
    pub runtime: EnemyCombatRuntime,
}

/// Deterministic encounter spawn index used for reproducible Phase 4 loot seeds.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct EnemyDropMeta {
    /// Stable authored identity used by persistent reward tracking.
    pub spawn_id: EnemySpawnId,
    /// Zero-based slot index from zone encounter ordering.
    pub spawn_index: u32,
}

/// ECS component mirroring the pure-domain enemy AI lifecycle state.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnemyAiState {
    /// Enemy is idle at its home position.
    Idle,
    /// Enemy is pursuing the player.
    Chasing,
    /// Enemy is returning to its authored home position.
    Returning,
    /// Enemy has committed a telegraphed attack.
    Telegraphing,
    /// Enemy is resolving its committed attack.
    Attacking,
    /// Enemy is recovering after an attack.
    Recovery,
    /// Enemy has been defeated.
    Dead,
}

impl From<DomainEnemyAiState> for EnemyAiState {
    fn from(state: DomainEnemyAiState) -> Self {
        match state {
            DomainEnemyAiState::Idle => Self::Idle,
            DomainEnemyAiState::Chasing => Self::Chasing,
            DomainEnemyAiState::Returning => Self::Returning,
            DomainEnemyAiState::Telegraphing => Self::Telegraphing,
            DomainEnemyAiState::Attacking => Self::Attacking,
            DomainEnemyAiState::Recovery => Self::Recovery,
            DomainEnemyAiState::Dead => Self::Dead,
        }
    }
}

/// Identifies which authored Phase 6 [`EncounterId`] owns this spawned enemy entity.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct EnemyEncounterMember(pub EncounterId);

/// Spawns Phase 3 courtyard enemy variants and runs AI telegraph, navigation, movement, and combat systems.
pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnemyEncounterConfig>()
            .add_systems(
                OnEnter(AppState::InWorld),
                spawn_enemies.in_set(SpawnSet::Enemies),
            )
            .add_systems(
                Update,
                update_enemy_ai_and_navigation.in_set(GameplaySet::Navigation),
            )
            .add_systems(Update, step_enemy_movement.in_set(GameplaySet::Movement))
            .add_systems(
                Update,
                resolve_enemy_combat.in_set(GameplaySet::EnemyCombat),
            );
    }
}

pub(crate) fn spawn_enemies(
    mut commands: Commands,
    nav_world: Res<NavWorld>,
    campaign_catalog: Res<GameCampaignCatalog>,
    campaign: Res<CampaignRuntime>,
    paid_xp: Res<PaidEnemyXpLedger>,
    combat_catalog: Res<GameCombatCatalog>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if !campaign_catalog.is_valid() {
        return;
    }
    let Some(zone_def) = campaign_catalog.catalog.zone(&campaign.state.current_zone) else {
        return;
    };

    spawn_enemies_for_zone(
        &mut commands,
        zone_def,
        &campaign.state,
        &paid_xp,
        &combat_catalog,
        nav_world.grid(),
        nav_world.spawn_position(),
        meshes.as_deref_mut(),
        materials.as_deref_mut(),
    );
}

/// Spawns all living uncleared and unpaid encounter enemies defined in `zone`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_enemies_for_zone(
    commands: &mut Commands,
    zone: &ZoneDefinition,
    campaign_state: &CampaignRuntimeState,
    paid_xp: &PaidEnemyXpLedger,
    combat_catalog: &GameCombatCatalog,
    nav_grid: &NavGrid2d,
    entry_position: Vec3,
    mut meshes: Option<&mut Assets<Mesh>>,
    mut materials: Option<&mut Assets<StandardMaterial>>,
) {
    let mauler_id = ashen_mauler_id();
    let mut seen_spawn_ids = BTreeSet::new();
    let mut running_spawn_index: u32 = 0;

    for enc in &zone.encounters {
        let encounter_cleared = campaign_state.cleared_encounters.contains(&enc.id);
        for slot in &enc.spawns {
            let spawn_idx = running_spawn_index;
            running_spawn_index = running_spawn_index.saturating_add(1);

            if encounter_cleared {
                continue;
            }
            if !seen_spawn_ids.insert(slot.spawn_id.clone()) {
                error!(
                    "Skipping duplicate enemy spawn identity '{}'",
                    slot.spawn_id
                );
                continue;
            }
            if paid_xp.paid_spawn_ids.contains(&slot.spawn_id) {
                info!(
                    "Skipping previously defeated enemy spawn '{}'",
                    slot.spawn_id
                );
                continue;
            }
            let Some(cfg) = combat_catalog.enemies.get(&slot.archetype_id).cloned() else {
                error!(
                    "Skipping enemy spawn: missing archetype '{}' in GameCombatCatalog",
                    slot.archetype_id
                );
                continue;
            };

            let planar_spawn = slot.position;
            if !nav_grid.is_world_point_clear(planar_spawn) {
                error!(
                    "Refusing to spawn '{}' at invalid or blocked navigation position ({:.2}, {:.2})",
                    cfg.archetype_id, planar_spawn.x, planar_spawn.z
                );
                continue;
            }

            let Ok(health) = Health::new(cfg.max_health) else {
                error!(
                    "Refusing to spawn '{}' with invalid maximum health",
                    cfg.archetype_id
                );
                continue;
            };

            let to_player = PlanarPoint::new(
                entry_position.x - planar_spawn.x,
                entry_position.z - planar_spawn.z,
            );
            let initial_yaw = if to_player.x * to_player.x + to_player.z * to_player.z > 1e-6 {
                direction_to_yaw(to_player)
            } else {
                0.0
            };

            let transform =
                Transform::from_translation(Vec3::new(planar_spawn.x, 0.0, planar_spawn.z))
                    .with_rotation(Quat::from_rotation_y(initial_yaw));

            let is_mauler = cfg.archetype_id == mauler_id;
            let runtime = EnemyCombatRuntime::new(planar_spawn, cfg.attack_shape);
            let move_cfg = EnemyMovementConfig {
                config: MovementConfig {
                    base_move_speed: cfg.move_speed,
                    ..MovementConfig::default()
                },
            };

            let enemy_entity = commands
                .spawn((
                    Enemy,
                    (
                        ZoneScopedEntity,
                        EnemyEncounterMember(enc.id.clone()),
                        EnemyAiState::Idle,
                        EnemyCombatConfigComponent {
                            config: cfg.clone(),
                        },
                        EnemyCombatState { runtime },
                        EnemyDropMeta {
                            spawn_id: slot.spawn_id.clone(),
                            spawn_index: spawn_idx,
                        },
                        transform,
                        GlobalTransform::from(transform),
                        Visibility::Visible,
                    ),
                    (
                        move_cfg,
                        EnemyMovementState {
                            state: PlanarMovementState::new(planar_spawn, initial_yaw),
                        },
                        CombatantHealth { health },
                        TargetableProxy {
                            local_offset: Vec3::new(0.0, if is_mauler { 1.0 } else { 0.90 }, 0.0),
                            radius: if is_mauler { 0.80 } else { 0.72 },
                        },
                        ApproachTracker::default(),
                        HitFlashState::default(),
                        AttackCueState::default(),
                        EnemyTelegraphState {
                            total: cfg.telegraph_seconds,
                            shape: cfg.attack_shape,
                            ..EnemyTelegraphState::default()
                        },
                        DeathPresentationState::default(),
                    ),
                ))
                .id();

            if let (Some(meshes_res), Some(materials_res)) =
                (meshes.as_deref_mut(), materials.as_deref_mut())
            {
                let visuals = spawn_combatant_visuals(
                    commands,
                    meshes_res,
                    materials_res,
                    enemy_entity,
                    CombatantVisualSpec {
                        body_radius: if is_mauler { 0.44 } else { 0.36 },
                        body_height: if is_mauler { 1.05 } else { 0.88 },
                        body_color: if is_mauler {
                            Color::srgb(0.32, 0.18, 0.14)
                        } else {
                            Color::srgb(0.42, 0.17, 0.19)
                        },
                        visor_color: if is_mauler {
                            Color::srgb(0.98, 0.50, 0.12)
                        } else {
                            Color::srgb(0.96, 0.32, 0.16)
                        },
                        health_bar_color: Color::srgb(0.88, 0.18, 0.22),
                        attack_cue_color: Color::srgb(0.96, 0.28, 0.20),
                        health_bar_y: if is_mauler { 2.25 } else { 2.05 },
                        include_target_ring: true,
                        include_telegraph_visual: true,
                        include_anticipation_visual: false,
                    },
                );
                commands.entity(enemy_entity).insert(visuals);
            }
        }
    }
}

fn update_enemy_ai_and_navigation(
    nav_world: Res<NavWorld>,
    player_query: Query<(&Transform, &CombatantHealth), (With<Player>, Without<Enemy>)>,
    mut enemy_query: Query<
        (
            &CombatantHealth,
            &EnemyCombatConfigComponent,
            &EnemyCombatState,
            &EnemyAiState,
            &mut EnemyMovementState,
            &EnemyMovementConfig,
            &mut ApproachTracker,
            &mut Transform,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let Ok((player_tf, player_health)) = player_query.single() else {
        return;
    };

    let player_alive = player_health.health.is_alive();
    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);

    for (
        enemy_health,
        enemy_cfg,
        enemy_combat,
        ai_state,
        mut movement,
        move_cfg,
        mut approach,
        mut enemy_tf,
    ) in &mut enemy_query
    {
        if enemy_health.health.is_dead() {
            movement.state.stop();
            approach.last_goal = None;
            continue;
        }

        match *ai_state {
            EnemyAiState::Idle | EnemyAiState::Recovery | EnemyAiState::Dead => {
                movement.state.stop();
                approach.last_goal = None;
            }
            EnemyAiState::Telegraphing | EnemyAiState::Attacking => {
                movement.state.stop();
                approach.last_goal = None;
                // Lock visual orientation to the committed telegraph yaw (no post-commit homing).
                movement.state.facing_yaw = enemy_combat.runtime.committed_yaw;
                enemy_tf.rotation = Quat::from_rotation_y(enemy_combat.runtime.committed_yaw);
            }
            EnemyAiState::Chasing => {
                if !player_alive {
                    movement.state.stop();
                    approach.last_goal = None;
                    continue;
                }
                if movement.state.phase == MovementPhase::Idle
                    || needs_approach_retarget(
                        player_pos,
                        approach.last_goal,
                        nav_world.grid(),
                        enemy_cfg.config.retarget_threshold,
                    )
                {
                    let outcome = movement.state.retarget_with_grid(
                        nav_world.grid(),
                        player_pos,
                        &move_cfg.config,
                        false,
                    );
                    if outcome != RetargetOutcome::IgnoredInvalidOrUnreachable {
                        approach.last_goal = Some(player_pos);
                    }
                }
            }
            EnemyAiState::Returning => {
                let home = enemy_combat.runtime.home_position;
                if movement.state.phase == MovementPhase::Idle
                    || needs_approach_retarget(
                        home,
                        approach.last_goal,
                        nav_world.grid(),
                        enemy_cfg.config.retarget_threshold,
                    )
                {
                    let outcome = movement.state.retarget_with_grid(
                        nav_world.grid(),
                        home,
                        &move_cfg.config,
                        false,
                    );
                    if outcome != RetargetOutcome::IgnoredInvalidOrUnreachable {
                        approach.last_goal = Some(home);
                    }
                }
            }
        }
    }
}

fn step_enemy_movement(
    time: Res<Time>,
    nav_world: Res<NavWorld>,
    mut enemy_query: Query<
        (
            &CombatantHealth,
            &EnemyAiState,
            &EnemyMovementConfig,
            &mut EnemyMovementState,
            &mut Transform,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let modifiers = MovementModifiers::default();
    let dt = time.delta_secs();

    for (health, ai_state, move_cfg, mut movement, mut transform) in &mut enemy_query {
        if health.health.is_dead()
            || !matches!(*ai_state, EnemyAiState::Chasing | EnemyAiState::Returning)
        {
            movement.state.stop();
            continue;
        }

        let outcome = movement
            .state
            .step(dt, &move_cfg.config, &modifiers, Some(nav_world.grid()));

        if outcome == StepOutcome::BlockedNeedsReplan
            && let Some(dest) = movement.state.final_destination
        {
            movement
                .state
                .retarget_with_grid(nav_world.grid(), dest, &move_cfg.config, false);
        }

        transform.translation =
            Vec3::new(movement.state.position.x, 0.0, movement.state.position.z);
        transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);
    }
}

#[derive(SystemParam)]
struct EnemyCombatWriters<'w, 's> {
    commands: Commands<'w, 's>,
    damage_events: MessageWriter<'w, CombatDamageMessage>,
    attack_cues: MessageWriter<'w, AttackCueMessage>,
    death_events: MessageWriter<'w, CombatDeathMessage>,
}

pub(super) fn resolve_enemy_combat(
    time: Res<Time>,
    combat_catalog: Res<GameCombatCatalog>,
    mut combat_selection: ResMut<CombatTargetSelection>,
    mut writers: EnemyCombatWriters,
    mut player_query: Query<
        (
            Entity,
            &Transform,
            &mut PlayerMovementState,
            &mut CombatantHealth,
            &mut PlayerActionState,
            &mut ActionAnticipationState,
        ),
        (With<Player>, Without<Enemy>),
    >,
    mut enemy_query: Query<
        (
            Entity,
            &CombatantHealth,
            &EnemyCombatConfigComponent,
            &mut EnemyCombatState,
            &mut EnemyAiState,
            &mut EnemyMovementState,
            &mut EnemyTelegraphState,
            &mut Transform,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let Ok((
        player_entity,
        player_tf,
        mut player_movement,
        mut player_health,
        mut player_action,
        mut player_anticipation,
    )) = player_query.single_mut()
    else {
        return;
    };

    let dt = time.delta_secs();
    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);
    let player_invulnerable = player_action
        .active_evade
        .as_ref()
        .is_some_and(|evade| evade.grants_invulnerability);

    for (
        enemy_entity,
        enemy_health,
        enemy_cfg,
        mut enemy_combat,
        mut ai_state,
        mut enemy_movement,
        mut telegraph,
        mut enemy_tf,
    ) in &mut enemy_query
    {
        let enemy_pos = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);
        let outcome = enemy_combat.runtime.step_lifecycle(
            dt,
            enemy_health.health.is_alive(),
            enemy_pos,
            enemy_movement.state.facing_yaw,
            player_health.health.is_alive(),
            player_pos,
            &enemy_cfg.config,
        );
        *ai_state = outcome.state_after.into();

        if outcome.state_after == DomainEnemyAiState::Telegraphing {
            telegraph.active = true;
            telegraph.remaining = enemy_combat.runtime.phase_remaining;
            telegraph.total = enemy_cfg.config.telegraph_seconds;
            telegraph.origin = enemy_combat.runtime.committed_origin;
            telegraph.yaw = enemy_combat.runtime.committed_yaw;
            telegraph.shape = enemy_combat.runtime.committed_shape;
            enemy_movement.state.facing_yaw = enemy_combat.runtime.committed_yaw;
            enemy_tf.rotation = Quat::from_rotation_y(enemy_combat.runtime.committed_yaw);
        } else {
            telegraph.active = false;
            telegraph.remaining = 0.0;
        }

        if outcome.resolve_strike && player_health.health.is_alive() {
            writers.attack_cues.write(AttackCueMessage {
                attacker: enemy_entity,
            });

            if enemy_combat.runtime.committed_strike_hits_target(
                player_pos,
                COMBATANT_BODY_RADIUS,
                player_invulnerable,
            ) {
                let result = player_health.health.apply_damage(enemy_cfg.config.damage);
                if result.was_applied() {
                    writers.damage_events.write(CombatDamageMessage {
                        target: player_entity,
                        attacker: enemy_entity,
                        amount: result.applied_amount,
                        became_dead: result.became_dead,
                    });
                }
                if result.became_dead {
                    player_movement.state.stop();
                    player_action.runtime.reset_all();
                    player_action.active_evade = None;
                    player_anticipation.active = false;
                    player_anticipation.is_heavy = false;
                    combat_selection.selected_enemy = None;
                    writers.commands.entity(player_entity).insert(CombatantDead);
                    writers.death_events.write(CombatDeathMessage {
                        entity: player_entity,
                        despawn_on_finish: false,
                    });
                } else if result.was_applied() {
                    let active_spec = player_action
                        .runtime
                        .active_skill()
                        .and_then(|id| combat_catalog.skills.get(id))
                        .map(|def| &def.lifecycle);
                    if player_action
                        .runtime
                        .try_interrupt(active_spec, ActionInterruptReason::IncomingDamage)
                    {
                        player_action.active_evade = None;
                        player_anticipation.active = false;
                        player_anticipation.is_heavy = false;
                    }
                }
            }
        }
    }
}
