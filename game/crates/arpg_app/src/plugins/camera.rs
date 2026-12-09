//! Fixed-angle isometric-style 3D camera foundation.

use bevy::camera::ScalingMode;
use bevy::prelude::*;

use crate::states::AppState;

/// Selects between narrow-FOV isometric perspective and true orthographic projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraProjectionMode {
    /// Narrow-FOV perspective projection with subtle depth cues.
    #[default]
    Perspective,
    /// Parallel orthographic projection.
    Orthographic,
}

/// Configurable camera rig parameters.
#[derive(Resource, Debug, Clone)]
pub struct CameraConfig {
    /// Vertical pitch above the ground plane in degrees (clamped to `15.0..=85.0`).
    pub pitch_degrees: f32,
    /// Horizontal yaw around the vertical Y axis in degrees.
    pub yaw_degrees: f32,
    /// Distance from [`CameraTarget`] to the camera eye.
    pub distance: f32,
    /// Vertical field of view in degrees when using perspective projection.
    pub fov_degrees: f32,
    /// Active projection mode.
    pub projection_mode: CameraProjectionMode,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            pitch_degrees: 48.0,
            yaw_degrees: 45.0,
            distance: 18.0,
            fov_degrees: 38.0,
            projection_mode: CameraProjectionMode::Perspective,
        }
    }
}

/// World-space focal point followed by the isometric camera.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CameraTarget {
    /// Target focal position in world space.
    pub position: Vec3,
}

/// Marker component for the primary 3D camera entity.
#[derive(Component, Debug)]
pub struct MainCamera;

/// Registers the isometric camera resources and systems.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraConfig>()
            .init_resource::<CameraTarget>()
            .add_systems(OnEnter(AppState::InWorld), spawn_camera)
            .add_systems(
                Update,
                sync_camera_to_target
                    .run_if(in_state(AppState::InWorld))
                    .run_if(resource_changed::<CameraConfig>.or(resource_changed::<CameraTarget>)),
            );
    }
}

/// Computes the camera [`Transform`] from a focal target and [`CameraConfig`].
#[must_use]
pub fn compute_camera_transform(target: Vec3, config: &CameraConfig) -> Transform {
    let safe_target = if target.is_finite() {
        target
    } else {
        Vec3::ZERO
    };
    let distance = if config.distance.is_finite() {
        config.distance.clamp(4.0, 60.0)
    } else {
        18.0
    };
    let pitch = if config.pitch_degrees.is_finite() {
        config.pitch_degrees.clamp(15.0, 85.0).to_radians()
    } else {
        48.0_f32.to_radians()
    };
    let yaw = if config.yaw_degrees.is_finite() {
        config.yaw_degrees.to_radians()
    } else {
        45.0_f32.to_radians()
    };

    let horiz = pitch.cos() * distance;
    let offset = Vec3::new(yaw.sin() * horiz, pitch.sin() * distance, yaw.cos() * horiz);

    Transform::from_translation(safe_target + offset).looking_at(safe_target, Vec3::Y)
}

fn safe_camera_distance(distance: f32) -> f32 {
    if distance.is_finite() {
        distance.clamp(4.0, 60.0)
    } else {
        18.0
    }
}

fn safe_fov_radians(fov_degrees: f32) -> f32 {
    let degrees = if fov_degrees.is_finite() {
        fov_degrees
    } else {
        38.0
    };
    degrees.clamp(20.0, 85.0).to_radians()
}

fn build_projection(config: &CameraConfig) -> Projection {
    match config.projection_mode {
        CameraProjectionMode::Perspective => Projection::Perspective(PerspectiveProjection {
            fov: safe_fov_radians(config.fov_degrees),
            near: 0.25,
            far: 200.0,
            ..default()
        }),
        CameraProjectionMode::Orthographic => {
            Projection::Orthographic(OrthographicProjection {
                near: -100.0,
                far: 200.0,
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: safe_camera_distance(config.distance) * 0.85,
                },
                ..OrthographicProjection::default_3d()
            })
        }
    }
}

fn spawn_camera(mut commands: Commands, config: Res<CameraConfig>, target: Res<CameraTarget>) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        build_projection(&config),
        compute_camera_transform(target.position, &config),
    ));
}

fn sync_camera_to_target(
    config: Res<CameraConfig>,
    target: Res<CameraTarget>,
    mut query: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    for (mut transform, mut projection) in &mut query {
        *transform = compute_camera_transform(target.position, &config);
        *projection = build_projection(&config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_settings_fall_back_for_non_finite_values() {
        assert!(safe_fov_radians(f32::NAN).is_finite());
        assert!(safe_fov_radians(f32::INFINITY).is_finite());
        assert!((safe_fov_radians(10.0).to_degrees() - 20.0).abs() < 1e-4);
        assert!((safe_fov_radians(100.0).to_degrees() - 85.0).abs() < 1e-4);
        assert_eq!(safe_camera_distance(f32::NAN), 18.0);
        assert_eq!(safe_camera_distance(f32::INFINITY), 18.0);
        assert_eq!(safe_camera_distance(1.0), 4.0);
        assert_eq!(safe_camera_distance(100.0), 60.0);
    }

    #[test]
    fn camera_sits_above_ground_and_faces_target() {
        let cfg = CameraConfig::default();
        let target = Vec3::ZERO;
        let transform = compute_camera_transform(target, &cfg);

        assert!(transform.translation.is_finite());
        assert!(transform.translation.y > 5.0);
        let forward = transform.forward().as_vec3();
        let expected_dir = (target - transform.translation).normalize();
        assert!(forward.dot(expected_dir) > 0.999);
    }

    #[test]
    fn non_finite_camera_inputs_fall_back_safely() {
        let cfg = CameraConfig {
            pitch_degrees: f32::NAN,
            yaw_degrees: f32::INFINITY,
            distance: f32::NEG_INFINITY,
            ..default()
        };
        let transform = compute_camera_transform(Vec3::NAN, &cfg);
        assert!(transform.translation.is_finite());
        assert!(transform.rotation.is_finite());
    }
}
