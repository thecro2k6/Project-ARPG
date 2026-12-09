//! Controllable player entity, placeholder visuals, target-aware navigation, movement, and basic melee attack.

use arpg_domain::combat::{
    APPROACH_RETARGET_THRESHOLD, AttackProfile, AttackState, AttackTickOutcome, Health,
    PLAYER_MAX_HEALTH, is_within_melee_range, needs_approach_retarget,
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
    CombatantVisualSpec, DeathPresentationState, Enemy, EnemyAiState, EnemySelectRequest,
    HitFlashState, spawn_combatant_visuals,
};
use crate::plugins::input::{GroundMoveRequest, GroundSelection};
use crate::plugins::world::NavWorld;
use crate::states::AppState;

/// Marker component for the active controllable player entity.
#[derive(Component, Debug)]
pub struct Player;

/// Configurable movement parameters owned by the player entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct PlayerMovementConfig {
    /// Underlying movement tuning parameters.
    pub config: MovementConfig,
}

/// Independent movement-speed and action-speed modifiers owned by the player entity.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct PlayerMovementModifiers {
    /// Multiplicative locomotion and action-speed modifiers.
    pub modifiers: MovementModifiers,
}

/// Runtime wrapper around deterministic pure-domain [`PlanarMovementState`].
#[derive(Component, Debug, Clone)]
pub struct PlayerMovementState {
    /// Underlying pure-domain movement state.
    pub state: PlanarMovementState,
}

/// Spawns the placeholder player character and runs navigation, movement, and basic attack systems.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnEnter(AppState::InWorld), spawn_player)
            .add_systems(
                Update,
                handle_player_navigation.in_set(GameplaySet::Navigation),
            )
            .add_systems(
                Update,
                step_player_movement.in_set(GameplaySet::Movement),
            )
            .add_systems(
                Update,
                resolve_player_combat.in_set(GameplaySet::Combat),
            );
    }
}

fn spawn_player(
    mut commands: Commands,
    nav_world: Res<NavWorld>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let spawn = nav_world.spawn_position();
    let planar_spawn = PlanarPoint::new(spawn.x, spawn.z);
    if !nav_world.grid().is_world_point_clear(planar_spawn) {
        error!(
            "Refusing to spawn Player at invalid or blocked navigation position ({:.2}, {:.2})",
            spawn.x, spawn.z
        );
        return;
    }

    let Ok(health) = Health::new(PLAYER_MAX_HEALTH) else {
        error!("Refusing to spawn Player with invalid maximum health");
        return;
    };

    let transform = Transform::from_translation(Vec3::new(spawn.x, 0.0, spawn.z))
        .with_rotation(Quat::from_rotation_y(0.0));
    let player_entity = commands
        .spawn((
            Player,
            transform,
            GlobalTransform::from(transform),
            Visibility::Visible,
            PlayerMovementConfig::default(),
            PlayerMovementModifiers::default(),
            PlayerMovementState {
                state: PlanarMovementState::new(planar_spawn, 0.0),
            },
            CombatantHealth { health },
            CombatAttack {
                profile: AttackProfile::player_basic(),
                state: AttackState::new(),
                pending_target: None,
            },
            ApproachTracker::default(),
            HitFlashState::default(),
            AttackCueState::default(),
            DeathPresentationState::default(),
        ))
        .id();

    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let visuals = spawn_combatant_visuals(
            &mut commands,
            &mut meshes,
            &mut materials,
            player_entity,
            CombatantVisualSpec {
                body_radius: 0.35,
                body_height: 0.90,
                body_color: Color::srgb(0.24, 0.27, 0.33),
                visor_color: Color::srgb(0.92, 0.60, 0.14),
                health_bar_color: Color::srgb(0.18, 0.78, 0.36),
                attack_cue_color: Color::srgb(0.96, 0.72, 0.28),
                health_bar_y: 2.05,
                include_target_ring: false,
            },
        );
        commands.entity(player_entity).insert(visuals);
    }
}

#[derive(SystemParam)]
struct PlayerNavParams<'w, 's> {
    move_requests: MessageReader<'w, 's, GroundMoveRequest>,
    enemy_requests: MessageReader<'w, 's, EnemySelectRequest>,
    nav_world: Res<'w, NavWorld>,
    ground_selection: ResMut<'w, GroundSelection>,
    combat_selection: ResMut<'w, CombatTargetSelection>,
}

fn handle_player_navigation(
    mut params: PlayerNavParams,
    mut player_query: Query<
        (
            &mut PlayerMovementState,
            &PlayerMovementConfig,
            &CombatantHealth,
            &CombatAttack,
            &mut ApproachTracker,
        ),
        (With<Player>, Without<Enemy>),
    >,
    enemy_query: Query<
        (&Transform, &CombatantHealth),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let Ok((mut movement, movement_cfg, player_health, player_attack, mut approach)) =
        player_query.single_mut()
    else {
        params.move_requests.clear();
        params.enemy_requests.clear();
        return;
    };

    if player_health.health.is_dead() {
        params.move_requests.clear();
        params.enemy_requests.clear();
        params.combat_selection.selected_enemy = None;
        params.ground_selection.last_world_position = None;
        approach.last_goal = None;
        movement.state.stop();
        return;
    }

    for request in params.enemy_requests.read() {
        if let Ok((_, enemy_health)) = enemy_query.get(request.enemy)
            && enemy_health.health.is_alive()
        {
            params.combat_selection.selected_enemy = Some(request.enemy);
            params.ground_selection.last_world_position = None;
            approach.last_goal = None;
        }
    }

    let mut received_valid_ground_move = false;
    for request in params.move_requests.read() {
        let requested = PlanarPoint::new(request.world_position.x, request.world_position.z);
        let outcome = movement.state.retarget_with_grid(
            params.nav_world.grid(),
            requested,
            &movement_cfg.config,
            request.is_held,
        );
        if outcome != RetargetOutcome::IgnoredInvalidOrUnreachable {
            received_valid_ground_move = true;
            params.combat_selection.selected_enemy = None;
            approach.last_goal = None;
        }
    }

    if received_valid_ground_move {
        let next_marker = movement
            .state
            .final_destination
            .map(|dest| Vec3::new(dest.x, 0.0, dest.z));
        if params.ground_selection.last_world_position != next_marker {
            params.ground_selection.last_world_position = next_marker;
        }
        return;
    }

    if let Some(target_entity) = params.combat_selection.selected_enemy {
        params.ground_selection.last_world_position = None;

        let Ok((enemy_tf, enemy_health)) = enemy_query.get(target_entity) else {
            params.combat_selection.selected_enemy = None;
            approach.last_goal = None;
            movement.state.stop();
            return;
        };

        if enemy_health.health.is_dead() {
            params.combat_selection.selected_enemy = None;
            approach.last_goal = None;
            movement.state.stop();
            return;
        }

        let player_pos = movement.state.position;
        let enemy_pos = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);
        let stop_range = if movement.state.phase == MovementPhase::Moving {
            (player_attack.profile.range() - 0.05).max(0.25)
        } else {
            player_attack.profile.range()
        };

        if is_within_melee_range(player_pos, enemy_pos, stop_range) {
            movement.state.stop();
            approach.last_goal = None;
        } else if movement.state.phase == MovementPhase::Idle
            || needs_approach_retarget(
                enemy_pos,
                approach.last_goal,
                params.nav_world.grid(),
                APPROACH_RETARGET_THRESHOLD,
            )
        {
            let outcome = movement.state.retarget_with_grid(
                params.nav_world.grid(),
                enemy_pos,
                &movement_cfg.config,
                false,
            );
            if outcome != RetargetOutcome::IgnoredInvalidOrUnreachable {
                approach.last_goal = Some(enemy_pos);
            }
        }
    } else {
        let next_marker = movement
            .state
            .final_destination
            .map(|dest| Vec3::new(dest.x, 0.0, dest.z));
        if params.ground_selection.last_world_position != next_marker {
            params.ground_selection.last_world_position = next_marker;
        }
    }
}

fn step_player_movement(
    time: Res<Time>,
    nav_world: Res<NavWorld>,
    mut ground_selection: ResMut<GroundSelection>,
    combat_selection: Res<CombatTargetSelection>,
    mut player_query: Query<
        (
            &mut PlayerMovementState,
            &PlayerMovementConfig,
            &PlayerMovementModifiers,
            &CombatantHealth,
            &mut Transform,
        ),
        (With<Player>, Without<Enemy>),
    >,
) {
    let Ok((mut movement, movement_cfg, movement_mods, health, mut transform)) =
        player_query.single_mut()
    else {
        return;
    };

    if health.health.is_dead() {
        movement.state.stop();
        ground_selection.last_world_position = None;
        return;
    }

    let outcome = movement.state.step(
        time.delta_secs(),
        &movement_cfg.config,
        &movement_mods.modifiers,
        Some(nav_world.grid()),
    );

    if outcome == StepOutcome::BlockedNeedsReplan
        && let Some(dest) = movement.state.final_destination
    {
        movement.state.retarget_with_grid(
            nav_world.grid(),
            dest,
            &movement_cfg.config,
            false,
        );
    }

    transform.translation = Vec3::new(movement.state.position.x, 0.0, movement.state.position.z);
    transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);

    let next_marker = if combat_selection.selected_enemy.is_some() {
        None
    } else {
        movement
            .state
            .final_destination
            .map(|dest| Vec3::new(dest.x, 0.0, dest.z))
    };
    if ground_selection.last_world_position != next_marker {
        ground_selection.last_world_position = next_marker;
    }
}

#[derive(SystemParam)]
struct PlayerCombatWriters<'w> {
    commands: Commands<'w, 'static>,
    damage_events: MessageWriter<'w, CombatDamageMessage>,
    attack_cues: MessageWriter<'w, AttackCueMessage>,
    death_events: MessageWriter<'w, CombatDeathMessage>,
}

/// Resolves player melee attack wind-ups, cooldowns, range checks, and discrete enemy damage.
pub fn resolve_player_combat(
    time: Res<Time>,
    mut combat_selection: ResMut<CombatTargetSelection>,
    mut writers: PlayerCombatWriters,
    mut player_query: Query<
        (
            Entity,
            &CombatantHealth,
            &PlayerMovementModifiers,
            &mut PlayerMovementState,
            &mut CombatAttack,
            &mut Transform,
        ),
        (With<Player>, Without<Enemy>),
    >,
    mut enemy_query: Query<
        (
            &Transform,
            &mut CombatantHealth,
            &mut CombatAttack,
            &mut EnemyAiState,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let Ok((
        player_entity,
        player_health,
        mods,
        mut player_movement,
        mut player_attack,
        mut player_tf,
    )) = player_query.single_mut()
    else {
        return;
    };

    if player_health.health.is_dead() {
        player_attack.state.reset_all();
        player_attack.pending_target = None;
        combat_selection.selected_enemy = None;
        return;
    }

    let dt = time.delta_secs();
    let action_speed = mods.modifiers.action_speed_multiplier;

    let Some(target_entity) = combat_selection.selected_enemy else {
        player_attack.state.cancel_wind_up();
        player_attack.pending_target = None;
        if !player_attack.state.is_ready() {
            player_attack
                .state
                .tick(dt, action_speed, &player_attack.profile);
        }
        return;
    };

    let Ok((enemy_tf, mut enemy_health, mut enemy_attack, mut enemy_ai)) =
        enemy_query.get_mut(target_entity)
    else {
        combat_selection.selected_enemy = None;
        player_attack.state.cancel_wind_up();
        player_attack.pending_target = None;
        if !player_attack.state.is_ready() {
            player_attack
                .state
                .tick(dt, action_speed, &player_attack.profile);
        }
        return;
    };

    if enemy_health.health.is_dead() {
        combat_selection.selected_enemy = None;
        player_attack.state.cancel_wind_up();
        player_attack.pending_target = None;
        if !player_attack.state.is_ready() {
            player_attack
                .state
                .tick(dt, action_speed, &player_attack.profile);
        }
        return;
    }

    if player_attack.pending_target != Some(target_entity) {
        player_attack.state.cancel_wind_up();
        player_attack.pending_target = Some(target_entity);
    }

    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);
    let enemy_pos = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);

    if !is_within_melee_range(player_pos, enemy_pos, player_attack.profile.range()) {
        player_attack.state.cancel_wind_up();
        if !player_attack.state.is_ready() {
            player_attack
                .state
                .tick(dt, action_speed, &player_attack.profile);
        }
        return;
    }

    let delta = PlanarPoint::new(enemy_pos.x - player_pos.x, enemy_pos.z - player_pos.z);
    if delta.x * delta.x + delta.z * delta.z > 1e-6 {
        let yaw = direction_to_yaw(delta);
        player_movement.state.facing_yaw = yaw;
        player_tf.rotation = Quat::from_rotation_y(yaw);
    }

    let outcome = player_attack
        .state
        .tick(dt, action_speed, &player_attack.profile);

    match outcome {
        AttackTickOutcome::StrikeReady => {
            let result = enemy_health
                .health
                .apply_damage(player_attack.profile.damage());
            writers.attack_cues.write(AttackCueMessage {
                attacker: player_entity,
            });
            if result.was_applied() {
                writers.damage_events.write(CombatDamageMessage {
                    target: target_entity,
                    attacker: player_entity,
                    amount: result.applied_amount,
                    became_dead: result.became_dead,
                });
            }
            if result.became_dead {
                *enemy_ai = EnemyAiState::Dead;
                enemy_attack.state.reset_all();
                enemy_attack.pending_target = None;
                writers
                    .commands
                    .entity(target_entity)
                    .insert(CombatantDead)
                    .remove::<crate::plugins::combat::TargetableProxy>();
                writers.death_events.write(CombatDeathMessage {
                    entity: target_entity,
                    despawn_on_finish: true,
                });
                combat_selection.selected_enemy = None;
                player_attack.pending_target = None;
            }
        }
        AttackTickOutcome::Ready => {
            player_attack.state.try_begin_attack(&player_attack.profile);
        }
        AttackTickOutcome::CoolingDown | AttackTickOutcome::WindingUp => {}
    }
}
