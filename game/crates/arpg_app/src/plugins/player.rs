//! Controllable player entity, placeholder mesh, and click-to-move runtime integration.

use arpg_domain::movement::{
    MovementConfig, MovementModifiers, PlanarMovementState, StepOutcome,
};
use arpg_domain::navigation::PlanarPoint;
use bevy::prelude::*;

use crate::plugins::GameplaySet;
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

/// Spawns the placeholder player character and runs navigation/movement systems.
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

    let player_entity = commands
        .spawn((
            Player,
            Transform::from_translation(Vec3::new(spawn.x, 0.0, spawn.z))
                .with_rotation(Quat::from_rotation_y(0.0)),
            GlobalTransform::default(),
            Visibility::Visible,
            PlayerMovementConfig::default(),
            PlayerMovementModifiers::default(),
            PlayerMovementState {
                state: PlanarMovementState::new(planar_spawn, 0.0),
            },
        ))
        .id();

    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let body_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.24, 0.27, 0.33),
            metallic: 0.35,
            perceptual_roughness: 0.55,
            ..default()
        });
        let visor_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.92, 0.60, 0.14),
            emissive: LinearRgba::rgb(0.55, 0.30, 0.04),
            perceptual_roughness: 0.3,
            ..default()
        });

        commands.spawn((
            Mesh3d(meshes.add(Capsule3d::new(0.35, 0.90))),
            MeshMaterial3d(body_mat),
            Transform::from_xyz(0.0, 0.80, 0.0),
            ChildOf(player_entity),
        ));
        commands.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.24, 0.16, 0.30))),
            MeshMaterial3d(visor_mat),
            Transform::from_xyz(0.0, 1.25, -0.32),
            ChildOf(player_entity),
        ));
    }
}

fn handle_player_navigation(
    mut requests: MessageReader<GroundMoveRequest>,
    nav_world: Res<NavWorld>,
    mut selection: ResMut<GroundSelection>,
    mut player_query: Query<(&mut PlayerMovementState, &PlayerMovementConfig), With<Player>>,
) {
    let Ok((mut movement, movement_cfg)) = player_query.single_mut() else {
        requests.clear();
        return;
    };

    for request in requests.read() {
        let requested = PlanarPoint::new(request.world_position.x, request.world_position.z);
        movement.state.retarget_with_grid(
            nav_world.grid(),
            requested,
            &movement_cfg.config,
            request.is_held,
        );
    }

    let next_marker = movement
        .state
        .final_destination
        .map(|dest| Vec3::new(dest.x, 0.0, dest.z));
    if selection.last_world_position != next_marker {
        selection.last_world_position = next_marker;
    }
}

fn step_player_movement(
    time: Res<Time>,
    nav_world: Res<NavWorld>,
    mut selection: ResMut<GroundSelection>,
    mut player_query: Query<
        (
            &mut PlayerMovementState,
            &PlayerMovementConfig,
            &PlayerMovementModifiers,
            &mut Transform,
        ),
        With<Player>,
    >,
) {
    let Ok((mut movement, movement_cfg, movement_mods, mut transform)) =
        player_query.single_mut()
    else {
        return;
    };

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

    let next_marker = movement
        .state
        .final_destination
        .map(|dest| Vec3::new(dest.x, 0.0, dest.z));
    if selection.last_world_position != next_marker {
        selection.last_world_position = next_marker;
    }
}
