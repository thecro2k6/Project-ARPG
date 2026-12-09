//! Central Bevy application builder.

use bevy::app::AppExit;
use bevy::input::InputPlugin as BevyInputPlugin;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::transform::TransformPlugin;
use bevy::window::WindowResolution;

use crate::plugins::{CameraPlugin, CorePlugin, InputPlugin, PlayerPlugin, WorldPlugin};

/// Builds the full graphical Bevy application for Project ARPG.
#[must_use]
pub fn build_app() -> App {
    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Project ARPG — Phase 1".to_owned(),
                    resolution: WindowResolution::new(1920, 1080),
                    ..default()
                }),
                ..default()
            })
            .set(LogPlugin {
                level: Level::INFO,
                filter: "wgpu=error,naga=warn,arpg_app=info".to_owned(),
                ..default()
            }),
    )
    .add_plugins((
        CorePlugin,
        CameraPlugin,
        WorldPlugin::default(),
        InputPlugin::default(),
        PlayerPlugin,
    ));

    app
}

/// Builds a headless Bevy application for state and lifecycle tests.
#[must_use]
pub fn build_headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, CorePlugin));
    app
}

/// Builds a headless Bevy application running the full Phase 1 gameplay plugins
/// (`Input -> Navigation -> Movement -> CameraFollow -> VisualSync`) without
/// requiring a GPU window or rendering backend.
#[must_use]
pub fn build_headless_gameplay_app() -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        StatesPlugin,
        TransformPlugin,
        BevyInputPlugin,
        CorePlugin,
        CameraPlugin,
        WorldPlugin::headless(),
        InputPlugin::headless(),
        PlayerPlugin,
    ));
    app
}

/// Launches the Bevy application loop.
pub fn run() -> AppExit {
    build_app().run()
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use arpg_domain::movement::MovementPhase;
    use arpg_domain::navigation::PlanarPoint;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::plugins::camera::{
        CameraConfig, CameraFollowConfig, CameraTarget, MainCamera, compute_camera_transform,
    };
    use crate::plugins::input::{ClickMarker, GroundMoveRequest, GroundSelection};
    use crate::plugins::player::{Player, PlayerMovementModifiers, PlayerMovementState};
    use crate::plugins::world::NavWorld;
    use crate::states::AppState;

    fn setup_in_world_gameplay_app() -> App {
        let mut app = build_headless_gameplay_app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(
            Duration::from_secs_f64(1.0 / 60.0),
        ));
        // Frame 1 requests Boot -> InWorld; Frame 2 enters InWorld and spawns entities.
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InWorld
        );
        app
    }

    fn player_translation(app: &mut App) -> Vec3 {
        let mut query = app.world_mut().query_filtered::<&Transform, With<Player>>();
        let Ok(transform) = query.single(app.world()) else {
            panic!("expected single Player entity");
        };
        transform.translation
    }

    fn player_phase(app: &mut App) -> MovementPhase {
        let mut query = app
            .world_mut()
            .query_filtered::<&PlayerMovementState, With<Player>>();
        let Ok(movement) = query.single(app.world()) else {
            panic!("expected single PlayerMovementState");
        };
        movement.state.phase
    }

    fn click_marker_state(app: &mut App) -> (Vec3, Visibility) {
        let mut query = app
            .world_mut()
            .query_filtered::<(&Transform, &Visibility), With<ClickMarker>>();
        let Ok((transform, visibility)) = query.single(app.world()) else {
            panic!("expected single ClickMarker entity");
        };
        (transform.translation, *visibility)
    }

    #[test]
    fn headless_app_transitions_from_boot_to_in_world() {
        let mut app = build_headless_app();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Boot
        );

        // State transitions are applied before Update; the transition requested
        // by the first Update is therefore observed on the following frame.
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Boot
        );

        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InWorld
        );
    }

    #[test]
    fn player_spawns_on_walkable_ground_and_camera_snaps_to_spawn() {
        let mut app = setup_in_world_gameplay_app();
        let spawn = app.world().resource::<NavWorld>().spawn_position();
        let pos = player_translation(&mut app);
        assert_eq!(pos, Vec3::new(spawn.x, 0.0, spawn.z));
        assert!(
            app.world()
                .resource::<NavWorld>()
                .grid()
                .is_world_point_clear(PlanarPoint::new(pos.x, pos.z))
        );
        assert_eq!(
            app.world().resource::<CameraTarget>().position,
            Vec3::new(spawn.x, 0.0, spawn.z)
        );
        let (_, visibility) = click_marker_state(&mut app);
        assert_eq!(visibility, Visibility::Hidden);
    }

    #[test]
    fn short_click_moves_player_to_destination_and_hides_marker_on_arrival() {
        let mut app = setup_in_world_gameplay_app();
        let target = Vec3::new(0.0, 0.0, 7.5);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: target,
            is_held: false,
        });

        app.update();
        assert_eq!(player_phase(&mut app), MovementPhase::Moving);
        let (marker_pos, marker_vis) = click_marker_state(&mut app);
        assert_eq!(marker_vis, Visibility::Visible);
        assert!((marker_pos - Vec3::new(0.0, 0.22, 7.5)).length() < 1e-4);

        for _ in 0..180 {
            app.update();
            let pos = player_translation(&mut app);
            assert!(pos.z <= target.z + 1e-4, "must never overshoot target");
            if player_phase(&mut app) == MovementPhase::Idle {
                break;
            }
        }

        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        let final_pos = player_translation(&mut app);
        assert!((final_pos - target).length() < 1e-4);
        let mut rot_query = app.world_mut().query_filtered::<&Transform, With<Player>>();
        let Ok(player_tf) = rot_query.single(app.world()) else {
            panic!("expected single Player entity");
        };
        let forward = player_tf.rotation * Vec3::NEG_Z;
        assert!(
            forward.z > 0.99,
            "expected player forward to face +Z travel direction, got {forward:?}"
        );
        let (_, final_vis) = click_marker_state(&mut app);
        assert_eq!(final_vis, Visibility::Hidden);
        assert!(
            app.world()
                .resource::<GroundSelection>()
                .last_world_position
                .is_none()
        );
    }

    #[test]
    fn held_retarget_updates_destination_and_release_preserves_route() {
        let mut app = setup_in_world_gameplay_app();
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(4.0, 0.0, 3.5),
            is_held: false,
        });
        for _ in 0..15 {
            app.update();
        }

        let updated_target = Vec3::new(4.0, 0.0, 8.5);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: updated_target,
            is_held: true,
        });
        app.update();

        assert_eq!(
            app.world()
                .resource::<GroundSelection>()
                .last_world_position,
            Some(updated_target)
        );

        // Sending an out-of-bounds target while moving must preserve the valid route.
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(50.0, 0.0, 50.0),
            is_held: true,
        });
        app.update();
        assert_eq!(
            app.world()
                .resource::<GroundSelection>()
                .last_world_position,
            Some(updated_target)
        );

        // Stop sending messages (simulate button release); player finishes route to latest target.
        for _ in 0..240 {
            app.update();
            if player_phase(&mut app) == MovementPhase::Idle {
                break;
            }
        }

        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert!((player_translation(&mut app) - updated_target).length() < 1e-4);
    }

    #[test]
    fn new_click_replaces_destination_without_teleport_or_lateral_drift() {
        let mut app = setup_in_world_gameplay_app();
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(12.0, 0.0, 3.5),
            is_held: false,
        });
        for _ in 0..25 {
            app.update();
        }
        let pos_before_flip = player_translation(&mut app);
        assert!(pos_before_flip.x > 0.5);

        // Immediately reverse 180 degrees.
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(-4.0, 0.0, 3.5),
            is_held: false,
        });
        app.update();
        let pos_after_flip = player_translation(&mut app);
        assert!((pos_after_flip - pos_before_flip).length() < 0.15);
        assert!((pos_after_flip.z - 3.5).abs() < 1e-4);

        app.update();
        let next_pos = player_translation(&mut app);
        assert!(next_pos.x < pos_after_flip.x);
        assert!((next_pos.z - 3.5).abs() < 1e-4);
    }

    #[test]
    fn movement_routes_around_courtyard_pillar_and_clamps_blocked_clicks() {
        let mut app = setup_in_world_gameplay_app();

        // Click directly inside the NE pillar at (7.5, 7.5): marker must clamp outside pillar.
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(7.5, 0.0, 7.5),
            is_held: false,
        });
        app.update();
        let clamped_dest = app
            .world()
            .resource::<GroundSelection>()
            .last_world_position;
        assert!(clamped_dest.is_some());
        if let Some(dest) = clamped_dest {
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(PlanarPoint::new(dest.x, dest.z))
            );
        }

        // Now route cleanly from one side of the NE pillar (4.25, 7.25) to the far side (10.75, 7.75).
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(4.25, 0.0, 7.25),
            is_held: false,
        });
        for _ in 0..240 {
            app.update();
            if player_phase(&mut app) == MovementPhase::Idle {
                break;
            }
        }
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);

        let far_side = Vec3::new(10.75, 0.0, 7.75);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: far_side,
            is_held: false,
        });

        for _ in 0..300 {
            app.update();
            let pos = player_translation(&mut app);
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(PlanarPoint::new(pos.x, pos.z)),
                "player entered blocked cell at ({:.2}, {:.2})",
                pos.x,
                pos.z
            );
            if player_phase(&mut app) == MovementPhase::Idle {
                break;
            }
        }
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert!((player_translation(&mut app) - far_side).length() < 1e-4);
    }

    #[test]
    fn camera_tracks_player_and_clamps_to_zone_edge_margin() {
        let mut app = setup_in_world_gameplay_app();
        let half_extent = app.world().resource::<NavWorld>().half_extent();
        let edge_margin = app.world().resource::<CameraFollowConfig>().edge_margin;
        let max_cam_coord = half_extent - edge_margin;

        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(30.0, 0.0, 30.0),
            is_held: false,
        });

        // Advance one step and verify Projection is not mutated by CameraFollow alone.
        app.update();
        {
            let mut proj_query = app
                .world_mut()
                .query_filtered::<Ref<Projection>, With<MainCamera>>();
            let Ok(proj_ref) = proj_query.single(app.world()) else {
                panic!("expected single MainCamera projection");
            };
            assert!(
                !proj_ref.is_changed(),
                "camera follow ticks must not rebuild Projection"
            );
        }

        for _ in 0..900 {
            app.update();
            if player_phase(&mut app) == MovementPhase::Idle {
                break;
            }
        }
        // Let camera follow finish settling after arrival.
        for _ in 0..90 {
            app.update();
        }

        let player_pos = player_translation(&mut app);
        assert!((player_pos - Vec3::new(30.0, 0.0, 30.0)).length() < 1e-3);

        let cam_target = app.world().resource::<CameraTarget>().position;
        assert!(cam_target.x <= max_cam_coord + 1e-4);
        assert!(cam_target.z <= max_cam_coord + 1e-4);
        assert!((cam_target.x - max_cam_coord).abs() < 0.05);
        assert!((cam_target.z - max_cam_coord).abs() < 0.05);

        let mut cam_query = app
            .world_mut()
            .query_filtered::<&Transform, With<MainCamera>>();
        let Ok(cam_transform) = cam_query.single(app.world()) else {
            panic!("expected single MainCamera entity");
        };
        assert!(cam_transform.translation.x > max_cam_coord);
    }

    #[test]
    fn camera_config_sync_runs_before_final_follow_transform_update() {
        let mut app = setup_in_world_gameplay_app();

        // Move the player directly to create a changed follow target in the same
        // frame that the camera configuration and projection are changed.
        {
            let mut player_query = app
                .world_mut()
                .query_filtered::<&mut Transform, With<Player>>();
            let Ok(mut player_transform) = player_query.single_mut(app.world_mut()) else {
                panic!("expected single Player entity");
            };
            player_transform.translation = Vec3::new(12.0, 0.0, 10.0);
        }
        {
            let mut config = app.world_mut().resource_mut::<CameraConfig>();
            config.yaw_degrees = 70.0;
            config.distance = 22.0;
        }

        app.update();

        let target = app.world().resource::<CameraTarget>().position;
        let config = app.world().resource::<CameraConfig>();
        let expected = compute_camera_transform(target, config);
        let mut camera_query = app
            .world_mut()
            .query_filtered::<(&Transform, Ref<Projection>), With<MainCamera>>();
        let Ok((actual_transform, projection)) = camera_query.single(app.world()) else {
            panic!("expected single MainCamera entity");
        };

        assert!(projection.is_changed(), "camera config must rebuild Projection");
        assert!(
            actual_transform.translation.distance(expected.translation) < 1e-4,
            "camera follow must write the final transform after projection sync"
        );
        assert!(
            actual_transform.rotation.dot(expected.rotation).abs() > 0.99999,
            "camera transform must use the updated configuration and final target"
        );
    }

    #[test]
    fn zero_action_speed_pauses_player_without_clearing_route() {
        let mut app = setup_in_world_gameplay_app();
        let target = Vec3::new(0.0, 0.0, 9.5);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: target,
            is_held: false,
        });
        for _ in 0..15 {
            app.update();
        }
        let frozen_pos = player_translation(&mut app);

        {
            let mut mods_query = app
                .world_mut()
                .query_filtered::<&mut PlayerMovementModifiers, With<Player>>();
            let Ok(mut mods) = mods_query.single_mut(app.world()) else {
                panic!("expected single PlayerMovementModifiers");
            };
            mods.modifiers.action_speed_multiplier = 0.0;
        }

        for _ in 0..10 {
            app.update();
        }
        assert_eq!(player_translation(&mut app), frozen_pos);
        assert_eq!(player_phase(&mut app), MovementPhase::Moving);
        assert_eq!(
            app.world()
                .resource::<GroundSelection>()
                .last_world_position,
            Some(target)
        );

        {
            let mut mods_query = app
                .world_mut()
                .query_filtered::<&mut PlayerMovementModifiers, With<Player>>();
            let Ok(mut mods) = mods_query.single_mut(app.world()) else {
                panic!("expected single PlayerMovementModifiers");
            };
            mods.modifiers.action_speed_multiplier = 1.0;
        }

        for _ in 0..240 {
            app.update();
            if player_phase(&mut app) == MovementPhase::Idle {
                break;
            }
        }
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert!((player_translation(&mut app) - target).length() < 1e-4);
    }
}
