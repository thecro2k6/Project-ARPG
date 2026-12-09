//! Phase 2 melee enemy archetype spawning, AI state transitions, navigation, and combat.

use arpg_domain::combat::{
    AttackProfile, AttackState, AttackTickOutcome, ENEMY_MAX_HEALTH, EnemyAiState,
    EnemyBehaviorConfig, Health, evaluate_enemy_ai_state, is_within_melee_range,
    needs_approach_retarget,
};
use arpg_domain::movement::{
    MovementConfig, MovementModifiers, MovementPhase, PlanarMovementState, RetargetOutcome,
    StepOutcome, direction_to_yaw,
};
use arpg_domain::navigation::PlanarPoint;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::plugins::GameplaySet;
use crate::plugins::combat::{
    ApproachTracker, AttackCueMessage, AttackCueState, CombatAttack, CombatDamageMessage,
    CombatDeathMessage, CombatTargetSelection, CombatantDead, CombatantHealth,
    CombatantVisualSpec, DeathPresentationState, Enemy, HitFlashState, TargetableProxy,
    spawn_combatant_visuals,
};
use crate::plugins::player::{Player, PlayerMovementState, resolve_player_combat};
use crate::plugins::world::NavWorld;
use crate::states::AppState;

/// Default walkable courtyard spawn coordinates for the two Phase 2 melee enemies.
pub const DEFAULT_ENEMY_SPAWN_POSITIONS: [Vec3; 2] =
    [Vec3::new(-4.0, 0.0, -5.5), Vec3::new(2.5, 0.0, -6.0)];

/// Configurable spawn locations for the initial two-enemy encounter.
#[derive(Resource, Debug, Clone)]
pub struct EnemyEncounterConfig {
    /// World-space spawn positions validated against `NavWorld` before spawning.
    pub spawn_positions: Vec<Vec3>,
}

impl Default for EnemyEncounterConfig {
    fn default() -> Self {
        Self {
            spawn_positions: DEFAULT_ENEMY_SPAWN_POSITIONS.to_vec(),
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
                base_move_speed: EnemyBehaviorConfig::enemy_default().move_speed(),
                ..MovementConfig::default()
            },
        }
    }
}

/// Runtime wrapper around pure-domain [`PlanarMovementState`] for enemy chase locomotion.
#[derive(Component, Debug, Clone)]
pub struct EnemyMovementState {
    /// Underlying pure-domain movement state.
    pub state: PlanarMovementState,
}

/// Validated AI behavior parameters owned by an enemy entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct EnemyBehavior {
    /// Pure-domain AI range and threshold settings.
    pub config: EnemyBehaviorConfig,
}

/// Spawns the Phase 2 melee enemy encounter and drives enemy AI, movement, and combat.
pub struct EnemyPlugin;

impl Plugin for EnemyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<EnemyEncounterConfig>()
            .add_systems(OnEnter(AppState::InWorld), spawn_enemies)
            .add_systems(
                Update,
                update_enemy_ai_and_navigation.in_set(GameplaySet::Navigation),
            )
            .add_systems(Update, step_enemy_movement.in_set(GameplaySet::Movement))
            .add_systems(
                Update,
                resolve_enemy_combat
                    .in_set(GameplaySet::Combat)
                    .after(resolve_player_combat),
            );
    }
}

fn spawn_enemies(
    mut commands: Commands,
    nav_world: Res<NavWorld>,
    encounter: Res<EnemyEncounterConfig>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let behavior = EnemyBehaviorConfig::enemy_default();
    let attack_profile = AttackProfile::enemy_basic();

    for &spawn in &encounter.spawn_positions {
        let planar_spawn = PlanarPoint::new(spawn.x, spawn.z);
        if !nav_world.grid().is_world_point_clear(planar_spawn) {
            error!(
                "Refusing to spawn Enemy at invalid or blocked navigation position ({:.2}, {:.2})",
                spawn.x, spawn.z
            );
            continue;
        }

        let Ok(health) = Health::new(ENEMY_MAX_HEALTH) else {
            error!("Refusing to spawn Enemy with invalid maximum health");
            continue;
        };

        let to_player = PlanarPoint::new(
            nav_world.spawn_position().x - spawn.x,
            nav_world.spawn_position().z - spawn.z,
        );
        let initial_yaw = if to_player.x * to_player.x + to_player.z * to_player.z > 1e-6 {
            direction_to_yaw(to_player)
        } else {
            0.0
        };

        let transform = Transform::from_translation(Vec3::new(spawn.x, 0.0, spawn.z))
            .with_rotation(Quat::from_rotation_y(initial_yaw));

        let enemy_entity = commands
            .spawn((
                Enemy,
                EnemyAiState::Idle,
                EnemyBehavior { config: behavior },
                transform,
                GlobalTransform::from(transform),
                Visibility::Visible,
                EnemyMovementConfig::default(),
                EnemyMovementState {
                    state: PlanarMovementState::new(planar_spawn, initial_yaw),
                },
                CombatantHealth { health },
                CombatAttack {
                    profile: attack_profile,
                    state: AttackState::new(),
                    pending_target: None,
                },
                TargetableProxy {
                    local_offset: Vec3::new(0.0, 0.90, 0.0),
                    radius: 0.72,
                },
                ApproachTracker::default(),
                HitFlashState::default(),
                AttackCueState::default(),
                DeathPresentationState::default(),
            ))
            .id();

        if let (Some(meshes_res), Some(materials_res)) = (meshes.as_deref_mut(), materials.as_deref_mut())
        {
            let visuals = spawn_combatant_visuals(
                &mut commands,
                meshes_res,
                materials_res,
                enemy_entity,
                CombatantVisualSpec {
                    body_radius: 0.38,
                    body_height: 0.90,
                    body_color: Color::srgb(0.42, 0.17, 0.19),
                    visor_color: Color::srgb(0.96, 0.32, 0.16),
                    health_bar_color: Color::srgb(0.88, 0.18, 0.22),
                    attack_cue_color: Color::srgb(0.96, 0.28, 0.20),
                    health_bar_y: 2.05,
                    include_target_ring: true,
                },
            );
            commands.entity(enemy_entity).insert(visuals);
        }
    }
}

fn update_enemy_ai_and_navigation(
    nav_world: Res<NavWorld>,
    player_query: Query<(&Transform, &CombatantHealth), (With<Player>, Without<Enemy>)>,
    mut enemy_query: Query<
        (
            &Transform,
            &CombatantHealth,
            &EnemyBehavior,
            &CombatAttack,
            &mut EnemyAiState,
            &mut EnemyMovementState,
            &EnemyMovementConfig,
            &mut ApproachTracker,
        ),
        (With<Enemy>, Without<Player>),
    >,
) {
    let Ok((player_tf, player_health)) = player_query.single() else {
        return;
    };

    let player_alive = player_health.health.is_alive();
    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);

    for (
        enemy_tf,
        enemy_health,
        behavior,
        attack,
        mut ai_state,
        mut movement,
        move_cfg,
        mut approach,
    ) in &mut enemy_query
    {
        let enemy_alive = enemy_health.health.is_alive();
        let enemy_pos = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);
        let distance = enemy_pos.distance(player_pos);

        let next_state = evaluate_enemy_ai_state(
            *ai_state,
            enemy_alive,
            player_alive,
            distance,
            attack.profile.range(),
            &behavior.config,
        );
        *ai_state = next_state;

        match next_state {
            EnemyAiState::Idle | EnemyAiState::Attacking | EnemyAiState::Dead => {
                movement.state.stop();
                approach.last_goal = None;
            }
            EnemyAiState::Chasing => {
                if movement.state.phase == MovementPhase::Idle
                    || needs_approach_retarget(
                        player_pos,
                        approach.last_goal,
                        nav_world.grid(),
                        behavior.config.retarget_threshold(),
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
        if health.health.is_dead() || *ai_state != EnemyAiState::Chasing {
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

        transform.translation = Vec3::new(movement.state.position.x, 0.0, movement.state.position.z);
        transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);
    }
}

#[derive(SystemParam)]
struct EnemyCombatWriters<'w> {
    commands: Commands<'w, 'static>,
    damage_events: MessageWriter<'w, CombatDamageMessage>,
    attack_cues: MessageWriter<'w, AttackCueMessage>,
    death_events: MessageWriter<'w, CombatDeathMessage>,
}

fn resolve_enemy_combat(
    time: Res<Time>,
    mut combat_selection: ResMut<CombatTargetSelection>,
    mut writers: EnemyCombatWriters,
    mut player_query: Query<
        (
            Entity,
            &Transform,
            &mut PlayerMovementState,
            &mut CombatantHealth,
            &mut CombatAttack,
        ),
        (With<Player>, Without<Enemy>),
    >,
    mut enemy_query: Query<
        (
            Entity,
            &CombatantHealth,
            &EnemyAiState,
            &mut EnemyMovementState,
            &mut CombatAttack,
            &mut Transform,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let Ok((player_entity, player_tf, mut player_movement, mut player_health, mut player_attack)) =
        player_query.single_mut()
    else {
        return;
    };

    let dt = time.delta_secs();
    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);

    for (
        enemy_entity,
        enemy_health,
        ai_state,
        mut enemy_movement,
        mut enemy_attack,
        mut enemy_tf,
    ) in &mut enemy_query
    {
        if enemy_health.health.is_dead() || *ai_state == EnemyAiState::Dead {
            enemy_attack.state.reset_all();
            enemy_attack.pending_target = None;
            continue;
        }

        if player_health.health.is_dead() {
            enemy_attack.state.cancel_wind_up();
            enemy_attack.pending_target = None;
            if !enemy_attack.state.is_ready() {
                enemy_attack.state.tick(dt, 1.0, &enemy_attack.profile);
            }
            continue;
        }

        let enemy_pos = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);
        let in_range = is_within_melee_range(enemy_pos, player_pos, enemy_attack.profile.range());

        if *ai_state != EnemyAiState::Attacking || !in_range {
            enemy_attack.state.cancel_wind_up();
            if !enemy_attack.state.is_ready() {
                enemy_attack.state.tick(dt, 1.0, &enemy_attack.profile);
            }
            continue;
        }

        let delta = PlanarPoint::new(player_pos.x - enemy_pos.x, player_pos.z - enemy_pos.z);
        if delta.x * delta.x + delta.z * delta.z > 1e-6 {
            let yaw = direction_to_yaw(delta);
            enemy_movement.state.facing_yaw = yaw;
            enemy_tf.rotation = Quat::from_rotation_y(yaw);
        }

        let outcome = enemy_attack.state.tick(dt, 1.0, &enemy_attack.profile);
        match outcome {
            AttackTickOutcome::StrikeReady => {
                let result = player_health
                    .health
                    .apply_damage(enemy_attack.profile.damage());
                writers.attack_cues.write(AttackCueMessage {
                    attacker: enemy_entity,
                });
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
                    player_attack.state.reset_all();
                    player_attack.pending_target = None;
                    combat_selection.selected_enemy = None;
                    writers.commands.entity(player_entity).insert(CombatantDead);
                    writers.death_events.write(CombatDeathMessage {
                        entity: player_entity,
                        despawn_on_finish: false,
                    });
                }
            }
            AttackTickOutcome::Ready => {
                enemy_attack.state.try_begin_attack(&enemy_attack.profile);
            }
            AttackTickOutcome::CoolingDown | AttackTickOutcome::WindingUp => {}
        }
    }
}
