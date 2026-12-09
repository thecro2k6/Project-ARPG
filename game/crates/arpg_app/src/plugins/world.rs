//! 3D courtyard environment, lighting rig, and static navigation obstacle registration.

use arpg_domain::navigation::{NavGrid2d, NavGridConfig, ObstacleFootprint, PlanarPoint};
use bevy::prelude::*;

use crate::states::AppState;

/// Half-extent of the square ground plane in local X/Z metres.
///
/// The rendered plane is 64m x 64m, centred on its local origin.
pub const GROUND_HALF_EXTENT: f32 = 32.0;

/// Uniform grid cell size in metres used for Phase 1 navigation.
pub const COURTYARD_NAV_CELL_SIZE: f32 = 0.50;

/// Navigating player radius in metres used to inflate static obstacles.
pub const COURTYARD_AGENT_RADIUS: f32 = 0.45;

/// Maximum radius in metres when clamping blocked clicks to a walkable cell.
pub const COURTYARD_CLICK_CLAMP_RADIUS: f32 = 4.0;

/// Radius of the central courtyard origin plinth in metres.
pub const ORIGIN_PLINTH_RADIUS: f32 = 1.35;

/// Half-extent of each square courtyard pillar in metres (`1.1m x 1.1m`).
pub const PILLAR_HALF_EXTENT: f32 = 0.55;

/// Default walkable player spawn position (clear of the central origin plinth).
pub const PLAYER_SPAWN_POSITION: Vec3 = Vec3::new(0.0, 0.0, 3.5);

/// Marker component for the clickable ground plane entity (`Y = 0`).
#[derive(Component, Debug)]
pub struct GroundPlane;

/// Authoritative runtime navigation grid and zone bounds resource.
#[derive(Resource, Debug, Clone)]
pub struct NavWorld {
    grid: NavGrid2d,
    half_extent: f32,
    spawn_position: Vec3,
}

impl NavWorld {
    /// Builds the Phase 1 courtyard navigation grid matching the spawned static geometry.
    #[must_use]
    pub fn courtyard() -> Self {
        let obstacles = courtyard_obstacles();
        let grid = match NavGridConfig::square_centered(
            GROUND_HALF_EXTENT,
            COURTYARD_NAV_CELL_SIZE,
            COURTYARD_AGENT_RADIUS,
            COURTYARD_CLICK_CLAMP_RADIUS,
        )
        .and_then(|cfg| NavGrid2d::new(cfg, obstacles))
        {
            Ok(grid) => grid,
            Err(err) => panic!("static courtyard navigation grid config must be valid: {err}"),
        };

        Self {
            grid,
            half_extent: GROUND_HALF_EXTENT,
            spawn_position: PLAYER_SPAWN_POSITION,
        }
    }

    /// Returns the underlying pure-domain 2D navigation grid.
    #[must_use]
    pub const fn grid(&self) -> &NavGrid2d {
        &self.grid
    }

    /// Returns the half-extent of the active square courtyard in metres.
    #[must_use]
    pub const fn half_extent(&self) -> f32 {
        self.half_extent
    }

    /// Returns the validated walkable player spawn position.
    #[must_use]
    pub const fn spawn_position(&self) -> Vec3 {
        self.spawn_position
    }
}

impl Default for NavWorld {
    fn default() -> Self {
        Self::courtyard()
    }
}

/// Returns the static obstacle footprints corresponding to the spawned courtyard meshes.
#[must_use]
pub fn courtyard_obstacles() -> Vec<ObstacleFootprint> {
    let mut obstacles = Vec::with_capacity(5);
    obstacles.push(ObstacleFootprint::Circle {
        center: PlanarPoint::new(0.0, 0.0),
        radius: ORIGIN_PLINTH_RADIUS,
    });
    for (x, z) in [(-7.5, -7.5), (7.5, -7.5), (-7.5, 7.5), (7.5, 7.5)] {
        obstacles.push(ObstacleFootprint::Aabb {
            center: PlanarPoint::new(x, z),
            half_extents: PlanarPoint::new(PILLAR_HALF_EXTENT, PILLAR_HALF_EXTENT),
        });
    }
    obstacles
}

/// Spawns the ground plane, lighting, landmarks, and courtyard navigation grid.
#[derive(Debug, Clone, Copy)]
pub struct WorldPlugin {
    /// Enables debug gizmo axes rendering (disable in headless tests without `GizmoPlugin`).
    pub enable_gizmos: bool,
}

impl Default for WorldPlugin {
    fn default() -> Self {
        Self {
            enable_gizmos: true,
        }
    }
}

impl WorldPlugin {
    /// Creates a headless-compatible [`WorldPlugin`] without gizmo systems.
    #[must_use]
    pub const fn headless() -> Self {
        Self {
            enable_gizmos: false,
        }
    }
}

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<NavWorld>()
            .insert_resource(GlobalAmbientLight {
                color: Color::srgb(0.55, 0.62, 0.74),
                brightness: 260.0,
                ..default()
            })
            .add_systems(OnEnter(AppState::InWorld), setup_test_environment);

        if self.enable_gizmos {
            app.add_systems(Update, draw_origin_axes.run_if(in_state(AppState::InWorld)));
        }
    }
}

fn setup_test_environment(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else {
        commands.spawn((
            GroundPlane,
            Transform::default(),
            GlobalTransform::default(),
        ));
        return;
    };

    // Ground plane (64m x 64m dark basalt courtyard at Y = 0)
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.13, 0.16),
        perceptual_roughness: 0.88,
        metallic: 0.05,
        ..default()
    });
    commands.spawn((
        GroundPlane,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(64.0, 64.0))),
        MeshMaterial3d(ground_material),
    ));

    // Directional key light with controlled shadow settings (GTX 970 budget conscious)
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.90, 0.78),
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(12.0, 20.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Origin plinth & amber marker spire at (0, 0, 0)
    let plinth_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.25, 0.30),
        perceptual_roughness: 0.75,
        ..default()
    });
    let origin_spire_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.48, 0.12),
        emissive: LinearRgba::rgb(0.95, 0.42, 0.05),
        perceptual_roughness: 0.25,
        metallic: 0.4,
        ..default()
    });

    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(ORIGIN_PLINTH_RADIUS, 0.22))),
        MeshMaterial3d(plinth_mat.clone()),
        Transform::from_xyz(0.0, 0.11, 0.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.36, 0.90, 0.36))),
        MeshMaterial3d(origin_spire_mat),
        Transform::from_xyz(0.0, 0.67, 0.0),
    ));

    // Minimal courtyard reference pillars for spatial framing and obstacle navigation
    let pillar_size = PILLAR_HALF_EXTENT * 2.0;
    let pillar_mesh = meshes.add(Cuboid::new(pillar_size, 2.8, pillar_size));
    for (x, z) in [(-7.5, -7.5), (7.5, -7.5), (-7.5, 7.5), (7.5, 7.5)] {
        commands.spawn((
            Mesh3d(pillar_mesh.clone()),
            MeshMaterial3d(plinth_mat.clone()),
            Transform::from_xyz(x, 1.4, z),
        ));
    }
}

fn draw_origin_axes(mut gizmos: Gizmos) {
    let origin = Vec3::new(0.0, 0.03, 0.0);
    gizmos.line(origin, origin + Vec3::X * 2.5, Color::srgb(0.9, 0.25, 0.25));
    gizmos.line(origin, origin + Vec3::Y * 2.5, Color::srgb(0.25, 0.9, 0.35));
    gizmos.line(origin, origin + Vec3::Z * 2.5, Color::srgb(0.25, 0.55, 0.95));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn courtyard_nav_world_blocks_plinth_and_pillars_and_keeps_spawn_clear() {
        let nav = NavWorld::courtyard();
        let spawn = nav.spawn_position();
        assert!(
            nav.grid()
                .is_world_point_clear(PlanarPoint::new(spawn.x, spawn.z))
        );
        assert!(!nav.grid().is_world_point_clear(PlanarPoint::new(0.0, 0.0)));
        assert!(!nav.grid().is_world_point_clear(PlanarPoint::new(7.5, 7.5)));
        assert!(
            !nav.grid()
                .is_world_point_clear(PlanarPoint::new(-7.5, -7.5))
        );
    }
}
