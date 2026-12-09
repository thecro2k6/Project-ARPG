//! Mouse cursor ground-plane raycasting and click marker visualization.

use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;

use crate::plugins::camera::MainCamera;
use crate::plugins::world::{GROUND_HALF_EXTENT, GroundPlane};
use crate::states::AppState;

/// Minimum absolute dot product between ray direction and plane normal to avoid
/// parallel or extreme near-horizon intersections.
const MIN_RAY_PLANE_DOT: f32 = 1e-4;

/// Message emitted whenever a left-click intersects the ground plane.
#[derive(Message, Debug, Clone, Copy)]
pub struct GroundClickMessage {
    /// World-space intersection point on the ground plane.
    pub world_position: Vec3,
}

/// Stores the most recently clicked ground coordinate.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct GroundSelection {
    /// Last selected world-space position, if any.
    pub last_world_position: Option<Vec3>,
}

/// Marker component for the visual ground-click indicator entity.
#[derive(Component, Debug)]
pub struct ClickMarker;

/// Registers ground-click raycasting and debug marker visualization.
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<GroundClickMessage>()
            .init_resource::<GroundSelection>()
            .add_systems(OnEnter(AppState::InWorld), spawn_click_marker)
            .add_systems(
                PostUpdate,
                (handle_ground_click, update_click_marker, draw_click_gizmo)
                    .chain()
                    .after(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InWorld)),
            );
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

fn spawn_click_marker(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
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
}

fn handle_ground_click(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_query: Single<(&Camera, &GlobalTransform), (With<MainCamera>, Without<GroundPlane>)>,
    ground_transform: Single<&GlobalTransform, (With<GroundPlane>, Without<MainCamera>)>,
    mut selection: ResMut<GroundSelection>,
    mut click_messages: MessageWriter<GroundClickMessage>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }

    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    let (camera, camera_transform) = *camera_query;
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos) else {
        return;
    };

    let ground_origin = ground_transform.translation();
    let ground_normal = ground_transform.up().as_vec3();

    if let Some(world_pos) = ray_ground_intersection(ray, ground_origin, ground_normal) {
        let local_pos = ground_transform.affine().inverse().transform_point3(world_pos);
        if !is_within_ground_bounds(local_pos, GROUND_HALF_EXTENT) {
            debug!("Ignored ground click outside the finite ground plane");
            return;
        }

        info!(
            "Ground clicked at ({:.2}, {:.2}, {:.2})",
            world_pos.x, world_pos.y, world_pos.z
        );
        selection.last_world_position = Some(world_pos);
        click_messages.write(GroundClickMessage {
            world_position: world_pos,
        });
    } else {
        debug!("Ignored invalid or off-plane ground click ray");
    }
}

fn update_click_marker(
    selection: Res<GroundSelection>,
    marker: Single<(&mut Transform, &mut Visibility), With<ClickMarker>>,
) {
    if !selection.is_changed() {
        return;
    }

    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        let (mut transform, mut visibility) = marker.into_inner();
        transform.translation = Vec3::new(pos.x, pos.y + 0.22, pos.z);
        *visibility = Visibility::Visible;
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
}
