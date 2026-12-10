//! Fixed-angle isometric-style 3D camera with smoothed player follow and zone-edge clamping.

use bevy::camera::ScalingMode;
use bevy::prelude::*;

use crate::plugins::GameplaySet;
use crate::plugins::player::Player;
use crate::plugins::world::NavWorld;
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

/// Configurable player-follow damping and zone-edge framing parameters.
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct CameraFollowConfig {
    /// Exponential damping rate in `s^-1` (`10.0` provisional).
    pub smoothing: f32,
    /// Vertical focal offset above the ground plane (`0.0` default).
    pub focus_y_offset: f32,
    /// Minimum margin kept inside zone edges when clamping [`CameraTarget`].
    pub edge_margin: f32,
    /// Maximum frame delta clamped during follow interpolation in seconds.
    pub max_step_dt: f32,
}

impl Default for CameraFollowConfig {
    fn default() -> Self {
        Self {
            smoothing: 10.0,
            focus_y_offset: 0.0,
            edge_margin: 8.0,
            max_step_dt: 0.05,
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

/// Registers the isometric camera resources, follow smoothing, and projection sync.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraConfig>()
            .init_resource::<CameraFollowConfig>()
            .init_resource::<CameraTarget>()
            .add_systems(OnEnter(AppState::InWorld), spawn_camera)
            .add_systems(
                Update,
                sync_camera_projection
                    .run_if(in_state(AppState::InWorld))
                    .run_if(resource_changed::<CameraConfig>)
                    // Projection/config changes run before the per-frame follow system.
                    // This leaves follow_player_camera as the sole final writer of
                    // the camera Transform for the frame.
                    .before(follow_player_camera),
            )
            .add_systems(
                Update,
                follow_player_camera.in_set(GameplaySet::CameraFollow),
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
    let distance = safe_camera_distance(config.distance);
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

/// Clamps a desired focal target inside `[-(half_extent - edge_margin), +(half_extent - edge_margin)]`
/// and guards against non-finite inputs.
#[must_use]
pub fn clamp_camera_target_to_zone(
    desired: Vec3,
    zone_half_extent: f32,
    edge_margin: f32,
    focus_y_offset: f32,
) -> Vec3 {
    let safe_desired = if desired.is_finite() {
        desired
    } else {
        Vec3::ZERO
    };
    let safe_half = if zone_half_extent.is_finite() && zone_half_extent > 0.0 {
        zone_half_extent
    } else {
        32.0
    };
    let safe_margin = if edge_margin.is_finite() && edge_margin >= 0.0 {
        edge_margin
    } else {
        0.0
    };
    let safe_y = if focus_y_offset.is_finite() {
        focus_y_offset
    } else {
        0.0
    };
    let limit = (safe_half - safe_margin).max(0.0);

    Vec3::new(
        safe_desired.x.clamp(-limit, limit),
        safe_y,
        safe_desired.z.clamp(-limit, limit),
    )
}

/// Frame-rate-independent exponential smoothing toward `desired`.
#[must_use]
pub fn damp_camera_target(
    current: Vec3,
    desired: Vec3,
    dt_seconds: f32,
    config: &CameraFollowConfig,
) -> Vec3 {
    let safe_desired = if desired.is_finite() {
        desired
    } else {
        Vec3::ZERO
    };
    let safe_current = if current.is_finite() {
        current
    } else {
        safe_desired
    };

    if !dt_seconds.is_finite() || dt_seconds <= 0.0 {
        return safe_current;
    }

    let max_dt = if config.max_step_dt.is_finite() && config.max_step_dt > 0.0 {
        config.max_step_dt
    } else {
        0.05
    };
    let smoothing = if config.smoothing.is_finite() && config.smoothing > 0.0 {
        config.smoothing
    } else {
        return safe_desired;
    };

    let dt = dt_seconds.min(max_dt);
    let alpha = 1.0 - (-smoothing * dt).exp();
    safe_current.lerp(safe_desired, alpha.clamp(0.0, 1.0))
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

pub(crate) fn spawn_camera(
    mut commands: Commands,
    config: Res<CameraConfig>,
    follow_config: Res<CameraFollowConfig>,
    nav_world: Res<NavWorld>,
    mut target: ResMut<CameraTarget>,
) {
    target.position = clamp_camera_target_to_zone(
        nav_world.spawn_position(),
        nav_world.half_extent(),
        follow_config.edge_margin,
        follow_config.focus_y_offset,
    );

    commands.spawn((
        MainCamera,
        Camera3d::default(),
        build_projection(&config),
        compute_camera_transform(target.position, &config),
    ));
}

fn sync_camera_projection(
    config: Res<CameraConfig>,
    mut query: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
    target: Res<CameraTarget>,
) {
    for (mut transform, mut projection) in &mut query {
        *projection = build_projection(&config);
        *transform = compute_camera_transform(target.position, &config);
    }
}

fn follow_player_camera(
    time: Res<Time>,
    config: Res<CameraConfig>,
    follow_config: Res<CameraFollowConfig>,
    nav_world: Res<NavWorld>,
    mut target: ResMut<CameraTarget>,
    player_query: Query<&Transform, (With<Player>, Without<MainCamera>)>,
    mut camera_query: Query<&mut Transform, (With<MainCamera>, Without<Player>)>,
) {
    let Ok(player_transform) = player_query.single() else {
        return;
    };

    let desired = clamp_camera_target_to_zone(
        player_transform.translation,
        nav_world.half_extent(),
        follow_config.edge_margin,
        follow_config.focus_y_offset,
    );
    target.position = damp_camera_target(
        target.position,
        desired,
        time.delta_secs(),
        &follow_config,
    );

    for mut cam_transform in &mut camera_query {
        *cam_transform = compute_camera_transform(target.position, &config);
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

    #[test]
    fn camera_target_clamps_to_zone_edge_margin() {
        let clamped = clamp_camera_target_to_zone(Vec3::new(31.5, 2.0, -30.0), 32.0, 8.0, 0.0);
        assert_eq!(clamped, Vec3::new(24.0, 0.0, -24.0));

        let safe_nan = clamp_camera_target_to_zone(Vec3::NAN, 32.0, 8.0, f32::NAN);
        assert_eq!(safe_nan, Vec3::ZERO);
    }

    #[test]
    fn camera_follow_damps_smoothly_and_handles_large_dt() {
        let follow = CameraFollowConfig::default();
        let stepped = damp_camera_target(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 0.016, &follow);
        assert!(stepped.x > 0.0 && stepped.x < 10.0);

        let clamped_dt = damp_camera_target(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 10.0, &follow);
        let at_max = damp_camera_target(Vec3::ZERO, Vec3::new(10.0, 0.0, 0.0), 0.05, &follow);
        assert!((clamped_dt.x - at_max.x).abs() < 1e-5);
    }
}
