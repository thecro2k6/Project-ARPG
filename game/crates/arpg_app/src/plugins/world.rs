//! 3D zone environment, lighting rig, static navigation registration, and Phase 6 interactable markers.

use arpg_domain::campaign::{CampaignRuntimeState, ZoneDefinition};
use arpg_domain::ids::{CheckpointId, TransitionId, ZoneId};
use arpg_domain::navigation::{NavGrid2d, NavGridConfig, ObstacleFootprint, PlanarPoint};
use bevy::prelude::*;

use crate::plugins::camera::spawn_camera;
use crate::plugins::campaign::{CampaignRuntime, GameCampaignCatalog};
use crate::plugins::enemy::spawn_enemies;
use crate::plugins::player::spawn_player;
use crate::states::AppState;

/// Half-extent of the square Phase 1–5 courtyard ground plane in local X/Z metres.
///
/// The rendered courtyard plane is 64m x 64m, centred on its local origin.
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

/// Default walkable courtyard player spawn position (clear of the central origin plinth).
pub const PLAYER_SPAWN_POSITION: Vec3 = Vec3::new(0.0, 0.0, 3.5);

/// Marker component for the clickable ground plane entity (`Y = 0`).
#[derive(Component, Debug)]
pub struct GroundPlane;

/// Marker attached to every entity belonging exclusively to the currently loaded zone.
///
/// Despawned atomically when transitioning between zones or reloading at a checkpoint.
#[derive(Component, Debug)]
pub struct ZoneScopedEntity;

/// Marker attached to a spawned zone transition portal mesh to update lock/unlock colors dynamically.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct TransitionVisualMarker(pub TransitionId);

/// Marker attached to a spawned checkpoint brazier mesh to highlight the active respawn anchor.
#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct CheckpointVisualMarker(pub CheckpointId);

/// Authoritative runtime navigation grid and zone bounds resource.
#[derive(Resource, Debug, Clone)]
pub struct NavWorld {
    zone_id: ZoneId,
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
        let zone_id = match ZoneId::parse("zone.phase0_test_ground") {
            Ok(id) => id,
            Err(err) => panic!("built-in courtyard zone ID must parse: {err}"),
        };

        Self {
            zone_id,
            grid,
            half_extent: GROUND_HALF_EXTENT,
            spawn_position: PLAYER_SPAWN_POSITION,
        }
    }

    /// Builds a [`NavWorld`] directly from a validated Phase 6 [`ZoneDefinition`].
    #[must_use]
    pub fn from_zone(zone: &ZoneDefinition) -> Self {
        let grid = match zone.build_nav_grid() {
            Ok(grid) => grid,
            Err(err) => panic!("zone '{}' navigation grid must be valid: {err}", zone.id),
        };
        Self {
            zone_id: zone.id.clone(),
            grid,
            half_extent: zone.half_extent,
            spawn_position: Vec3::new(zone.default_entry.x, 0.0, zone.default_entry.z),
        }
    }

    /// Returns the active zone identifier owning this navigation grid.
    #[must_use]
    pub const fn zone_id(&self) -> &ZoneId {
        &self.zone_id
    }

    /// Returns the underlying pure-domain 2D navigation grid.
    #[must_use]
    pub const fn grid(&self) -> &NavGrid2d {
        &self.grid
    }

    /// Returns the half-extent of the active square zone in metres.
    #[must_use]
    pub const fn half_extent(&self) -> f32 {
        self.half_extent
    }

    /// Returns the validated walkable default entry position for the active zone.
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

/// Spawns the ground plane, lighting, landmarks, and zone navigation grid.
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
            .add_systems(
                OnEnter(AppState::InWorld),
                setup_test_environment
                    .before(spawn_player)
                    .before(spawn_camera)
                    .before(spawn_enemies),
            );

        if self.enable_gizmos {
            app.add_systems(Update, draw_origin_axes.run_if(in_state(AppState::InWorld)));
        }
    }
}

/// Spawns ground plane, static obstacles, transition gates, checkpoints, and location trigger markers
/// tagged with [`ZoneScopedEntity`] so zone swaps despawn them cleanly.
pub(crate) fn spawn_zone_environment(
    commands: &mut Commands,
    zone: &ZoneDefinition,
    campaign_state: &CampaignRuntimeState,
    meshes: Option<&mut Assets<Mesh>>,
    materials: Option<&mut Assets<StandardMaterial>>,
) {
    let (Some(meshes), Some(materials)) = (meshes, materials) else {
        commands.spawn((
            GroundPlane,
            ZoneScopedEntity,
            Transform::default(),
            GlobalTransform::default(),
        ));
        return;
    };

    let size = zone.half_extent * 2.0;
    let ground_color = match zone.id.as_str() {
        "zone.forgotten_ruins" => Color::srgb(0.12, 0.14, 0.13),
        "zone.obsidian_sanctum" => Color::srgb(0.11, 0.10, 0.15),
        _ => Color::srgb(0.11, 0.13, 0.16),
    };
    let ground_material = materials.add(StandardMaterial {
        base_color: ground_color,
        perceptual_roughness: 0.88,
        metallic: 0.05,
        ..default()
    });
    commands.spawn((
        GroundPlane,
        ZoneScopedEntity,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(size, size))),
        MeshMaterial3d(ground_material),
    ));

    let obstacle_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.25, 0.30),
        perceptual_roughness: 0.75,
        ..default()
    });
    let spire_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.48, 0.12),
        emissive: LinearRgba::rgb(0.95, 0.42, 0.05),
        perceptual_roughness: 0.25,
        metallic: 0.4,
        ..default()
    });

    for obstacle in &zone.obstacles {
        match *obstacle {
            ObstacleFootprint::Circle { center, radius } => {
                commands.spawn((
                    ZoneScopedEntity,
                    Mesh3d(meshes.add(Cylinder::new(radius, 0.22))),
                    MeshMaterial3d(obstacle_mat.clone()),
                    Transform::from_xyz(center.x, 0.11, center.z),
                ));
                commands.spawn((
                    ZoneScopedEntity,
                    Mesh3d(meshes.add(Cuboid::new(0.36, 0.90, 0.36))),
                    MeshMaterial3d(spire_mat.clone()),
                    Transform::from_xyz(center.x, 0.67, center.z),
                ));
            }
            ObstacleFootprint::Aabb {
                center,
                half_extents,
            } => {
                commands.spawn((
                    ZoneScopedEntity,
                    Mesh3d(meshes.add(Cuboid::new(
                        half_extents.x * 2.0,
                        2.8,
                        half_extents.z * 2.0,
                    ))),
                    MeshMaterial3d(obstacle_mat.clone()),
                    Transform::from_xyz(center.x, 1.4, center.z),
                ));
            }
        }
    }

    // Spawn interactive zone transition portals.
    for tr in &zone.transitions {
        let unlocked = campaign_state.is_transition_unlocked(tr);
        let mat = materials.add(StandardMaterial {
            base_color: if unlocked {
                Color::srgb(0.18, 0.78, 0.72)
            } else {
                Color::srgb(0.62, 0.22, 0.14)
            },
            emissive: if unlocked {
                LinearRgba::rgb(0.25, 1.35, 1.25)
            } else {
                LinearRgba::rgb(0.85, 0.20, 0.10)
            },
            perceptual_roughness: 0.25,
            ..default()
        });
        commands.spawn((
            ZoneScopedEntity,
            TransitionVisualMarker(tr.id.clone()),
            Mesh3d(meshes.add(Cylinder::new(0.75, 1.65))),
            MeshMaterial3d(mat),
            Transform::from_xyz(tr.position.x, 0.825, tr.position.z),
        ));
    }

    // Spawn interactive zone checkpoint braziers.
    for chk in &zone.checkpoints {
        let is_active = campaign_state.active_checkpoint.as_ref() == Some(&chk.id);
        let mat = materials.add(StandardMaterial {
            base_color: if is_active {
                Color::srgb(0.95, 0.72, 0.16)
            } else {
                Color::srgb(0.32, 0.34, 0.40)
            },
            emissive: if is_active {
                LinearRgba::rgb(1.45, 0.92, 0.18)
            } else {
                LinearRgba::rgb(0.12, 0.14, 0.18)
            },
            perceptual_roughness: 0.3,
            ..default()
        });
        commands.spawn((
            ZoneScopedEntity,
            CheckpointVisualMarker(chk.id.clone()),
            Mesh3d(meshes.add(Cylinder::new(0.50, 1.10))),
            MeshMaterial3d(mat),
            Transform::from_xyz(chk.position.x, 0.55, chk.position.z),
        ));
    }

    // Spawn walkable landmark trigger daises.
    for loc in &zone.location_triggers {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.26, 0.72, 0.98),
            emissive: LinearRgba::rgb(0.35, 1.05, 1.65),
            perceptual_roughness: 0.2,
            ..default()
        });
        commands.spawn((
            ZoneScopedEntity,
            Mesh3d(meshes.add(Cylinder::new((loc.trigger_radius * 0.45).max(0.8), 0.08))),
            MeshMaterial3d(mat),
            Transform::from_xyz(loc.position.x, 0.04, loc.position.z),
        ));
    }
}

fn setup_test_environment(
    mut commands: Commands,
    campaign_catalog: Res<GameCampaignCatalog>,
    mut campaign: ResMut<CampaignRuntime>,
    mut nav_world: ResMut<NavWorld>,
    existing_lights: Query<(), With<DirectionalLight>>,
    mut meshes: Option<ResMut<Assets<Mesh>>>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if !campaign_catalog.is_valid() {
        campaign.status_message = "CAMPAIGN CONTENT ERROR — gameplay disabled. Check assets/data and the content validator.".to_owned();
        return;
    }
    if existing_lights.is_empty() && meshes.is_some() {
        commands.spawn((
            DirectionalLight {
                color: Color::srgb(1.0, 0.90, 0.78),
                illuminance: 10_000.0,
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::from_xyz(12.0, 20.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }

    let Some(zone_def) = campaign_catalog.catalog.zone(&campaign.state.current_zone) else {
        *nav_world = NavWorld::courtyard();
        commands.spawn((
            GroundPlane,
            ZoneScopedEntity,
            Transform::default(),
            GlobalTransform::default(),
        ));
        return;
    };

    *nav_world = NavWorld::from_zone(zone_def);
    spawn_zone_environment(
        &mut commands,
        zone_def,
        &campaign.state,
        meshes.as_deref_mut(),
        materials.as_deref_mut(),
    );
}

fn draw_origin_axes(mut gizmos: Gizmos) {
    let origin = Vec3::new(0.0, 0.03, 0.0);
    gizmos.line(origin, origin + Vec3::X * 2.5, Color::srgb(0.9, 0.25, 0.25));
    gizmos.line(origin, origin + Vec3::Y * 2.5, Color::srgb(0.25, 0.9, 0.35));
    gizmos.line(
        origin,
        origin + Vec3::Z * 2.5,
        Color::srgb(0.25, 0.55, 0.95),
    );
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
