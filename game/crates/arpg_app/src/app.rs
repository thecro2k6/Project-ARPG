//! Central Bevy application builder.

use bevy::app::AppExit;
use bevy::input::InputPlugin as BevyInputPlugin;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::transform::TransformPlugin;
use bevy::window::WindowResolution;

use crate::plugins::{
    CameraPlugin, CombatPlugin, CorePlugin, EnemyPlugin, InputPlugin, PlayerPlugin, WorldPlugin,
};

/// Builds the full graphical Bevy application for Project ARPG.
#[must_use]
pub fn build_app() -> App {
    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Project ARPG — Phase 2".to_owned(),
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
        CombatPlugin,
        WorldPlugin::default(),
        InputPlugin::default(),
        PlayerPlugin,
        EnemyPlugin,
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

/// Builds a headless Bevy application running the full Phase 2 gameplay plugins
/// (`Input -> Navigation -> Movement -> Combat -> CameraFollow -> VisualSync`) without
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
        CombatPlugin,
        WorldPlugin::headless(),
        InputPlugin::headless(),
        PlayerPlugin,
        EnemyPlugin,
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

    use arpg_domain::combat::{ENEMY_MAX_HEALTH, EnemyAiState, PLAYER_MAX_HEALTH};
    use arpg_domain::movement::MovementPhase;
    use arpg_domain::navigation::PlanarPoint;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::plugins::camera::{
        CameraConfig, CameraFollowConfig, CameraTarget, MainCamera, compute_camera_transform,
    };
    use crate::plugins::combat::{
        AttackCueState, CombatAttack, CombatTargetSelection, CombatantDead, CombatantHealth,
        DeathPresentationState, Enemy, EnemySelectRequest, HitFlashState, TargetableProxy,
    };
    use crate::plugins::enemy::EnemyMovementState;
    use crate::plugins::input::{
        ClickMarker, GroundMoveRequest, GroundSelection, LmbCaptureMode, PointerActionState,
        PointerRayOutcome, evaluate_pointer_ray,
    };
    use crate::plugins::player::{Player, PlayerMovementModifiers, PlayerMovementState};
    use crate::plugins::world::{GroundPlane, NavWorld};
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

    fn enemy_entities(app: &mut App) -> Vec<Entity> {
        let mut query = app.world_mut().query_filtered::<Entity, With<Enemy>>();
        let mut list: Vec<Entity> = query.iter(app.world()).collect();
        list.sort_by_key(|e| e.to_bits());
        list
    }

    fn entity_health(app: &App, entity: Entity) -> f32 {
        let Some(health) = app.world().get::<CombatantHealth>(entity) else {
            panic!("expected CombatantHealth on entity {entity:?}");
        };
        health.health.current()
    }

    fn teleport_enemy(app: &mut App, enemy: Entity, pos: Vec3) {
        if let Some(mut tf) = app.world_mut().get_mut::<Transform>(enemy) {
            tf.translation = pos;
        }
        if let Some(mut gtf) = app.world_mut().get_mut::<GlobalTransform>(enemy) {
            *gtf = GlobalTransform::from(Transform::from_translation(pos));
        }
        if let Some(mut mov) = app.world_mut().get_mut::<EnemyMovementState>(enemy) {
            mov.state.position = PlanarPoint::new(pos.x, pos.z);
            mov.state.stop();
        }
    }

    #[test]
    fn two_enemies_spawn_at_valid_walkable_positions_with_unique_entities() {
        let mut app = setup_in_world_gameplay_app();
        let enemies = enemy_entities(&mut app);
        assert_eq!(enemies.len(), 2);
        assert_ne!(enemies[0], enemies[1]);

        for enemy in enemies {
            let Some(tf) = app.world().get::<Transform>(enemy) else {
                panic!("expected Transform on enemy");
            };
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(PlanarPoint::new(tf.translation.x, tf.translation.z))
            );
            assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH);
            assert!(app.world().get::<TargetableProxy>(enemy).is_some());
        }
    }

    #[test]
    fn enemy_click_selects_nearest_without_ground_move_and_ground_click_clears_target() {
        let mut app = setup_in_world_gameplay_app();
        let enemies = enemy_entities(&mut app);
        let far_enemy = enemies[0];
        let near_enemy = enemies[1];

        // Stack both enemies along the same vertical ray to verify nearest proxy wins.
        teleport_enemy(&mut app, far_enemy, Vec3::new(-4.0, 0.0, -5.5));
        teleport_enemy(&mut app, near_enemy, Vec3::new(-4.0, 2.0, -5.5));

        let mut ground_query = app
            .world_mut()
            .query_filtered::<&GlobalTransform, With<GroundPlane>>();
        let Ok(&ground_gtf) = ground_query.single(app.world()) else {
            panic!("expected single GroundPlane");
        };

        let mut enemy_query = app
            .world_mut()
            .query_filtered::<(Entity, &GlobalTransform, &TargetableProxy), With<Enemy>>();
        let candidates: Vec<(Entity, Vec3, f32)> = enemy_query
            .iter(app.world())
            .map(|(e, gtf, proxy)| (e, gtf.translation() + proxy.local_offset, proxy.radius))
            .collect();

        let enemy_ray = Ray3d::new(Vec3::new(-4.0, 12.0, -5.5), Dir3::NEG_Y);
        let mut pointer = PointerActionState::default();
        let press_outcome = evaluate_pointer_ray(
            enemy_ray,
            false,
            &mut pointer,
            &ground_gtf,
            candidates.clone(),
        );
        assert_eq!(press_outcome, PointerRayOutcome::SelectedEnemy(near_enemy));
        assert_eq!(pointer.mode, LmbCaptureMode::EnemyClick);

        // Holding mouse button after an enemy click must NOT emit a GroundMoveRequest.
        let held_after_enemy =
            evaluate_pointer_ray(enemy_ray, true, &mut pointer, &ground_gtf, candidates.clone());
        assert_eq!(held_after_enemy, PointerRayOutcome::Ignored);

        // Dispatch enemy select into ECS world and confirm ground selection stays empty.
        app.world_mut()
            .write_message(EnemySelectRequest { enemy: near_enemy });
        app.update();
        assert_eq!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy,
            Some(near_enemy)
        );
        assert!(
            app.world()
                .resource::<GroundSelection>()
                .last_world_position
                .is_none()
        );

        // Clicking open ground cancels the combat target and initiates ground movement.
        pointer.mode = LmbCaptureMode::Idle;
        let ground_ray = Ray3d::new(Vec3::new(0.0, 12.0, 7.5), Dir3::NEG_Y);
        let ground_outcome =
            evaluate_pointer_ray(ground_ray, false, &mut pointer, &ground_gtf, candidates);
        let PointerRayOutcome::MoveGround {
            world_position,
            is_held,
        } = ground_outcome
        else {
            panic!("expected ground move outcome");
        };
        assert!(!is_held);
        assert!((world_position - Vec3::new(0.0, 0.0, 7.5)).length() < 1e-4);

        app.world_mut().write_message(GroundMoveRequest {
            world_position,
            is_held,
        });
        app.update();
        assert!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy
                .is_none()
        );
        assert_eq!(player_phase(&mut app), MovementPhase::Moving);
    }

    #[test]
    fn selecting_second_enemy_replaces_first_target_and_cancels_pending_wind_up() {
        let mut app = setup_in_world_gameplay_app();
        let enemies = enemy_entities(&mut app);
        let enemy_a = enemies[0];
        let enemy_b = enemies[1];

        // Put both enemies in melee range of player spawn (0.0, 0.0, 3.5).
        teleport_enemy(&mut app, enemy_a, Vec3::new(-1.2, 0.0, 3.5));
        teleport_enemy(&mut app, enemy_b, Vec3::new(1.2, 0.0, 3.5));

        app.world_mut()
            .write_message(EnemySelectRequest { enemy: enemy_a });
        // Run a few frames into enemy_a wind-up (0.20s wind-up => 5 frames is ~0.083s).
        for _ in 0..5 {
            app.update();
        }

        let mut atk_q = app
            .world_mut()
            .query_filtered::<&CombatAttack, With<Player>>();
        let Ok(atk) = atk_q.single(app.world()) else {
            panic!("expected Player CombatAttack");
        };
        assert!(atk.state.is_winding_up());
        assert_eq!(atk.pending_target, Some(enemy_a));
        assert_eq!(entity_health(&app, enemy_a), ENEMY_MAX_HEALTH);

        // Immediately select enemy_b; enemy_a receives no partial hit and wind-up restarts on enemy_b.
        app.world_mut()
            .write_message(EnemySelectRequest { enemy: enemy_b });
        app.update();

        assert_eq!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy,
            Some(enemy_b)
        );
        assert_eq!(entity_health(&app, enemy_a), ENEMY_MAX_HEALTH);
    }

    #[test]
    fn player_approaches_out_of_range_target_around_obstacle_without_crossing_blocked_cells() {
        let mut app = setup_in_world_gameplay_app();
        let enemy = enemy_entities(&mut app)[0];
        // Place enemy directly north of the central plinth (0, 0, -3.5) from player at (0, 0, 3.5).
        teleport_enemy(&mut app, enemy, Vec3::new(0.0, 0.0, -3.5));

        app.world_mut()
            .write_message(EnemySelectRequest { enemy });

        let mut entered_range = false;
        for _ in 0..240 {
            app.update();
            let pos = player_translation(&mut app);
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(PlanarPoint::new(pos.x, pos.z)),
                "player crossed blocked cell during combat approach at ({:.2}, {:.2})",
                pos.x,
                pos.z
            );
            if entity_health(&app, enemy) < ENEMY_MAX_HEALTH {
                entered_range = true;
                break;
            }
        }
        assert!(entered_range, "player should route around plinth and strike enemy");
    }

    #[test]
    fn player_attack_cadence_respects_action_speed_and_clears_dead_enemy_lifecycle() {
        let mut app = setup_in_world_gameplay_app();
        let enemy = enemy_entities(&mut app)[0];
        teleport_enemy(&mut app, enemy, Vec3::new(0.0, 0.0, 5.0));

        app.world_mut()
            .write_message(EnemySelectRequest { enemy });

        // With 2.0x action speed, 0.20s wind-up completes in ~0.10s (6-7 frames at 60Hz).
        {
            let mut mods_q = app
                .world_mut()
                .query_filtered::<&mut PlayerMovementModifiers, With<Player>>();
            let Ok(mut mods) = mods_q.single_mut(app.world()) else {
                panic!("expected PlayerMovementModifiers");
            };
            mods.modifiers.action_speed_multiplier = 2.0;
        }

        // Frame 1 begins wind-up; frames 2..7 advance 6 * 1/60 = 0.10s -> 2.0x effective = 0.20s!
        for _ in 0..8 {
            app.update();
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH - 12.0);
        // Cooldown (0.75s at 2.0x => 0.375s = ~23 frames) blocks premature second hit.
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH - 12.0);

        // Hit flash & attack cue activate cleanly on strike.
        for _ in 0..25 {
            app.update();
            if entity_health(&app, enemy) <= ENEMY_MAX_HEALTH - 24.0 {
                break;
            }
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH - 24.0);
        let Some(flash) = app.world().get::<HitFlashState>(enemy) else {
            panic!("expected HitFlashState on enemy");
        };
        assert!(flash.active);

        let mut player_q = app
            .world_mut()
            .query_filtered::<(Entity, &AttackCueState), With<Player>>();
        let Ok((_, player_cue)) = player_q.single(app.world()) else {
            panic!("expected AttackCueState on Player");
        };
        assert!(player_cue.active);

        // Advance until enemy health hits zero (50 / 12 = 5 hits).
        for _ in 0..300 {
            app.update();
            if app.world().get::<CombatantDead>(enemy).is_some() {
                break;
            }
        }

        assert_eq!(entity_health(&app, enemy), 0.0);
        assert!(app.world().get::<CombatantDead>(enemy).is_some());
        assert!(app.world().get::<TargetableProxy>(enemy).is_none());
        assert_eq!(
            app.world().get::<EnemyAiState>(enemy).copied(),
            Some(EnemyAiState::Dead)
        );
        assert!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy
                .is_none()
        );

        let Some(death_state) = app.world().get::<DeathPresentationState>(enemy) else {
            panic!("expected DeathPresentationState on enemy");
        };
        assert!(death_state.active);

        // Complete 0.60s death presentation (~37 frames at 60Hz) and verify entity despawn.
        for _ in 0..45 {
            app.update();
        }
        assert!(app.world().get_entity(enemy).is_err());
    }

    #[test]
    fn moving_out_of_range_during_wind_up_cancels_hit() {
        let mut app = setup_in_world_gameplay_app();
        let enemy = enemy_entities(&mut app)[0];
        teleport_enemy(&mut app, enemy, Vec3::new(0.0, 0.0, 5.1));

        app.world_mut()
            .write_message(EnemySelectRequest { enemy });
        for _ in 0..5 {
            app.update();
        }

        // Move enemy outside 2.0m player range before wind-up finishes; hit cancels.
        teleport_enemy(&mut app, enemy, Vec3::new(0.0, 0.0, 12.5));
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH);

        // Ground movement click mid wind-up also cancels the swing and clears target.
        teleport_enemy(&mut app, enemy, Vec3::new(0.0, 0.0, 5.1));
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(0.0, 0.0, 3.5),
            is_held: false,
        });
        for _ in 0..90 {
            app.update();
        }
        app.world_mut()
            .write_message(EnemySelectRequest { enemy });
        for _ in 0..5 {
            app.update();
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(0.0, 0.0, -2.5),
            is_held: false,
        });
        for _ in 0..20 {
            app.update();
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH);
    }

    #[test]
    fn enemy_aggro_chase_attack_damages_player_and_player_death_stops_combat() {
        let mut app = setup_in_world_gameplay_app();
        let enemies = enemy_entities(&mut app);
        let chaser = enemies[0];
        // Place chaser within 9.0m aggro radius but outside 1.7m melee range (at z = -1.5, dist = 5.0m).
        // Move second enemy far north so only chaser engages cleanly.
        teleport_enemy(&mut app, chaser, Vec3::new(2.5, 0.0, 3.5));
        teleport_enemy(&mut app, enemies[1], Vec3::new(0.0, 0.0, -25.0));

        // Enemy should immediately acquire aggro and transition to Chasing.
        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(chaser).copied(),
            Some(EnemyAiState::Chasing)
        );

        // Step until enemy closes gap, enters Attacking, and deals one 5.0 damage strike.
        for _ in 0..180 {
            app.update();
            let mut p_q = app
                .world_mut()
                .query_filtered::<&CombatantHealth, With<Player>>();
            let Ok(p_hp) = p_q.single(app.world()) else {
                panic!("expected Player health");
            };
            if p_hp.health.current() < PLAYER_MAX_HEALTH {
                break;
            }
        }

        assert_eq!(
            app.world().get::<EnemyAiState>(chaser).copied(),
            Some(EnemyAiState::Attacking)
        );
        {
            let mut p_q = app
                .world_mut()
                .query_filtered::<&CombatantHealth, With<Player>>();
            let Ok(p_hp) = p_q.single(app.world()) else {
                panic!("expected Player health");
            };
            assert_eq!(p_hp.health.current(), PLAYER_MAX_HEALTH - 5.0);
        }

        // Bring player health low so the next enemy strike defeats the player.
        {
            let mut p_q = app
                .world_mut()
                .query_filtered::<&mut CombatantHealth, With<Player>>();
            let Ok(mut p_hp) = p_q.single_mut(app.world()) else {
                panic!("expected Player health");
            };
            p_hp.health.apply_damage(91.0);
            assert_eq!(p_hp.health.current(), 4.0);
        }

        // Issue a ground move & target request while alive; then let enemy finish cooldown + wind-up (4s).
        for _ in 0..240 {
            app.update();
            let mut p_q = app
                .world_mut()
                .query_filtered::<&CombatantHealth, With<Player>>();
            let Ok(p_hp) = p_q.single(app.world()) else {
                panic!("expected Player health");
            };
            if p_hp.health.is_dead() {
                break;
            }
        }

        // Verify player died, enemies returned to Idle (stopped attacking), and player input no longer moves.
        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(chaser).copied(),
            Some(EnemyAiState::Idle)
        );
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(0.0, 0.0, 12.0),
            is_held: false,
        });
        let dead_pos = player_translation(&mut app);
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(player_translation(&mut app), dead_pos);
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
    }

    #[test]
    fn stale_despawned_target_is_cleared_safely_and_feedback_timers_expire() {
        let mut app = setup_in_world_gameplay_app();
        let enemy = enemy_entities(&mut app)[0];
        teleport_enemy(&mut app, enemy, Vec3::new(0.0, 0.0, 5.0));

        app.world_mut()
            .write_message(EnemySelectRequest { enemy });
        for _ in 0..15 {
            app.update();
        }
        assert_eq!(entity_health(&app, enemy), ENEMY_MAX_HEALTH - 12.0);
        let Some(flash_during) = app.world().get::<HitFlashState>(enemy) else {
            panic!("expected HitFlashState");
        };
        assert!(flash_during.active);

        // Advance past 0.12s flash + 0.14s cue duration (~12 frames at 60Hz) and verify both expire.
        for _ in 0..15 {
            app.update();
        }
        let Some(flash_after) = app.world().get::<HitFlashState>(enemy) else {
            panic!("expected HitFlashState");
        };
        assert!(!flash_after.active);

        // Despawn the selected enemy unexpectedly and ensure target clears safely without panic.
        app.world_mut().despawn(enemy);
        app.update();
        assert!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy
                .is_none()
        );
    }
}
