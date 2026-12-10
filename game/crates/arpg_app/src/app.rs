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
                    title: "Project ARPG — Phase 3".to_owned(),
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

/// Builds a headless Bevy application running the full Phase 3 gameplay plugins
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

    use arpg_domain::action::ActionPhase;
    use arpg_domain::combat::{EnemyAiState, PLAYER_MAX_HEALTH};
    use arpg_domain::movement::MovementPhase;
    use arpg_domain::navigation::PlanarPoint;
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::plugins::camera::{
        CameraConfig, CameraFollowConfig, CameraTarget, MainCamera, compute_camera_transform,
    };
    use crate::plugins::combat::{
        ActionAnticipationState, AreaBurstCueState, AttackCueState, CombatTargetSelection,
        CombatantDead, CombatantHealth, DeathPresentationState, Enemy, EnemySelectRequest,
        EnemyTelegraphState, EvadeCueState, HitFlashState, TargetableProxy, area_burst_id,
        ashen_mauler_id, ashen_stalker_id, basic_strike_id, evade_id, heavy_strike_id,
    };
    use crate::plugins::enemy::{EnemyCombatConfigComponent, EnemyCombatState, EnemyMovementState};
    use crate::plugins::input::{
        ClickMarker, CursorWorldAim, GroundMoveRequest, GroundSelection, LmbCaptureMode,
        PlayerActionRequest, PointerActionState, PointerRayOutcome, evaluate_pointer_ray,
    };
    use crate::plugins::player::{
        Player, PlayerActionState, PlayerMovementModifiers, PlayerMovementState,
    };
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

    fn player_action_phase(app: &mut App) -> ActionPhase {
        let mut query = app
            .world_mut()
            .query_filtered::<&PlayerActionState, With<Player>>();
        let Ok(action) = query.single(app.world()) else {
            panic!("expected single PlayerActionState");
        };
        action.runtime.phase()
    }

    fn player_health_current(app: &mut App) -> f32 {
        let mut query = app
            .world_mut()
            .query_filtered::<&CombatantHealth, With<Player>>();
        let Ok(hp) = query.single(app.world()) else {
            panic!("expected single Player CombatantHealth");
        };
        hp.health.current()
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

    fn enemy_entities(app: &mut App) -> Vec<Entity> {
        let mut query = app.world_mut().query_filtered::<Entity, With<Enemy>>();
        let mut list: Vec<Entity> = query.iter(app.world()).collect();
        list.sort_by_key(|e| e.to_bits());
        list
    }

    fn enemy_by_archetype(app: &mut App, archetype: &arpg_domain::ids::EnemyArchetypeId) -> Entity {
        let mut query = app
            .world_mut()
            .query_filtered::<(Entity, &EnemyCombatConfigComponent), With<Enemy>>();
        for (entity, cfg) in query.iter(app.world()) {
            if &cfg.config.archetype_id == archetype {
                return entity;
            }
        }
        panic!("expected enemy with archetype {archetype}");
    }

    fn entity_health(app: &App, entity: Entity) -> f32 {
        let Some(health) = app.world().get::<CombatantHealth>(entity) else {
            panic!("expected CombatantHealth on entity {entity:?}");
        };
        health.health.current()
    }

    fn teleport_player(app: &mut App, pos: Vec3) {
        let mut q = app.world_mut().query_filtered::<
            (&mut Transform, &mut GlobalTransform, &mut PlayerMovementState),
            With<Player>,
        >();
        let Ok((mut tf, mut gtf, mut mov)) = q.single_mut(app.world_mut()) else {
            panic!("expected single Player entity");
        };
        tf.translation = pos;
        *gtf = GlobalTransform::from(*tf);
        mov.state.position = PlanarPoint::new(pos.x, pos.z);
        mov.state.stop();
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
        if let Some(mut combat) = app.world_mut().get_mut::<EnemyCombatState>(enemy) {
            combat.runtime.home_position = PlanarPoint::new(pos.x, pos.z);
        }
    }

    #[test]
    fn headless_app_transitions_from_boot_to_in_world() {
        let mut app = build_headless_app();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Boot
        );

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

    #[test]
    fn two_distinct_enemy_variants_spawn_at_walkable_positions() {
        let mut app = setup_in_world_gameplay_app();
        let enemies = enemy_entities(&mut app);
        assert_eq!(enemies.len(), 2);
        assert_ne!(enemies[0], enemies[1]);

        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        assert_ne!(stalker, mauler);
        assert_eq!(entity_health(&app, stalker), 50.0);
        assert_eq!(entity_health(&app, mauler), 75.0);

        for enemy in [stalker, mauler] {
            let Some(tf) = app.world().get::<Transform>(enemy) else {
                panic!("expected Transform on enemy");
            };
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(PlanarPoint::new(tf.translation.x, tf.translation.z))
            );
            assert!(app.world().get::<TargetableProxy>(enemy).is_some());
            assert!(app.world().get::<EnemyTelegraphState>(enemy).is_some());
        }
    }

    #[test]
    fn enemy_click_selects_without_moving_or_auto_attacking_and_ground_click_clears_target() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());

        // Move mauler far north so it does not interfere; place stalker inside melee distance of player spawn.
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -25.0));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.0));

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

        let enemy_ray = Ray3d::new(Vec3::new(0.0, 12.0, 5.0), Dir3::NEG_Y);
        let mut pointer = PointerActionState::default();
        let press_outcome = evaluate_pointer_ray(
            enemy_ray,
            false,
            &mut pointer,
            &ground_gtf,
            candidates.clone(),
        );
        assert_eq!(press_outcome, PointerRayOutcome::SelectedEnemy(stalker));
        assert_eq!(pointer.mode, LmbCaptureMode::EnemyClick);

        // Holding after enemy click must NOT emit movement.
        let held_after_enemy =
            evaluate_pointer_ray(enemy_ray, true, &mut pointer, &ground_gtf, candidates);
        assert_eq!(held_after_enemy, PointerRayOutcome::Ignored);

        // Select enemy via LMB and advance 45 frames: NO movement and NO automatic player attack!
        let spawn_pos = player_translation(&mut app);
        app.world_mut()
            .write_message(EnemySelectRequest { enemy: stalker });
        for _ in 0..45 {
            app.update();
        }
        assert_eq!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy,
            Some(stalker)
        );
        assert_eq!(player_translation(&mut app), spawn_pos);
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);
        assert_eq!(entity_health(&app, stalker), 50.0);

        // Clicking open ground clears target selection and initiates click-to-move.
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(0.0, 0.0, 7.5),
            is_held: false,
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
    fn explicit_basic_strike_hits_directional_sector_misses_behind_and_does_not_auto_repeat() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());

        // Stalker is in front (+Z at 5.1m from 3.5m = 1.6m), Mauler is directly behind (2.2m = 1.3m behind).
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.1));
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, 2.2));

        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 6.5)),
        });

        // Early windup frame: no hit yet (0.16s windup).
        app.update();
        assert_eq!(player_action_phase(&mut app), ActionPhase::Windup);
        assert_eq!(entity_health(&app, stalker), 50.0);
        assert_eq!(entity_health(&app, mauler), 75.0);

        // Advance past windup -> active -> recovery -> idle (40 frames = 0.67s).
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);
        // Exactly ONE directional strike hit Stalker (12 damage); Mauler behind took zero!
        assert_eq!(entity_health(&app, stalker), 38.0);
        assert_eq!(entity_health(&app, mauler), 75.0);

        // Advance another 40 frames with zero input: must NOT auto-repeat!
        for _ in 0..40 {
            app.update();
        }
        assert_eq!(entity_health(&app, stalker), 38.0);
    }

    #[test]
    fn heavy_strike_resists_ground_move_cancels_on_evade_and_uses_independent_cooldown() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -25.0));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.8));

        // 1. Trigger Heavy Strike aimed +Z.
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 8.0)),
        });
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(player_action_phase(&mut app), ActionPhase::Windup);

        // GroundMoveRequest during Heavy Strike windup must be ignored.
        let windup_pos = player_translation(&mut app);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(-5.0, 0.0, 3.5),
            is_held: false,
        });
        for _ in 0..4 {
            app.update();
        }
        assert_eq!(player_action_phase(&mut app), ActionPhase::Windup);
        assert_eq!(player_translation(&mut app), windup_pos);

        // 2. Evade cancels Heavy Strike mid-windup without consuming Heavy Strike cooldown!
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(10.0, 3.5)),
        });
        for _ in 0..30 {
            app.update();
        }
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);
        assert_eq!(entity_health(&app, stalker), 50.0);
        assert!(player_translation(&mut app).x > 3.8);

        {
            let mut q = app
                .world_mut()
                .query_filtered::<&PlayerActionState, With<Player>>();
            let Ok(act) = q.single(app.world()) else {
                panic!("expected PlayerActionState");
            };
            assert!(act.runtime.is_off_cooldown(&heavy_strike_id()));
            assert!(!act.runtime.is_off_cooldown(&evade_id()));
        }

        // 3. Re-position player and execute full Heavy Strike (28 damage, 1.40s cooldown).
        teleport_player(&mut app, Vec3::new(0.0, 0.0, 3.5));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.8));
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 8.0)),
        });
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(entity_health(&app, stalker), 22.0);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);

        // Heavy Strike is on cooldown, while Basic Strike remains immediately usable!
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 8.0)),
        });
        app.update();
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);

        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 8.0)),
        });
        app.update();
        assert_eq!(player_action_phase(&mut app), ActionPhase::Windup);
    }

    #[test]
    fn area_burst_hits_multiple_enemies_at_ground_target_without_selection() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());

        // Position both enemies inside a 2.2m radius around (4.5, 4.0) while neither is selected.
        teleport_enemy(&mut app, stalker, Vec3::new(3.8, 0.0, 4.2));
        teleport_enemy(&mut app, mauler, Vec3::new(5.4, 0.0, 3.8));
        assert!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy
                .is_none()
        );

        app.world_mut().write_message(PlayerActionRequest {
            skill_id: area_burst_id(),
            cursor_world_aim: Some(PlanarPoint::new(4.5, 4.0)),
        });

        let mut burst_visual_seen = false;
        for _ in 0..50 {
            app.update();
            let burst_cue = app.world().resource::<AreaBurstCueState>();
            if burst_cue.active {
                burst_visual_seen = true;
                assert!((burst_cue.radius - 2.2).abs() < 1e-4);
                assert!((burst_cue.center.x - 4.5).abs() < 1e-4);
            }
        }
        assert!(burst_visual_seen);
        assert_eq!(entity_health(&app, stalker), 28.0);
        assert_eq!(entity_health(&app, mauler), 53.0);
    }

    #[test]
    fn evade_via_keyboard_traverses_clear_space_and_stops_before_blocked_plinth() {
        let mut app = setup_in_world_gameplay_app();
        // Keep enemies away so combat doesn't interrupt test positioning.
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, stalker, Vec3::new(-25.0, 0.0, -25.0));
        teleport_enemy(&mut app, mauler, Vec3::new(25.0, 0.0, -25.0));

        // 1. Trigger Evade via Space key + CursorWorldAim straight north toward the central plinth at (0, 0).
        app.world_mut().resource_mut::<CursorWorldAim>().world_position =
            Some(Vec3::new(0.0, 0.0, -5.0));
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::Space);

        for _ in 0..35 {
            app.update();
            let pos = player_translation(&mut app);
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(PlanarPoint::new(pos.x, pos.z)),
                "evade must never enter blocked cells"
            );
            assert!(
                pos.z > 1.75,
                "evade must stop before central plinth instead of teleporting across it (z={:.2})",
                pos.z
            );
        }
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);

        // 2. Wait out Evade cooldown (1.10s = ~70 frames) then Evade east in open ground.
        for _ in 0..75 {
            app.update();
        }
        let open_start = Vec3::new(0.0, 0.0, 4.0);
        teleport_player(&mut app, open_start);
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(10.0, 4.0)),
        });
        for _ in 0..35 {
            app.update();
        }
        let open_end = player_translation(&mut app);
        assert!(
            (open_end.x - 4.2).abs() < 0.05,
            "open evade should traverse ~4.2m, arrived at x={:.3}",
            open_end.x
        );
    }

    #[test]
    fn basic_strike_recovery_allows_move_cancel_and_scales_with_action_speed() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.0));

        {
            let mut mods_q = app
                .world_mut()
                .query_filtered::<&mut PlayerMovementModifiers, With<Player>>();
            let Ok(mut mods) = mods_q.single_mut(app.world_mut()) else {
                panic!("expected PlayerMovementModifiers");
            };
            mods.modifiers.action_speed_multiplier = 2.0;
        }

        // Start Basic Strike (0.16s windup -> ~0.08s = 5 frames at 2.0x speed).
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 6.0)),
        });
        for _ in 0..6 {
            app.update();
        }
        assert_eq!(entity_health(&app, stalker), 38.0);

        // Advance until entering Recovery, then cancel immediately with GroundMoveRequest.
        for _ in 0..10 {
            app.update();
            if player_action_phase(&mut app) == ActionPhase::Recovery {
                break;
            }
        }
        assert_eq!(player_action_phase(&mut app), ActionPhase::Recovery);

        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(-4.0, 0.0, 3.5),
            is_held: false,
        });
        app.update();
        assert_eq!(player_phase(&mut app), MovementPhase::Moving);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);
    }

    #[test]
    fn enemy_telegraph_does_not_home_so_evading_out_avoids_damage_while_staying_inside_hits() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -25.0));
        // Place Stalker straight south at (0, 0, 5.0) within 1.75m trigger_range of player at (0, 0, 3.5).
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.0));

        // Frame 1: Stalker enters Telegraphing and exposes EnemyTelegraphState.
        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(stalker).copied(),
            Some(EnemyAiState::Telegraphing)
        );
        let Some(tele_start) = app.world().get::<EnemyTelegraphState>(stalker).copied() else {
            panic!("expected EnemyTelegraphState");
        };
        assert!(tele_start.active);

        // Evade perpendicular (+X, 4.2m) to step cleanly out of the committed MeleeSector!
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(10.0, 3.5)),
        });
        for _ in 0..45 {
            app.update();
        }
        assert_eq!(player_health_current(&mut app), PLAYER_MAX_HEALTH);

        // Case B: Trigger Evade mid-Mauler telegraph while still physically inside Mauler's
        // committed MeleeCapsule at strike time (verifying grants_invulnerability == false).
        teleport_enemy(&mut app, stalker, Vec3::new(-25.0, 0.0, -25.0));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, 3.5));
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, 5.2));
        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(mauler).copied(),
            Some(EnemyAiState::Telegraphing)
        );

        // Advance 45 frames (~0.75s of Mauler's 0.85s telegraph), then Evade straight +Z into Mauler
        // so the player is actively mid-Evade inside the MeleeCapsule when the strike resolves.
        for _ in 0..45 {
            app.update();
        }
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 5.2)),
        });
        for _ in 0..25 {
            app.update();
        }
        assert_eq!(player_health_current(&mut app), PLAYER_MAX_HEALTH - 14.0);
    }

    #[test]
    fn enemy_leash_returns_home_and_enemy_death_cleans_up_selection_and_entity() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -25.0));

        // Put Stalker home at (0, 0, -5) and player at (0, 0, -10) to start Chasing, then move player past leash.
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, -5.0));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -10.0));
        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(stalker).copied(),
            Some(EnemyAiState::Chasing)
        );

        // Move player well beyond 18m leash_radius -> Stalker transitions to Returning -> Idle.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -28.0));
        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(stalker).copied(),
            Some(EnemyAiState::Returning)
        );
        for _ in 0..180 {
            app.update();
            if app.world().get::<EnemyAiState>(stalker).copied() == Some(EnemyAiState::Idle) {
                break;
            }
        }
        assert_eq!(
            app.world().get::<EnemyAiState>(stalker).copied(),
            Some(EnemyAiState::Idle)
        );

        // Select and defeat Stalker using Heavy Strike (28) + two Basic Strikes (12 + 12 = 52 >= 50).
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.5));
        app.world_mut()
            .write_message(EnemySelectRequest { enemy: stalker });
        app.update();

        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -5.0)),
        });
        for _ in 0..60 {
            app.update();
        }
        assert_eq!(entity_health(&app, stalker), 22.0);
        let Some(flash) = app.world().get::<HitFlashState>(stalker) else {
            panic!("expected HitFlashState");
        };
        assert!(!flash.active, "hit flash should have expired after 0.12s");

        for _ in 0..2 {
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: basic_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -5.0)),
            });
            for _ in 0..35 {
                app.update();
            }
        }

        assert_eq!(entity_health(&app, stalker), 0.0);
        assert!(app.world().get::<CombatantDead>(stalker).is_some());
        assert!(app.world().get::<TargetableProxy>(stalker).is_none());
        assert_eq!(
            app.world().get::<EnemyAiState>(stalker).copied(),
            Some(EnemyAiState::Dead)
        );
        assert!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy
                .is_none()
        );
        let Some(death_state) = app.world().get::<DeathPresentationState>(stalker) else {
            panic!("expected DeathPresentationState");
        };
        assert!(death_state.active);

        // Advance past 0.60s death presentation (~45 frames) and verify entity despawn.
        for _ in 0..45 {
            app.update();
        }
        assert!(app.world().get_entity(stalker).is_err());
    }

    #[test]
    fn player_death_stops_combat_and_blocks_subsequent_move_or_skill_requests() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -25.0));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, 5.0));

        {
            let mut p_q = app
                .world_mut()
                .query_filtered::<&mut CombatantHealth, With<Player>>();
            let Ok(mut p_hp) = p_q.single_mut(app.world_mut()) else {
                panic!("expected Player CombatantHealth");
            };
            p_hp.health.apply_damage(94.0);
            assert_eq!(p_hp.health.current(), 6.0);
        }

        // Stalker telegraphs and deals 8.0 damage -> player dies.
        for _ in 0..60 {
            app.update();
            if player_health_current(&mut app) <= 0.0 {
                break;
            }
        }
        assert_eq!(player_health_current(&mut app), 0.0);

        let dead_pos = player_translation(&mut app);
        app.world_mut().write_message(GroundMoveRequest {
            world_position: Vec3::new(0.0, 0.0, 12.0),
            is_held: false,
        });
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(10.0, 3.5)),
        });
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(player_translation(&mut app), dead_pos);
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);
        let stalker_state = app.world().get::<EnemyAiState>(stalker).copied();
        assert!(matches!(
            stalker_state,
            Some(EnemyAiState::Idle | EnemyAiState::Returning)
        ));
    }

    #[test]
    fn evade_and_windup_anticipation_visual_feedback_activate_and_expire() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, stalker, Vec3::new(-25.0, 0.0, -25.0));
        teleport_enemy(&mut app, mauler, Vec3::new(25.0, 0.0, -25.0));

        // 1. Trigger Basic Strike and confirm non-heavy anticipation activates then clears.
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 6.0)),
        });
        app.update();
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&ActionAnticipationState, With<Player>>();
            let Ok(anticipation) = q.single(app.world()) else {
                panic!("expected ActionAnticipationState on Player");
            };
            assert!(anticipation.active);
            assert!(!anticipation.is_heavy);
        }
        for _ in 0..40 {
            app.update();
        }
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&ActionAnticipationState, With<Player>>();
            let Ok(anticipation) = q.single(app.world()) else {
                panic!("expected ActionAnticipationState on Player");
            };
            assert!(!anticipation.active);
        }

        // 2. Trigger Heavy Strike and confirm heavy anticipation flag, then cancel with Evade.
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, 6.0)),
        });
        app.update();
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&ActionAnticipationState, With<Player>>();
            let Ok(anticipation) = q.single(app.world()) else {
                panic!("expected ActionAnticipationState on Player");
            };
            assert!(anticipation.active);
            assert!(anticipation.is_heavy);
        }

        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(10.0, 3.5)),
        });
        app.update();
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&ActionAnticipationState, With<Player>>();
            let Ok(anticipation) = q.single(app.world()) else {
                panic!("expected ActionAnticipationState on Player");
            };
            assert!(!anticipation.active);
            assert!(!anticipation.is_heavy);
        }
        // Evade has a 0.02s windup before entering Active on frame 2 at 60 Hz.
        app.update();
        let evade_cue = *app.world().resource::<EvadeCueState>();
        assert!(evade_cue.active);
        assert!(evade_cue.end.x > evade_cue.origin.x + 3.0);

        for _ in 0..25 {
            app.update();
        }
        assert!(!app.world().resource::<EvadeCueState>().active);
    }

    #[test]
    fn simultaneous_stalker_and_mauler_engage_and_area_burst_hits_both() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());

        // Position both variants within immediate melee trigger distance of player spawn (0, 3.5).
        teleport_enemy(&mut app, stalker, Vec3::new(-0.9, 0.0, 4.9));
        teleport_enemy(&mut app, mauler, Vec3::new(0.9, 0.0, 4.9));

        app.update();
        assert_eq!(
            app.world().get::<EnemyAiState>(stalker).copied(),
            Some(EnemyAiState::Telegraphing)
        );
        assert_eq!(
            app.world().get::<EnemyAiState>(mauler).copied(),
            Some(EnemyAiState::Telegraphing)
        );

        // Evade cleanly out (+X, 4.2m) of both non-homing telegraphs simultaneously.
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(10.0, 3.5)),
        });
        for _ in 0..55 {
            app.update();
        }
        assert_eq!(player_health_current(&mut app), PLAYER_MAX_HEALTH);

        // Cast Area Burst onto both enemies simultaneously without selecting either.
        teleport_enemy(&mut app, stalker, Vec3::new(4.0, 0.0, 4.5));
        teleport_enemy(&mut app, mauler, Vec3::new(5.1, 0.0, 4.4));
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: area_burst_id(),
            cursor_world_aim: Some(PlanarPoint::new(4.5, 4.5)),
        });
        for _ in 0..45 {
            app.update();
        }
        assert_eq!(entity_health(&app, stalker), 28.0);
        assert_eq!(entity_health(&app, mauler), 53.0);
    }
}
