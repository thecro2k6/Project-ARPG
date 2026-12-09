//! Mouse cursor raycasting for enemy targeting and ground movement, plus click marker sync.

use arpg_domain::combat::ray_sphere_intersection;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::plugins::GameplaySet;
use crate::plugins::camera::MainCamera;
use crate::plugins::combat::{
    CombatantDead, CombatantHealth, Enemy, EnemySelectRequest, TargetableProxy,
};
use crate::plugins::player::Player;
use crate::plugins::world::{GROUND_HALF_EXTENT, GroundPlane};
use crate::states::AppState;

/// Minimum absolute dot product between ray direction and plane normal to avoid
/// parallel or extreme near-horizon intersections.
const MIN_RAY_PLANE_DOT: f32 = 1e-4;

/// Message emitted on an initial left mouse press intersecting the ground plane.
#[derive(Message, Debug, Clone, Copy)]
pub struct GroundClickMessage {
    /// World-space intersection point on the ground plane.
    pub world_position: Vec3,
}

/// Move-only cursor navigation sample emitted on press and while held.
#[derive(Message, Debug, Clone, Copy)]
pub struct GroundMoveRequest {
    /// World-space intersection point on the ground plane.
    pub world_position: Vec3,
    /// `false` on initial press (`just_pressed`), `true` while button remains held.
    pub is_held: bool,
}

/// Stores the currently active resolved world-space movement destination, if any.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct GroundSelection {
    /// Active resolved walkable destination in world space, or `None` when idle.
    pub last_world_position: Option<Vec3>,
}

/// Marker component for the visual ground-destination indicator entity.
#[derive(Component, Debug)]
pub struct ClickMarker;

/// Tracks whether the active left mouse button press captured an enemy click or ground movement.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LmbCaptureMode {
    /// Left mouse button is idle or did not hit a valid target/ground on press.
    #[default]
    Idle,
    /// Left mouse press selected an enemy; holding must not emit ground movement commands.
    EnemyClick,
    /// Left mouse press started ground movement; holding continuously samples ground coordinates.
    GroundMove,
}

/// Resource tracking current left-mouse capture mode across press/hold/release frames.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PointerActionState {
    /// Active LMB interaction mode.
    pub mode: LmbCaptureMode,
}

/// Registers cursor raycasting, enemy/ground picking, and destination marker visuals.
#[derive(Debug, Clone, Copy)]
pub struct InputPlugin {
    /// Enables debug circle gizmo rendering (disable in headless tests without `GizmoPlugin`).
    pub enable_gizmos: bool,
}

impl Default for InputPlugin {
    fn default() -> Self {
        Self {
            enable_gizmos: true,
        }
    }
}

impl InputPlugin {
    /// Creates a headless-compatible [`InputPlugin`] without gizmo systems.
    #[must_use]
    pub const fn headless() -> Self {
        Self {
            enable_gizmos: false,
        }
    }
}

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<GroundClickMessage>()
            .add_message::<GroundMoveRequest>()
            .init_resource::<GroundSelection>()
            .init_resource::<PointerActionState>()
            .add_systems(OnEnter(AppState::InWorld), spawn_click_marker)
            .add_systems(Update, handle_ground_click.in_set(GameplaySet::Input))
            .add_systems(Update, update_click_marker.in_set(GameplaySet::VisualSync));

        if self.enable_gizmos {
            app.add_systems(Update, draw_click_gizmo.in_set(GameplaySet::VisualSync));
        }
    }
}

/// Classifies the dedicated move-only left mouse button state:
/// - `Some(false)` on initial press (`just_pressed`)
/// - `Some(true)` while continuously held (`pressed` after initial frame)
/// - `None` when released / not held.
#[must_use]
pub fn classify_move_button(buttons: &ButtonInput<MouseButton>) -> Option<bool> {
    if buttons.just_pressed(MouseButton::Left) {
        Some(false)
    } else if buttons.pressed(MouseButton::Left) {
        Some(true)
    } else {
        None
    }
}

/// Returns whether a point lies within the finite square ground plane bounds.
///
/// The point must be expressed in the ground plane entity's local coordinate space.
#[must_use]
pub fn is_within_ground_bounds(local_position: Vec3, half_extent: f32) -> bool {
    local_position.is_finite()
        && half_extent.is_finite()
        && half_extent > 0.0
        && local_position.x.abs() <= half_extent
        && local_position.z.abs() <= half_extent
}

/// Safely intersects a world-space ray with a plane defined by `plane_origin` and
/// `plane_normal`.
///
/// Rejects non-finite inputs, zero/non-finite normals, parallel/near-parallel rays,
/// and intersections behind the ray origin so invalid inputs never yield `NaN` or
/// infinite coordinates.
#[must_use]
pub fn ray_ground_intersection(
    ray: Ray3d,
    plane_origin: Vec3,
    plane_normal: Vec3,
) -> Option<Vec3> {
    if !ray.origin.is_finite() || !ray.direction.is_finite() || !plane_origin.is_finite() {
        return None;
    }

    let normal_dir = Dir3::new(plane_normal).ok()?;
    let denom = ray.direction.dot(*normal_dir);
    if !denom.is_finite() || denom.abs() < MIN_RAY_PLANE_DOT {
        return None;
    }

    let t = (plane_origin - ray.origin).dot(*normal_dir) / denom;
    if !t.is_finite() || t < 0.0 {
        return None;
    }

    let point = ray.origin + *ray.direction * t;
    if !point.is_finite() {
        return None;
    }

    Some(point)
}

/// Chooses the nearest living enemy spherical hit proxy intersected by `ray`.
///
/// Uses a small distance tolerance with deterministic `Entity::to_bits()` tie-breaking
/// when two proxies intersect at nearly identical depths.
#[must_use]
pub fn pick_nearest_enemy_hit<I>(ray: Ray3d, candidates: I) -> Option<Entity>
where
    I: IntoIterator<Item = (Entity, Vec3, f32)>,
{
    if !ray.origin.is_finite() || !ray.direction.is_finite() {
        return None;
    }

    let ray_origin = [ray.origin.x, ray.origin.y, ray.origin.z];
    let ray_dir = [ray.direction.x, ray.direction.y, ray.direction.z];
    let mut best: Option<(Entity, f32)> = None;

    for (entity, center, radius) in candidates {
        let Some(t) = ray_sphere_intersection(
            ray_origin,
            ray_dir,
            [center.x, center.y, center.z],
            radius,
        ) else {
            continue;
        };

        match best {
            None => best = Some((entity, t)),
            Some((best_entity, best_t)) => {
                if t + 1e-4 < best_t
                    || ((t - best_t).abs() <= 1e-4 && entity.to_bits() < best_entity.to_bits())
                {
                    best = Some((entity, t));
                }
            }
        }
    }

    best.map(|(entity, _)| entity)
}

#[derive(SystemParam)]
struct InputPickQueries<'w, 's> {
    window_query: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera_query: Query<
        'w,
        's,
        (&'static Camera, &'static GlobalTransform),
        (With<MainCamera>, Without<GroundPlane>, Without<Enemy>),
    >,
    ground_query: Query<
        'w,
        's,
        &'static GlobalTransform,
        (With<GroundPlane>, Without<MainCamera>, Without<Enemy>),
    >,
    player_query: Query<'w, 's, &'static CombatantHealth, (With<Player>, Without<Enemy>)>,
    enemy_query: Query<
        'w,
        's,
        (
            Entity,
            &'static GlobalTransform,
            &'static TargetableProxy,
            &'static CombatantHealth,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
}

fn spawn_click_marker(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let marker_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.96, 0.62, 0.04),
            emissive: LinearRgba::rgb(1.4, 0.75, 0.08),
            perceptual_roughness: 0.25,
            ..default()
        });

        commands.spawn((
            ClickMarker,
            Mesh3d(meshes.add(Sphere::new(0.22))),
            MeshMaterial3d(marker_mat),
            Transform::from_xyz(0.0, 0.22, 0.0),
            Visibility::Hidden,
        ));
    } else {
        commands.spawn((
            ClickMarker,
            Transform::from_xyz(0.0, 0.22, 0.0),
            GlobalTransform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Resolution produced when evaluating a cursor ray against enemy hit proxies and the ground plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerRayOutcome {
    /// No command should be emitted (held after enemy click or invalid/off-bounds ray).
    Ignored,
    /// A living enemy proxy was selected on initial press.
    SelectedEnemy(Entity),
    /// A valid ground coordinate was hit on press or held drag.
    MoveGround {
        /// World-space intersection point on the ground plane.
        world_position: Vec3,
        /// `false` on initial press, `true` while button remains held.
        is_held: bool,
    },
}

/// Evaluates an unprojected world ray against living enemy proxies first (on initial press)
/// and falls back to bounded ground intersection, maintaining [`PointerActionState`].
pub fn evaluate_pointer_ray<I>(
    ray: Ray3d,
    is_held: bool,
    pointer_state: &mut PointerActionState,
    ground_transform: &GlobalTransform,
    enemy_candidates: I,
) -> PointerRayOutcome
where
    I: IntoIterator<Item = (Entity, Vec3, f32)>,
{
    if is_held && pointer_state.mode == LmbCaptureMode::EnemyClick {
        return PointerRayOutcome::Ignored;
    }

    if !is_held && let Some(enemy) = pick_nearest_enemy_hit(ray, enemy_candidates) {
        pointer_state.mode = LmbCaptureMode::EnemyClick;
        return PointerRayOutcome::SelectedEnemy(enemy);
    }

    let ground_origin = ground_transform.translation();
    let ground_normal = ground_transform.up().as_vec3();

    if let Some(world_pos) = ray_ground_intersection(ray, ground_origin, ground_normal) {
        let local_pos = ground_transform.affine().inverse().transform_point3(world_pos);
        if !is_within_ground_bounds(local_pos, GROUND_HALF_EXTENT) {
            debug!("Ignored ground cursor sample outside the finite ground plane");
            return PointerRayOutcome::Ignored;
        }

        if !is_held {
            pointer_state.mode = LmbCaptureMode::GroundMove;
        }
        return PointerRayOutcome::MoveGround {
            world_position: world_pos,
            is_held,
        };
    }

    debug!("Ignored invalid or off-plane ground click ray");
    PointerRayOutcome::Ignored
}

fn handle_ground_click(
    buttons: Res<ButtonInput<MouseButton>>,
    mut pointer_state: ResMut<PointerActionState>,
    queries: InputPickQueries,
    mut enemy_requests: MessageWriter<EnemySelectRequest>,
    mut move_requests: MessageWriter<GroundMoveRequest>,
    mut click_messages: MessageWriter<GroundClickMessage>,
) {
    if let Ok(player_health) = queries.player_query.single()
        && player_health.health.is_dead()
    {
        pointer_state.mode = LmbCaptureMode::Idle;
        return;
    }

    let Some(is_held) = classify_move_button(&buttons) else {
        pointer_state.mode = LmbCaptureMode::Idle;
        return;
    };

    if is_held && pointer_state.mode == LmbCaptureMode::EnemyClick {
        return;
    }

    let Ok(window) = queries.window_query.single() else {
        return;
    };
    let Ok((camera, camera_transform)) = queries.camera_query.single() else {
        return;
    };
    let Ok(ground_transform) = queries.ground_query.single() else {
        return;
    };

    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos) else {
        return;
    };

    let candidates = queries
        .enemy_query
        .iter()
        .filter(|(_, _, _, health)| health.health.is_alive())
        .map(|(entity, global_tf, proxy, _)| {
            (entity, global_tf.translation() + proxy.local_offset, proxy.radius)
        });

    match evaluate_pointer_ray(
        ray,
        is_held,
        &mut pointer_state,
        ground_transform,
        candidates,
    ) {
        PointerRayOutcome::SelectedEnemy(enemy) => {
            enemy_requests.write(EnemySelectRequest { enemy });
        }
        PointerRayOutcome::MoveGround {
            world_position,
            is_held,
        } => {
            if !is_held {
                info!(
                    "Ground clicked at ({:.2}, {:.2}, {:.2})",
                    world_position.x, world_position.y, world_position.z
                );
                click_messages.write(GroundClickMessage { world_position });
            }
            move_requests.write(GroundMoveRequest {
                world_position,
                is_held,
            });
        }
        PointerRayOutcome::Ignored => {}
    }
}

fn update_click_marker(
    selection: Res<GroundSelection>,
    mut marker_query: Query<(&mut Transform, &mut Visibility), With<ClickMarker>>,
) {
    if !selection.is_changed() {
        return;
    }

    let Ok((mut transform, mut visibility)) = marker_query.single_mut() else {
        return;
    };

    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        transform.translation = Vec3::new(pos.x, pos.y + 0.22, pos.z);
        *visibility = Visibility::Visible;
    } else {
        *visibility = Visibility::Hidden;
    }
}

fn draw_click_gizmo(selection: Res<GroundSelection>, mut gizmos: Gizmos) {
    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        let isometry = Isometry3d::new(
            pos + Vec3::Y * 0.04,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        );
        gizmos.circle(isometry, 0.75, Color::srgb(0.96, 0.62, 0.04));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_button_classification_tracks_press_hold_and_release() {
        let mut buttons = ButtonInput::<MouseButton>::default();
        assert_eq!(classify_move_button(&buttons), None);

        buttons.press(MouseButton::Left);
        assert_eq!(classify_move_button(&buttons), Some(false));

        buttons.clear_just_pressed(MouseButton::Left);
        assert_eq!(classify_move_button(&buttons), Some(true));

        buttons.release(MouseButton::Left);
        assert_eq!(classify_move_button(&buttons), None);
    }

    #[test]
    fn ground_bounds_accept_edges_and_reject_outside_or_invalid_points() {
        assert!(is_within_ground_bounds(Vec3::new(32.0, 0.0, -32.0), 32.0));
        assert!(is_within_ground_bounds(Vec3::ZERO, 32.0));
        assert!(!is_within_ground_bounds(Vec3::new(32.001, 0.0, 0.0), 32.0));
        assert!(!is_within_ground_bounds(Vec3::new(0.0, 0.0, -32.001), 32.0));
        assert!(!is_within_ground_bounds(Vec3::NAN, 32.0));
        assert!(!is_within_ground_bounds(Vec3::ZERO, f32::INFINITY));
    }

    #[test]
    fn ray_intersects_ground_plane_at_expected_coordinate() {
        let Ok(dir) = Dir3::from_xyz(0.5, -1.0, -0.25) else {
            panic!("expected valid ray direction");
        };
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), dir);
        let hit = ray_ground_intersection(ray, Vec3::ZERO, Vec3::Y);
        assert!(hit.is_some());
        if let Some(pt) = hit {
            assert!(pt.is_finite());
            assert!((pt.x - 5.0).abs() < 1e-4);
            assert!(pt.y.abs() < 1e-4);
            assert!((pt.z + 2.5).abs() < 1e-4);
        }
    }

    #[test]
    fn parallel_and_near_parallel_rays_return_none() {
        let parallel = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), Dir3::X);
        assert!(ray_ground_intersection(parallel, Vec3::ZERO, Vec3::Y).is_none());

        let Ok(grazing_dir) = Dir3::from_xyz(1.0, -1e-6, 0.0) else {
            panic!("expected valid grazing direction");
        };
        let grazing = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), grazing_dir);
        assert!(ray_ground_intersection(grazing, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn intersection_behind_ray_origin_returns_none() {
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), Dir3::Y);
        assert!(ray_ground_intersection(ray, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn invalid_non_finite_and_zero_normal_inputs_return_none() {
        let nan_ray = Ray3d::new(Vec3::NAN, Dir3::NEG_Y);
        assert!(ray_ground_intersection(nan_ray, Vec3::ZERO, Vec3::Y).is_none());

        let valid_ray = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), Dir3::NEG_Y);
        assert!(ray_ground_intersection(valid_ray, Vec3::ZERO, Vec3::ZERO).is_none());
        assert!(ray_ground_intersection(valid_ray, Vec3::INFINITY, Vec3::Y).is_none());
    }

    #[test]
    fn pick_nearest_enemy_hit_chooses_closest_and_breaks_ties_deterministically() {
        let e_far = Entity::from_bits(10);
        let e_near = Entity::from_bits(20);
        let e_tie_low = Entity::from_bits(3);
        let e_tie_high = Entity::from_bits(99);
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), Dir3::NEG_Y);

        let picked = pick_nearest_enemy_hit(
            ray,
            [
                (e_far, Vec3::new(0.0, 1.0, 0.0), 0.7),
                (e_near, Vec3::new(0.0, 4.0, 0.0), 0.7),
            ],
        );
        assert_eq!(picked, Some(e_near));

        let tied = pick_nearest_enemy_hit(
            ray,
            [
                (e_tie_high, Vec3::new(0.0, 2.0, 0.0), 0.7),
                (e_tie_low, Vec3::new(0.0, 2.0, 0.0), 0.7),
            ],
        );
        assert_eq!(tied, Some(e_tie_low));
    }
}
