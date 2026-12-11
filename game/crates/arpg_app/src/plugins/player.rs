//! Controllable player entity, explicit skill/Evade action lifecycle, movement coexistence, and spatial strike resolution.

use arpg_domain::action::{
    ActionInterruptReason, ActionPhase, ActionRuntime, CommittedActionTarget, MovementPolicy,
};
use arpg_domain::combat::{
    COMBATANT_BODY_RADIUS, Health, MAX_COMBAT_STEP_DT_SECS, PLAYER_MAX_HEALTH,
};
use arpg_domain::evade::{EvadeRuntime, compute_evade_plan, step_evade_runtime};
use arpg_domain::movement::{
    MovementConfig, MovementModifiers, PlanarMovementState, RetargetOutcome, StepOutcome,
    direction_to_yaw,
};
use arpg_domain::navigation::PlanarPoint;
use arpg_domain::stats::compute_effective_skill_damage;
use arpg_domain::targeting::{
    TargetingMode, normalize_planar, resolve_aim_direction, resolve_ground_target,
    shape_hits_target, yaw_to_direction,
};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::plugins::campaign::GameCampaignCatalog;
use crate::plugins::combat::{
    ActionAnticipationState, AttackCueMessage, AttackCueState, CombatDamageMessage,
    CombatDeathMessage, CombatTargetSelection, CombatantDead, CombatantHealth, CombatantVisualSpec,
    DeathPresentationState, Enemy, EnemySelectRequest, GameCombatCatalog, HitFlashState,
    SkillEffectMessage, TargetableProxy, heavy_strike_id, spawn_combatant_visuals,
};
use crate::plugins::enemy::{EnemyAiState, EnemyCombatState};
use crate::plugins::input::{
    CursorWorldAim, GroundMoveRequest, GroundSelection, PlayerActionRequest,
};
use crate::plugins::items::{
    PICKUP_INTERACT_RANGE, PickupInteractRequest, PlayerBaseStats, PlayerEffectiveStats,
    PlayerEquipment, PlayerInventory, PlayerPickupApproach, WorldPickup,
};
use crate::plugins::progression::PlayerProgression;
use crate::plugins::world::NavWorld;
use crate::plugins::{GameplaySet, SpawnSet};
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

/// Player Phase 3 action lifecycle, per-skill cooldowns, and active Evade displacement state.
#[derive(Component, Debug, Clone, Default)]
pub struct PlayerActionState {
    /// Pure-domain action phase machine and independent skill cooldowns.
    pub runtime: ActionRuntime,
    /// One-shot strike resolution requested by a zero-windup action started during Navigation.
    pub pending_active_resolution: bool,
    /// Active grid-validated Evade trajectory while Evade occupies `MovementProducing`.
    pub active_evade: Option<EvadeRuntime>,
}

/// Spawns the placeholder player character and runs Phase 3 action-combat navigation, movement, and combat systems.
pub struct PlayerPlugin;

impl Plugin for PlayerPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            OnEnter(AppState::InWorld),
            spawn_player.in_set(SpawnSet::Player),
        )
        .add_systems(
            Update,
            handle_player_navigation.in_set(GameplaySet::Navigation),
        )
        .add_systems(Update, step_player_movement.in_set(GameplaySet::Movement))
        .add_systems(
            Update,
            resolve_player_combat.in_set(GameplaySet::PlayerCombat),
        )
        .add_systems(
            Update,
            step_active_player_evade.in_set(GameplaySet::PlayerAction),
        );
    }
}

pub(crate) fn spawn_player(
    mut commands: Commands,
    campaign_catalog: Res<GameCampaignCatalog>,
    nav_world: Res<NavWorld>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if !campaign_catalog.is_valid() {
        error!("Refusing to spawn Player because the campaign catalog is invalid");
        return;
    }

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
            (
                transform,
                GlobalTransform::from(transform),
                Visibility::Visible,
                PlayerMovementConfig::default(),
                PlayerMovementModifiers::default(),
                PlayerMovementState {
                    state: PlanarMovementState::new(planar_spawn, 0.0),
                },
                CombatantHealth { health },
                PlayerInventory::default(),
                PlayerEquipment::default(),
            ),
            (
                PlayerBaseStats::default(),
                PlayerEffectiveStats::default(),
                PlayerProgression::default(),
                PlayerPickupApproach::default(),
                PlayerActionState::default(),
                ActionAnticipationState::default(),
                HitFlashState::default(),
                AttackCueState::default(),
                DeathPresentationState::default(),
            ),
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
                include_telegraph_visual: false,
                include_anticipation_visual: true,
            },
        );
        commands.entity(player_entity).insert(visuals);
    }
}

#[derive(SystemParam)]
struct PlayerNavParams<'w, 's> {
    move_requests: MessageReader<'w, 's, GroundMoveRequest>,
    enemy_requests: MessageReader<'w, 's, EnemySelectRequest>,
    action_requests: MessageReader<'w, 's, PlayerActionRequest>,
    pickup_requests: MessageReader<'w, 's, PickupInteractRequest>,
    nav_world: Res<'w, NavWorld>,
    combat_catalog: Res<'w, GameCombatCatalog>,
    cursor_aim: Res<'w, CursorWorldAim>,
    ground_selection: ResMut<'w, GroundSelection>,
    combat_selection: ResMut<'w, CombatTargetSelection>,
}

fn handle_player_navigation(
    mut params: PlayerNavParams,
    mut skill_effects: MessageWriter<SkillEffectMessage>,
    mut player_query: Query<
        (
            Entity,
            &mut PlayerMovementState,
            &PlayerMovementConfig,
            &CombatantHealth,
            &mut PlayerActionState,
            &mut PlayerPickupApproach,
            &mut Transform,
        ),
        (With<Player>, Without<Enemy>, Without<WorldPickup>),
    >,
    enemy_query: Query<
        (&Transform, &CombatantHealth),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
    pickup_query: Query<&Transform, (With<WorldPickup>, Without<Player>, Without<Enemy>)>,
) {
    let Ok((
        player_entity,
        mut movement,
        movement_cfg,
        player_health,
        mut action_state,
        mut pickup_approach,
        mut player_tf,
    )) = player_query.single_mut()
    else {
        params.move_requests.clear();
        params.enemy_requests.clear();
        params.action_requests.clear();
        params.pickup_requests.clear();
        return;
    };

    if player_health.health.is_dead() {
        params.move_requests.clear();
        params.enemy_requests.clear();
        params.action_requests.clear();
        params.pickup_requests.clear();
        params.combat_selection.selected_enemy = None;
        params.ground_selection.last_world_position = None;
        action_state.runtime.reset_all();
        action_state.pending_active_resolution = false;
        action_state.active_evade = None;
        pickup_approach.target = None;
        movement.state.stop();
        return;
    }

    // 0. If the player clicked a distant world pickup, navigate toward it until within pickup range.
    for request in params.pickup_requests.read() {
        if let Some(target_entity) = request.target
            && request.approach_if_far
            && let Ok(pickup_tf) = pickup_query.get(target_entity)
        {
            let active_spec = action_state
                .runtime
                .active_skill()
                .and_then(|id| params.combat_catalog.skills.get(id))
                .map(|def| &def.lifecycle);
            let active_policy = active_spec
                .map(|spec| spec.movement_for_phase(action_state.runtime.phase()))
                .unwrap_or(MovementPolicy::FullyMobile);

            if action_state.runtime.is_busy() {
                if action_state
                    .runtime
                    .can_interrupt(active_spec, ActionInterruptReason::PlayerMove)
                {
                    let _ = action_state
                        .runtime
                        .try_interrupt(active_spec, ActionInterruptReason::PlayerMove);
                    action_state.pending_active_resolution = false;
                    action_state.active_evade = None;
                } else if matches!(
                    active_policy,
                    MovementPolicy::StationaryCommitted | MovementPolicy::MovementProducing
                ) {
                    continue;
                }
            }

            let pickup_pos = PlanarPoint::new(pickup_tf.translation.x, pickup_tf.translation.z);
            if movement.state.position.distance(pickup_pos) > PICKUP_INTERACT_RANGE {
                let _ = movement.state.retarget_with_grid(
                    params.nav_world.grid(),
                    pickup_pos,
                    &movement_cfg.config,
                    false,
                );
            }
        }
    }

    // 1. Enemy click selects/inspects target ONLY: never emits movement or auto-attacks.
    for request in params.enemy_requests.read() {
        if let Ok((_, enemy_health)) = enemy_query.get(request.enemy)
            && enemy_health.health.is_alive()
        {
            params.combat_selection.selected_enemy = Some(request.enemy);
            pickup_approach.target = None;
        }
    }

    // Clear stale selection if the selected enemy died or despawned.
    if let Some(selected) = params.combat_selection.selected_enemy {
        let is_valid = enemy_query
            .get(selected)
            .is_ok_and(|(_, hp)| hp.health.is_alive());
        if !is_valid {
            params.combat_selection.selected_enemy = None;
        }
    }

    // 2. Process explicit ground click/hold movement subject to active action policy.
    for request in params.move_requests.read() {
        pickup_approach.target = None;
        let active_spec = action_state
            .runtime
            .active_skill()
            .and_then(|id| params.combat_catalog.skills.get(id))
            .map(|def| &def.lifecycle);
        let active_policy = active_spec
            .map(|spec| spec.movement_for_phase(action_state.runtime.phase()))
            .unwrap_or(MovementPolicy::FullyMobile);

        if action_state.runtime.is_busy() {
            if action_state
                .runtime
                .can_interrupt(active_spec, ActionInterruptReason::PlayerMove)
            {
                let _ = action_state
                    .runtime
                    .try_interrupt(active_spec, ActionInterruptReason::PlayerMove);
                action_state.pending_active_resolution = false;
                action_state.active_evade = None;
            } else if matches!(
                active_policy,
                MovementPolicy::StationaryCommitted | MovementPolicy::MovementProducing
            ) {
                continue;
            }
        }

        let requested = PlanarPoint::new(request.world_position.x, request.world_position.z);
        let outcome = movement.state.retarget_with_grid(
            params.nav_world.grid(),
            requested,
            &movement_cfg.config,
            request.is_held,
        );
        if outcome != RetargetOutcome::IgnoredInvalidOrUnreachable {
            params.combat_selection.selected_enemy = None;
        }
    }

    // 3. Process explicit Phase 3 skill / Evade requests (RMB/1, Q, W, Space).
    for request in params.action_requests.read() {
        let Some(skill_def) = params.combat_catalog.skills.get(&request.skill_id) else {
            warn!("Ignored request for unknown skill '{}'", request.skill_id);
            continue;
        };

        let is_evade = matches!(
            skill_def.lifecycle.active_movement,
            MovementPolicy::MovementProducing
        );
        let interrupt_reason = if is_evade {
            ActionInterruptReason::Evade
        } else {
            ActionInterruptReason::SkillReplace
        };

        let active_spec = action_state
            .runtime
            .active_skill()
            .and_then(|id| params.combat_catalog.skills.get(id))
            .map(|def| &def.lifecycle);

        if !action_state.runtime.is_off_cooldown(&skill_def.id) {
            continue;
        }
        if action_state.runtime.is_busy()
            && !action_state
                .runtime
                .can_interrupt(active_spec, interrupt_reason)
        {
            continue;
        }

        let player_pos = movement.state.position;
        let aim_cursor = request
            .cursor_world_aim
            .or_else(|| params.cursor_aim.planar());
        let selected_pos = params
            .combat_selection
            .selected_enemy
            .and_then(|entity| enemy_query.get(entity).ok())
            .map(|(tf, _)| PlanarPoint::new(tf.translation.x, tf.translation.z));

        let (facing_yaw, target_point, aim_dir) =
            if skill_def.targeting == TargetingMode::GroundTargeted {
                let target_pt = resolve_ground_target(
                    player_pos,
                    aim_cursor,
                    skill_def.max_cast_range,
                    movement.state.facing_yaw,
                );
                let dir = normalize_planar(target_pt.x - player_pos.x, target_pt.z - player_pos.z)
                    .unwrap_or_else(|| yaw_to_direction(movement.state.facing_yaw));
                (direction_to_yaw(dir), target_pt, dir)
            } else {
                let dir = resolve_aim_direction(
                    player_pos,
                    aim_cursor,
                    selected_pos,
                    movement.state.facing_yaw,
                );
                let target_pt = PlanarPoint::new(
                    player_pos.x + dir.x * skill_def.max_cast_range,
                    player_pos.z + dir.z * skill_def.max_cast_range,
                );
                (direction_to_yaw(dir), target_pt, dir)
            };

        let committed = CommittedActionTarget {
            facing_yaw,
            target_point,
            optional_entity_bits: params.combat_selection.selected_enemy.map(Entity::to_bits),
        };

        if let Ok(start_outcome) = action_state.runtime.try_begin_action(
            &skill_def.lifecycle,
            active_spec,
            interrupt_reason,
            committed,
        ) {
            pickup_approach.target = None;
            action_state.pending_active_resolution = start_outcome.resolve_strike_window;
            action_state.active_evade = None;
            movement.state.facing_yaw = facing_yaw;
            player_tf.rotation = Quat::from_rotation_y(facing_yaw);

            let phase_policy = skill_def
                .lifecycle
                .movement_for_phase(action_state.runtime.phase());
            if matches!(
                phase_policy,
                MovementPolicy::StationaryCommitted | MovementPolicy::MovementProducing
            ) {
                movement.state.stop();
                params.ground_selection.last_world_position = None;
            }

            if start_outcome.entered_active
                && is_evade
                && let Some(evade_spec) = skill_def.evade
            {
                let plan = compute_evade_plan(
                    params.nav_world.grid(),
                    player_pos,
                    aim_dir,
                    evade_spec.distance,
                );
                action_state.active_evade = Some(EvadeRuntime::from_plan(
                    plan,
                    skill_def.lifecycle.active_seconds,
                    evade_spec.grants_invulnerability,
                ));
                skill_effects.write(SkillEffectMessage {
                    actor: player_entity,
                    skill_id: skill_def.id.clone(),
                    origin: player_pos,
                    target_point: plan.end,
                    facing_yaw,
                    shape: skill_def.shape,
                    is_evade: true,
                });
            }
        }
    }

    let next_marker = movement
        .state
        .final_destination
        .map(|dest| Vec3::new(dest.x, 0.0, dest.z));
    if params.ground_selection.last_world_position != next_marker {
        params.ground_selection.last_world_position = next_marker;
    }
}

fn step_player_movement(
    time: Res<Time>,
    nav_world: Res<NavWorld>,
    combat_catalog: Res<GameCombatCatalog>,
    mut ground_selection: ResMut<GroundSelection>,
    mut player_query: Query<
        (
            &mut PlayerMovementState,
            &PlayerMovementConfig,
            &PlayerMovementModifiers,
            &CombatantHealth,
            &mut PlayerActionState,
            &mut Transform,
        ),
        (With<Player>, Without<Enemy>),
    >,
) {
    let Ok((mut movement, movement_cfg, movement_mods, health, mut action_state, mut transform)) =
        player_query.single_mut()
    else {
        return;
    };

    if health.health.is_dead() {
        movement.state.stop();
        action_state.active_evade = None;
        ground_selection.last_world_position = None;
        return;
    }

    let active_policy = action_state
        .runtime
        .active_skill()
        .and_then(|id| combat_catalog.skills.get(id))
        .map(|def| {
            def.lifecycle
                .movement_for_phase(action_state.runtime.phase())
        })
        .unwrap_or(MovementPolicy::FullyMobile);

    match active_policy {
        // Evade displacement is stepped in the Combat set after the player action
        // lifecycle and before enemy strike resolution. This guarantees that an Evade
        // entering Active this frame can leave a committed telegraph before it resolves.
        MovementPolicy::MovementProducing => {}
        MovementPolicy::StationaryCommitted => {
            movement.state.stop();
            transform.translation =
                Vec3::new(movement.state.position.x, 0.0, movement.state.position.z);
            transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);
        }
        MovementPolicy::MovementReduced { speed_multiplier } => {
            let mut effective_mods = movement_mods.modifiers;
            effective_mods.movement_speed_multiplier *= speed_multiplier;
            let outcome = movement.state.step(
                time.delta_secs(),
                &movement_cfg.config,
                &effective_mods,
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
            transform.translation =
                Vec3::new(movement.state.position.x, 0.0, movement.state.position.z);
            transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);
        }
        MovementPolicy::FullyMobile => {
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
            transform.translation =
                Vec3::new(movement.state.position.x, 0.0, movement.state.position.z);
            transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);
        }
    }

    let next_marker = movement
        .state
        .final_destination
        .map(|dest| Vec3::new(dest.x, 0.0, dest.z));
    if ground_selection.last_world_position != next_marker {
        ground_selection.last_world_position = next_marker;
    }
}

/// Advances active Evade displacement after player action transitions and before enemy attacks resolve.
fn step_active_player_evade(
    time: Res<Time>,
    nav_world: Res<NavWorld>,
    mut player_query: Query<
        (
            &mut PlayerMovementState,
            &mut PlayerActionState,
            &mut Transform,
            &CombatantHealth,
        ),
        (With<Player>, Without<Enemy>),
    >,
) {
    let Ok((mut movement, mut action, mut transform, health)) = player_query.single_mut() else {
        return;
    };
    if health.health.is_dead() {
        action.active_evade = None;
        return;
    }
    if let Some(evade) = &mut action.active_evade {
        let next = step_evade_runtime(
            evade,
            movement.state.position,
            time.delta_secs(),
            nav_world.grid(),
        );
        movement.state.position = next;
        transform.translation = Vec3::new(next.x, 0.0, next.z);
        transform.rotation = Quat::from_rotation_y(movement.state.facing_yaw);
    }
}

#[derive(SystemParam)]
struct PlayerCombatWriters<'w, 's> {
    commands: Commands<'w, 's>,
    damage_events: MessageWriter<'w, CombatDamageMessage>,
    attack_cues: MessageWriter<'w, AttackCueMessage>,
    skill_effects: MessageWriter<'w, SkillEffectMessage>,
    death_events: MessageWriter<'w, CombatDeathMessage>,
}

/// Advances player action lifecycle, spawns Evade displacement plans, and resolves spatial skill strikes.
pub fn resolve_player_combat(
    time: Res<Time>,
    nav_world: Res<NavWorld>,
    combat_catalog: Res<GameCombatCatalog>,
    mut combat_selection: ResMut<CombatTargetSelection>,
    mut writers: PlayerCombatWriters,
    mut player_query: Query<
        (
            Entity,
            &CombatantHealth,
            &PlayerMovementModifiers,
            &PlayerEffectiveStats,
            &mut PlayerMovementState,
            &mut PlayerActionState,
            &mut ActionAnticipationState,
            &mut Transform,
        ),
        (With<Player>, Without<Enemy>),
    >,
    mut enemy_query: Query<
        (
            Entity,
            &Transform,
            &mut CombatantHealth,
            &mut EnemyCombatState,
            &mut EnemyAiState,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
) {
    let Ok((
        player_entity,
        player_health,
        mods,
        effective_stats,
        mut player_movement,
        mut action_state,
        mut anticipation,
        mut player_tf,
    )) = player_query.single_mut()
    else {
        return;
    };

    if player_health.health.is_dead() {
        action_state.runtime.reset_all();
        action_state.pending_active_resolution = false;
        action_state.active_evade = None;
        anticipation.active = false;
        anticipation.is_heavy = false;
        combat_selection.selected_enemy = None;
        return;
    }

    let active_skill = action_state
        .runtime
        .active_skill()
        .and_then(|id| combat_catalog.skills.get(id))
        .cloned();
    let active_lifecycle = active_skill.as_ref().map(|def| &def.lifecycle);
    let committed_before = action_state.runtime.committed_target();

    // A zero-windup action enters Active inside Navigation. Its one-shot
    // resolution flag is carried here because ActionRuntime::tick sees the
    // already-active phase and therefore cannot emit the entry transition again.
    let pending_active_resolution = std::mem::take(&mut action_state.pending_active_resolution);
    let outcome = action_state.runtime.tick(
        time.delta_secs(),
        mods.modifiers.action_speed_multiplier,
        active_lifecycle,
    );

    let current_phase = action_state.runtime.phase();
    let current_skill = action_state.runtime.active_skill().cloned();
    let is_windup_attack = current_phase == ActionPhase::Windup
        && current_skill.as_ref().is_some_and(|id| {
            combat_catalog.skills.get(id).is_some_and(|def| {
                !matches!(
                    def.lifecycle.active_movement,
                    MovementPolicy::MovementProducing
                )
            })
        });
    anticipation.active = is_windup_attack;
    anticipation.is_heavy = is_windup_attack && current_skill.as_ref() == Some(&heavy_strike_id());

    if (outcome.entered_recovery
        || outcome.completed
        || outcome.phase_after == ActionPhase::Idle
        || outcome.phase_after == ActionPhase::Interrupted)
        && let Some(mut evade_rt) = action_state.active_evade.take()
    {
        let remaining_evade_dt =
            (evade_rt.active_duration - evade_rt.elapsed).clamp(0.0, MAX_COMBAT_STEP_DT_SECS);
        if remaining_evade_dt > 0.0 && outcome.phase_after != ActionPhase::Interrupted {
            let final_pos = step_evade_runtime(
                &mut evade_rt,
                player_movement.state.position,
                remaining_evade_dt,
                nav_world.grid(),
            );
            player_movement.state.position = final_pos;
            player_tf.translation = Vec3::new(final_pos.x, 0.0, final_pos.z);
        }
    }

    let Some(skill) = active_skill else {
        return;
    };

    if outcome.entered_active
        && matches!(
            skill.lifecycle.active_movement,
            MovementPolicy::MovementProducing
        )
        && let Some(evade_spec) = skill.evade
    {
        let origin = player_movement.state.position;
        let yaw = committed_before.map_or(player_movement.state.facing_yaw, |c| c.facing_yaw);
        let dir = yaw_to_direction(yaw);
        let plan = compute_evade_plan(nav_world.grid(), origin, dir, evade_spec.distance);
        action_state.active_evade = Some(EvadeRuntime::from_plan(
            plan,
            skill.lifecycle.active_seconds,
            evade_spec.grants_invulnerability,
        ));
        writers.skill_effects.write(SkillEffectMessage {
            actor: player_entity,
            skill_id: skill.id.clone(),
            origin,
            target_point: plan.end,
            facing_yaw: yaw,
            shape: skill.shape,
            is_evade: true,
        });
        return;
    }

    if (outcome.resolve_strike_window || pending_active_resolution)
        && !matches!(
            skill.lifecycle.active_movement,
            MovementPolicy::MovementProducing
        )
    {
        let facing_yaw =
            committed_before.map_or(player_movement.state.facing_yaw, |c| c.facing_yaw);
        let strike_origin = if skill.targeting == TargetingMode::GroundTargeted {
            committed_before.map_or(player_movement.state.position, |c| c.target_point)
        } else {
            player_movement.state.position
        };

        writers.skill_effects.write(SkillEffectMessage {
            actor: player_entity,
            skill_id: skill.id.clone(),
            origin: strike_origin,
            target_point: strike_origin,
            facing_yaw,
            shape: skill.shape,
            is_evade: false,
        });
        writers.attack_cues.write(AttackCueMessage {
            attacker: player_entity,
        });

        for (enemy_entity, enemy_tf, mut enemy_health, mut enemy_combat, mut enemy_ai) in
            &mut enemy_query
        {
            if enemy_health.health.is_dead() {
                continue;
            }
            let enemy_pos = PlanarPoint::new(enemy_tf.translation.x, enemy_tf.translation.z);
            if !shape_hits_target(
                strike_origin,
                facing_yaw,
                enemy_pos,
                COMBATANT_BODY_RADIUS,
                skill.shape,
            ) {
                continue;
            }

            let effective_damage =
                compute_effective_skill_damage(skill.damage, &effective_stats.breakdown);
            let result = enemy_health.health.apply_damage(effective_damage);
            if result.was_applied() {
                writers.damage_events.write(CombatDamageMessage {
                    target: enemy_entity,
                    attacker: player_entity,
                    amount: result.applied_amount,
                    became_dead: result.became_dead,
                });
            }
            if result.became_dead {
                enemy_combat.runtime.mark_dead();
                *enemy_ai = EnemyAiState::Dead;
                writers
                    .commands
                    .entity(enemy_entity)
                    .insert(CombatantDead)
                    .remove::<TargetableProxy>();
                writers.death_events.write(CombatDeathMessage {
                    entity: enemy_entity,
                    despawn_on_finish: true,
                });
                if combat_selection.selected_enemy == Some(enemy_entity) {
                    combat_selection.selected_enemy = None;
                }
            }
        }
    }
}
