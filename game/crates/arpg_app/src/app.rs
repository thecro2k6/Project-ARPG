//! Central Bevy application builder.

use bevy::app::AppExit;
use bevy::input::InputPlugin as BevyInputPlugin;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::transform::TransformPlugin;
use bevy::window::WindowResolution;

use crate::plugins::{
    CameraPlugin, CampaignPlugin, CombatPlugin, CorePlugin, EnemyPlugin, InputPlugin,
    InventoryUiPlugin, ItemsPlugin, PlayerPlugin, ProgressionPlugin, WorldPlugin,
};

/// Builds the full graphical Bevy application for Project ARPG.
#[must_use]
pub fn build_app() -> App {
    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Project ARPG — Phase 6".to_owned(),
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
        ItemsPlugin,
        InventoryUiPlugin::default(),
        ProgressionPlugin::default(),
        CampaignPlugin::default(),
    ));

    #[cfg(feature = "dev-brp")]
    app.add_plugins(bevy_brp_extras::BrpExtrasPlugin);

    app
}

/// Builds a headless Bevy application for state and lifecycle tests.
#[must_use]
pub fn build_headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, CorePlugin));
    app
}

/// Builds a headless Bevy application running the full Phase 6 gameplay plugins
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
        ItemsPlugin,
        InventoryUiPlugin::headless(),
        ProgressionPlugin::headless(),
        CampaignPlugin::headless(),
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

    use crate::plugins::enemy::EnemyAiState;
    use arpg_domain::action::ActionPhase;
    use arpg_domain::attributes::AttributeId;
    use arpg_domain::campaign::ObjectiveStatus;
    use arpg_domain::combat::PLAYER_MAX_HEALTH;
    use arpg_domain::ids::{
        CheckpointId, EncounterId, EnemySpawnId, ItemDefinitionId, ObjectiveId, PassiveNodeId,
        ZoneId,
    };
    use arpg_domain::inventory::INVENTORY_CAPACITY;
    use arpg_domain::item::{EquipmentSlot, ItemInstance, ItemRarity};
    use arpg_domain::movement::MovementPhase;
    use arpg_domain::navigation::PlanarPoint;
    use arpg_domain::save::{
        SAVE_SCHEMA_VERSION, to_save_file_v1, to_save_file_v2, to_save_file_v3,
    };
    use bevy::time::TimeUpdateStrategy;

    use super::*;
    use crate::plugins::camera::{
        CameraConfig, CameraFollowConfig, CameraTarget, MainCamera, compute_camera_transform,
    };
    use crate::plugins::campaign::{
        CampaignRuntime, GameCampaignCatalog, RespawnAtCheckpointRequest, ZoneInteractRequest,
    };
    use crate::plugins::combat::{
        ActionAnticipationState, AreaBurstCueState, AttackCueState, CombatTargetSelection,
        CombatantDead, CombatantHealth, DeathPresentationState, Enemy, EnemySelectRequest,
        EnemyTelegraphState, EvadeCueState, HitFlashState, TargetableProxy, area_burst_id,
        ashen_mauler_id, ashen_stalker_id, basic_strike_id, evade_id, heavy_strike_id,
    };
    use crate::plugins::enemy::{
        EnemyCombatConfigComponent, EnemyCombatState, EnemyDropMeta, EnemyMovementState,
    };
    use crate::plugins::input::{
        ClickMarker, CursorWorldAim, GroundMoveRequest, GroundSelection, LmbCaptureMode,
        PlayerActionRequest, PointerActionState, PointerRayOutcome, evaluate_pointer_ray,
    };
    use crate::plugins::items::{
        EncounterLootSeed, EnemyLootDropped, EquipmentCommandRequest, GameItemCatalog,
        InventoryPanelState, ItemIdCounter, PickupInteractRequest, PlayerEffectiveStats,
        PlayerEquipment, PlayerInventory, SaveFileConfig, SaveLoadRequest, UiInputCapture,
        WorldPickup, spawn_world_pickup,
    };
    use crate::plugins::player::{
        Player, PlayerActionState, PlayerMovementModifiers, PlayerMovementState,
    };
    use crate::plugins::progression::{
        EnemyXpAwarded, PaidEnemyXpLedger, PlayerLevelUpMessage, PlayerProgression,
        ProgressionCommandRequest, ProgressionPanelState,
    };
    use crate::plugins::world::{GroundPlane, NavWorld, ZoneScopedEntity};
    use crate::states::AppState;

    fn setup_in_world_gameplay_app() -> App {
        let mut app = build_headless_gameplay_app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
        // Frame 1 requests Boot -> InWorld; Frame 2 enters InWorld and spawns entities.
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InWorld
        );
        app
    }

    #[test]
    fn invalid_campaign_catalog_does_not_spawn_player() {
        let mut app = build_headless_gameplay_app();
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
        app.insert_resource(GameCampaignCatalog {
            catalog: arpg_domain::campaign::CampaignCatalog::baseline_phase6(),
            load_error: Some("intentional invalid-catalog test fixture".to_owned()),
        });
        app.update();
        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InWorld
        );
        let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
        assert_eq!(players.iter(app.world()).count(), 0);
    }

    #[test]
    fn valid_campaign_catalog_spawns_exactly_one_player() {
        let mut app = setup_in_world_gameplay_app();
        assert!(app.world().resource::<GameCampaignCatalog>().is_valid());
        let mut players = app.world_mut().query_filtered::<Entity, With<Player>>();
        assert_eq!(players.iter(app.world()).count(), 1);
    }

    #[test]
    fn startup_restores_paid_enemy_ledger_before_spawning_encounter() {
        let save_path = std::env::temp_dir().join(format!(
            "project_arpg_paid_enemy_startup_test_{}.ron",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&save_path);
        let Ok(paid_spawn) = EnemySpawnId::parse("spawn.courtyard_ashen_stalker") else {
            panic!("valid built-in spawn ID");
        };
        let Ok(health) = arpg_domain::combat::Health::new(100.0) else {
            panic!("valid test health");
        };
        let paid = std::collections::BTreeSet::from([paid_spawn.clone()]);
        let save = to_save_file_v3(
            arpg_domain::ids::ItemInstanceIdGenerator::default(),
            &arpg_domain::inventory::Inventory::default(),
            &arpg_domain::equipment::EquipmentState::default(),
            &arpg_domain::progression::CharacterProgression::new(),
            &paid,
            &health,
            PlanarPoint::new(0.0, 0.0),
        );
        let Ok(encoded) = ron::ser::to_string(&save) else {
            panic!("serialize startup save fixture");
        };
        let Ok(()) = std::fs::write(&save_path, encoded) else {
            panic!("write startup save fixture");
        };

        let mut app = build_headless_gameplay_app();
        app.insert_resource(SaveFileConfig {
            path: save_path.clone(),
        });
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )));
        app.update();
        app.update();

        assert!(
            app.world()
                .resource::<PaidEnemyXpLedger>()
                .paid_spawn_ids
                .contains(&paid_spawn)
        );
        let mut enemy_query = app.world_mut().query::<&EnemyDropMeta>();
        let spawned_ids: Vec<_> = enemy_query
            .iter(app.world())
            .map(|meta| meta.spawn_id.clone())
            .collect();
        assert_eq!(spawned_ids.len(), 1);
        assert_ne!(spawned_ids[0], paid_spawn);
        let _ = std::fs::remove_file(save_path);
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
        let mut q = app.world_mut().query_filtered::<(
            &mut Transform,
            &mut GlobalTransform,
            &mut PlayerMovementState,
        ), With<Player>>();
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

        assert!(
            projection.is_changed(),
            "camera config must rebuild Projection"
        );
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
            let Ok(mut mods) = mods_query.single_mut(app.world_mut()) else {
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
            let Ok(mut mods) = mods_query.single_mut(app.world_mut()) else {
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
        app.world_mut()
            .resource_mut::<CursorWorldAim>()
            .world_position = Some(Vec3::new(0.0, 0.0, -5.0));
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

    fn world_pickup_entities(app: &mut App) -> Vec<Entity> {
        let mut query = app
            .world_mut()
            .query_filtered::<Entity, With<WorldPickup>>();
        let mut list: Vec<Entity> = query.iter(app.world()).collect();
        list.sort_by_key(|e| e.to_bits());
        list
    }

    fn make_catalog_item(app: &mut App, def_slug: &str, rarity: ItemRarity) -> ItemInstance {
        let Ok(def_id) = ItemDefinitionId::parse(def_slug) else {
            panic!("invalid test item id {def_slug}");
        };
        let def = {
            let catalog = app.world().resource::<GameItemCatalog>();
            let Some(found) = catalog.items.item(&def_id) else {
                panic!("missing catalog item {def_slug}");
            };
            found.clone()
        };
        let instance_id = app
            .world_mut()
            .resource_mut::<ItemIdCounter>()
            .generator
            .allocate()
            .expect("test item instance ID allocation");
        let rolled_mods = if rarity == ItemRarity::Normal {
            Vec::new()
        } else {
            let catalog = app.world().resource::<GameItemCatalog>();
            let eligible = catalog.items.affixes_for_category(def.category);
            eligible
                .into_iter()
                .take(rarity.rolled_mod_count())
                .map(|affix| arpg_domain::item::RolledModifier {
                    mod_id: affix.id.clone(),
                    display_name: affix.display_name.clone(),
                    modifier: affix.modifier.clone(),
                })
                .collect()
        };
        let Ok(instance) = ItemInstance::new(instance_id, &def, rarity, 1, rolled_mods) else {
            panic!("failed building test item {def_slug}");
        };
        instance
    }

    fn spawn_pickup_at(app: &mut App, pos: PlanarPoint, instance: ItemInstance) -> Entity {
        let mut entity = Entity::PLACEHOLDER;
        app.world_mut().commands().queue(move |world: &mut World| {
            let transform = Transform::from_xyz(pos.x, 0.0, pos.z);
            let id = world
                .spawn((
                    WorldPickup { instance },
                    ZoneScopedEntity,
                    crate::plugins::items::WorldPickupProxy {
                        local_offset: Vec3::new(0.0, 0.28, 0.0),
                        radius: 0.55,
                    },
                    transform,
                    GlobalTransform::from(transform),
                    Visibility::Visible,
                ))
                .id();
            entity = id;
        });
        let _ = spawn_world_pickup; // keep import exercised in test builds
        app.update();
        entity
    }

    fn player_inventory_count(app: &mut App) -> usize {
        let mut q = app
            .world_mut()
            .query_filtered::<&PlayerInventory, With<Player>>();
        let Ok(inv) = q.single(app.world()) else {
            panic!("expected single PlayerInventory");
        };
        inv.inventory.used_slots()
    }

    fn player_effective_breakdown(app: &mut App) -> arpg_domain::stats::CharacterStatsBreakdown {
        let mut q = app
            .world_mut()
            .query_filtered::<&PlayerEffectiveStats, With<Player>>();
        let Ok(stats) = q.single(app.world()) else {
            panic!("expected single PlayerEffectiveStats");
        };
        stats.breakdown
    }

    #[test]
    fn enemy_defeat_spawns_deterministic_walkable_loot_strictly_once() {
        let mut app = setup_in_world_gameplay_app();
        app.insert_resource(EncounterLootSeed { seed: 0xDEAD_BEEF });

        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -24.0));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, -4.5));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));

        // Defeat stalker via Heavy Strike (28) + two Basic Strikes (12 + 12 = 52 >= 50).
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
        });
        for _ in 0..55 {
            app.update();
        }
        for _ in 0..2 {
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: basic_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..30 {
                app.update();
            }
        }

        assert!(app.world().get::<CombatantDead>(stalker).is_some());
        assert!(app.world().get::<EnemyLootDropped>(stalker).is_some());

        let drops_after_death = world_pickup_entities(&mut app);
        assert!(
            !drops_after_death.is_empty(),
            "defeating Ashen Stalker should spawn deterministic loot"
        );
        for drop_entity in &drops_after_death {
            let Some(tf) = app.world().get::<Transform>(*drop_entity) else {
                panic!("expected Transform on WorldPickup");
            };
            let planar = PlanarPoint::new(tf.translation.x, tf.translation.z);
            assert!(
                app.world()
                    .resource::<NavWorld>()
                    .grid()
                    .is_world_point_clear(planar),
                "dropped item at ({:.2}, {:.2}) must sit on walkable courtyard ground",
                planar.x,
                planar.z
            );
        }

        // Advance more frames (past death presentation despawn) — drops must not duplicate.
        for _ in 0..50 {
            app.update();
        }
        assert_eq!(
            world_pickup_entities(&mut app).len(),
            drops_after_death.len(),
            "loot table must roll strictly once per enemy death"
        );
    }

    #[test]
    fn deterministic_encounter_seed_produces_identical_drop_across_runs() {
        let collect_first_drop = |seed: u64| {
            let mut app = setup_in_world_gameplay_app();
            app.insert_resource(EncounterLootSeed { seed });
            let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
            let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
            teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -24.0));
            teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, -4.5));
            teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));

            app.world_mut().write_message(PlayerActionRequest {
                skill_id: heavy_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..55 {
                app.update();
            }
            for _ in 0..2 {
                app.world_mut().write_message(PlayerActionRequest {
                    skill_id: basic_strike_id(),
                    cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
                });
                for _ in 0..30 {
                    app.update();
                }
            }
            let drops = world_pickup_entities(&mut app);
            drops
                .into_iter()
                .filter_map(|e| {
                    app.world()
                        .get::<WorldPickup>(e)
                        .map(|w| w.instance.clone())
                })
                .collect::<Vec<_>>()
        };

        let run_a = collect_first_drop(0xCAFE_1234);
        let run_b = collect_first_drop(0xCAFE_1234);
        assert!(!run_a.is_empty());
        assert_eq!(run_a, run_b);
    }

    #[test]
    fn intentional_pickup_adds_item_despawns_world_drop_and_prevents_double_pickup() {
        let mut app = setup_in_world_gameplay_app();
        let spawn = app.world().resource::<NavWorld>().spawn_position();
        let cleaver = make_catalog_item(&mut app, "item.iron_cleaver", ItemRarity::Magic);
        let pickup_entity = spawn_pickup_at(
            &mut app,
            PlanarPoint::new(spawn.x + 1.0, spawn.z),
            cleaver.clone(),
        );

        assert_eq!(player_inventory_count(&mut app), 0);
        assert_eq!(world_pickup_entities(&mut app), vec![pickup_entity]);

        // Duplicate pickup requests in the same frame + across frames only yield 1 item.
        app.world_mut().write_message(PickupInteractRequest {
            target: None,
            approach_if_far: false,
        });
        app.world_mut().write_message(PickupInteractRequest {
            target: Some(pickup_entity),
            approach_if_far: false,
        });
        app.update();
        app.update();

        assert_eq!(player_inventory_count(&mut app), 1);
        assert!(world_pickup_entities(&mut app).is_empty());
        assert!(app.world().get_entity(pickup_entity).is_err());

        // Subsequent [F] pickup fails cleanly with zero duplicate items.
        app.world_mut().write_message(PickupInteractRequest {
            target: None,
            approach_if_far: false,
        });
        app.update();
        assert_eq!(player_inventory_count(&mut app), 1);
    }

    #[test]
    fn clicking_distant_pickup_approaches_and_collects_when_entering_range() {
        let mut app = setup_in_world_gameplay_app();
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        teleport_enemy(&mut app, mauler, Vec3::new(-24.0, 0.0, -24.0));
        teleport_enemy(&mut app, stalker, Vec3::new(24.0, 0.0, -24.0));

        let spawn = app.world().resource::<NavWorld>().spawn_position();
        let ring = make_catalog_item(&mut app, "item.ashen_band", ItemRarity::Normal);
        let pickup = spawn_pickup_at(&mut app, PlanarPoint::new(spawn.x + 5.0, spawn.z), ring);

        app.world_mut().write_message(PickupInteractRequest {
            target: Some(pickup),
            approach_if_far: true,
        });

        for _ in 0..120 {
            app.update();
            if player_inventory_count(&mut app) == 1 {
                break;
            }
        }

        assert_eq!(player_inventory_count(&mut app), 1);
        assert!(app.world().get_entity(pickup).is_err());
    }

    #[test]
    fn full_inventory_rejects_pickup_and_preserves_world_drop() {
        let mut app = setup_in_world_gameplay_app();
        let spawn = app.world().resource::<NavWorld>().spawn_position();

        // Fill all 20 inventory slots with distinct items.
        let mut items = Vec::with_capacity(INVENTORY_CAPACITY);
        for _ in 0..INVENTORY_CAPACITY {
            items.push(make_catalog_item(
                &mut app,
                "item.iron_cleaver",
                ItemRarity::Normal,
            ));
        }
        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            for item in items {
                let Ok(_) = inv.inventory.add_item(item, &catalog) else {
                    panic!("expected room in test inventory");
                };
            }
        }
        assert_eq!(player_inventory_count(&mut app), INVENTORY_CAPACITY);

        let extra = make_catalog_item(&mut app, "item.oak_maul", ItemRarity::Rare);
        let pickup = spawn_pickup_at(&mut app, PlanarPoint::new(spawn.x + 0.8, spawn.z), extra);

        app.world_mut().write_message(PickupInteractRequest {
            target: Some(pickup),
            approach_if_far: false,
        });
        app.update();

        assert_eq!(player_inventory_count(&mut app), INVENTORY_CAPACITY);
        assert!(
            app.world().get_entity(pickup).is_ok(),
            "world drop must remain intact when inventory is full"
        );
        let status = &app.world().resource::<InventoryPanelState>().status_message;
        assert!(
            status.contains("Cannot pick up"),
            "unexpected status message: {status}"
        );
    }

    #[test]
    fn equipping_gear_updates_effective_stats_health_max_without_healing_and_combat_damage() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(-24.0, 0.0, -24.0));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, -4.5));

        // Injure player to 75/100 HP first so we verify equipping max-HP armor does not silently heal.
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&mut CombatantHealth, With<Player>>();
            let Ok(mut hp) = q.single_mut(app.world_mut()) else {
                panic!("expected Player CombatantHealth");
            };
            hp.health.apply_damage(25.0);
        }

        let oak_maul = make_catalog_item(&mut app, "item.oak_maul", ItemRarity::Normal); // +8 flat, +10% strike
        let warden = make_catalog_item(&mut app, "item.warden_hauberk", ItemRarity::Normal); // +50 max HP
        let band = make_catalog_item(&mut app, "item.ashen_band", ItemRarity::Normal); // +12% action speed, +5% move

        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            let Ok(_) = inv.inventory.add_item(oak_maul, &catalog) else {
                panic!("add oak_maul");
            };
            let Ok(_) = inv.inventory.add_item(warden, &catalog) else {
                panic!("add warden");
            };
            let Ok(_) = inv.inventory.add_item(band, &catalog) else {
                panic!("add band");
            };
        }

        for slot in 0..3 {
            app.world_mut()
                .write_message(EquipmentCommandRequest::EquipFromInventory {
                    inventory_slot: slot,
                });
        }
        app.update();

        let stats = player_effective_breakdown(&mut app);
        assert_eq!(stats.flat_strike_damage, 8.0);
        assert!((stats.damage_multiplier - 1.10).abs() < 1e-4);
        assert_eq!(stats.max_health, 150.0);
        assert!((stats.movement_speed_multiplier - 1.05).abs() < 1e-4);
        assert!((stats.action_speed_multiplier - 1.12).abs() < 1e-4);

        // Max HP rose to 150, current HP stayed at 75.0 (no silent heal).
        {
            let mut q = app
                .world_mut()
                .query_filtered::<(&CombatantHealth, &PlayerMovementModifiers), With<Player>>();
            let Ok((hp, mods)) = q.single(app.world()) else {
                panic!("expected Player health & mods");
            };
            assert_eq!(hp.health.maximum(), 150.0);
            assert_eq!(hp.health.current(), 75.0);
            assert!((mods.modifiers.movement_speed_multiplier - 1.05).abs() < 1e-4);
            assert!((mods.modifiers.action_speed_multiplier - 1.12).abs() < 1e-4);
        }

        // Verify equipped gear increases actual Basic Strike damage: (12 + 8) * 1.10 = 22 damage -> Stalker 50 -> 28 HP.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
        });
        for _ in 0..25 {
            app.update();
        }
        assert!(
            (entity_health(&app, stalker) - 28.0).abs() < 1e-3,
            "expected Stalker at 28.0 HP after boosted strike (got {})",
            entity_health(&app, stalker)
        );
    }

    #[test]
    fn replacing_equipped_item_on_full_bag_swaps_atomically_and_failed_ops_do_not_drop_or_mutate() {
        let mut app = setup_in_world_gameplay_app();
        let first_weapon = make_catalog_item(&mut app, "item.iron_cleaver", ItemRarity::Normal);
        let first_id = first_weapon.instance_id;
        let second_weapon = make_catalog_item(&mut app, "item.oak_maul", ItemRarity::Magic);
        let second_id = second_weapon.instance_id;
        let supply = make_catalog_item(&mut app, "item.ashen_shard", ItemRarity::Normal);

        // Put first_weapon in bag slot 0 and equip it.
        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            let Ok(_) = inv.inventory.add_item(first_weapon, &catalog) else {
                panic!("add first_weapon");
            };
        }
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 0 });
        app.update();

        // Fill all 20 inventory slots: slot 0 gets second_weapon, slot 1 gets non-equippable Supply, slots 2..20 filled.
        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut extras = Vec::new();
            for _ in 2..INVENTORY_CAPACITY {
                extras.push(make_catalog_item(
                    &mut app,
                    "item.tattered_brigandine",
                    ItemRarity::Normal,
                ));
            }
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            let Ok(_) = inv.inventory.add_item(second_weapon, &catalog) else {
                panic!("add second_weapon");
            };
            let Ok(_) = inv.inventory.add_item(supply, &catalog) else {
                panic!("add supply");
            };
            for extra in extras {
                let Ok(_) = inv.inventory.add_item(extra, &catalog) else {
                    panic!("fill bag");
                };
            }
            assert_eq!(inv.inventory.used_slots(), INVENTORY_CAPACITY);
        }

        // Swap second_weapon into Weapon slot even with 20/20 slots used -> first_weapon returns to slot 0!
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 0 });
        app.update();

        {
            let mut q = app
                .world_mut()
                .query_filtered::<(&PlayerInventory, &PlayerEquipment), With<Player>>();
            let Ok((inv, eq)) = q.single(app.world()) else {
                panic!("expected Player inventory & equipment");
            };
            assert_eq!(
                eq.equipment
                    .get(EquipmentSlot::Weapon)
                    .map(|i| i.instance_id),
                Some(second_id)
            );
            assert_eq!(inv.inventory.get(0).map(|i| i.instance_id), Some(first_id));
        }

        // Failed equip (non-equippable Supply at slot 1) & failed unequip (full bag) must not mutate or spawn drops.
        let snapshot_before = {
            let mut q = app
                .world_mut()
                .query_filtered::<(&PlayerInventory, &PlayerEquipment), With<Player>>();
            let Ok((inv, eq)) = q.single(app.world()) else {
                panic!("expected Player");
            };
            (inv.clone(), eq.clone())
        };
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 1 });
        app.world_mut()
            .write_message(EquipmentCommandRequest::UnequipToInventory {
                slot: EquipmentSlot::Weapon,
            });
        app.update();

        assert!(world_pickup_entities(&mut app).is_empty());
        {
            let mut q = app
                .world_mut()
                .query_filtered::<(&PlayerInventory, &PlayerEquipment), With<Player>>();
            let Ok((inv, eq)) = q.single(app.world()) else {
                panic!("expected Player");
            };
            assert_eq!(inv, &snapshot_before.0);
            assert_eq!(eq, &snapshot_before.1);
        }
    }

    #[test]
    fn open_inventory_ui_or_pointer_capture_blocks_world_movement_and_skills() {
        let mut app = setup_in_world_gameplay_app();
        let spawn = app.world().resource::<NavWorld>().spawn_position();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(-24.0, 0.0, -24.0));
        teleport_enemy(&mut app, stalker, Vec3::new(24.0, 0.0, -24.0));

        // Open inventory modal and simulate LMB + Space press while UI is open.
        app.world_mut()
            .resource_mut::<InventoryPanelState>()
            .is_open = true;
        {
            let mut mouse = app.world_mut().resource_mut::<ButtonInput<MouseButton>>();
            mouse.press(MouseButton::Left);
        }
        {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.press(KeyCode::Space);
        }
        app.update();

        assert_eq!(
            player_translation(&mut app),
            Vec3::new(spawn.x, 0.0, spawn.z)
        );
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);

        // Close panel, but set pointer_over_ui = true (hovering HUD strip); actions stay blocked.
        app.world_mut()
            .resource_mut::<InventoryPanelState>()
            .is_open = false;
        app.world_mut()
            .resource_mut::<UiInputCapture>()
            .pointer_over_ui = true;
        app.update();
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);

        // Release UI capture -> Space Evade works again!
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<UiInputCapture>()
            .pointer_over_ui = false;
        app.update();

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert_ne!(player_action_phase(&mut app), ActionPhase::Idle);
    }

    #[test]
    fn versioned_save_and_load_roundtrip_and_invalid_save_rejection_are_atomic() {
        let mut app = setup_in_world_gameplay_app();
        let save_path = std::env::temp_dir().join(format!(
            "project_arpg_phase4_save_test_{}.ron",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&save_path);
        app.insert_resource(SaveFileConfig {
            path: save_path.clone(),
        });

        let cleaver = make_catalog_item(&mut app, "item.iron_cleaver", ItemRarity::Normal);
        let cleaver_id = cleaver.instance_id;
        let hauberk = make_catalog_item(&mut app, "item.warden_hauberk", ItemRarity::Rare);
        let hauberk_id = hauberk.instance_id;

        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            let Ok(_) = inv.inventory.add_item(cleaver, &catalog) else {
                panic!("add cleaver");
            };
            let Ok(_) = inv.inventory.add_item(hauberk, &catalog) else {
                panic!("add hauberk");
            };
        }
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 1 });
        teleport_player(&mut app, Vec3::new(2.0, 0.0, 5.0));
        app.update();

        {
            let mut q = app
                .world_mut()
                .query_filtered::<&mut CombatantHealth, With<Player>>();
            let Ok(mut hp) = q.single_mut(app.world_mut()) else {
                panic!("expected Player CombatantHealth");
            };
            hp.health.apply_damage(15.0);
        }

        // Save snapshot.
        app.world_mut().write_message(SaveLoadRequest::Save);
        app.update();
        assert!(save_path.is_file(), "expected save file to be written");

        // Mutate state + drop a transient pickup, then load snapshot back.
        let shard = make_catalog_item(&mut app, "item.ashen_shard", ItemRarity::Normal);
        let _ = spawn_pickup_at(&mut app, PlanarPoint::new(0.0, 4.0), shard);
        teleport_player(&mut app, Vec3::new(-4.0, 0.0, 7.0));
        app.world_mut()
            .write_message(EquipmentCommandRequest::UnequipToInventory {
                slot: EquipmentSlot::Armor,
            });
        app.update();

        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();

        assert!(world_pickup_entities(&mut app).is_empty());
        assert_eq!(player_translation(&mut app), Vec3::new(2.0, 0.0, 5.0));
        {
            let mut q = app.world_mut().query_filtered::<(
                &PlayerInventory,
                &PlayerEquipment,
                &PlayerEffectiveStats,
                &CombatantHealth,
            ), With<Player>>();
            let Ok((inv, eq, stats, hp)) = q.single(app.world()) else {
                panic!("expected Player state after Load");
            };
            assert_eq!(
                inv.inventory.get(0).map(|i| i.instance_id),
                Some(cleaver_id)
            );
            assert_eq!(
                eq.equipment
                    .get(EquipmentSlot::Armor)
                    .map(|i| i.instance_id),
                Some(hauberk_id)
            );
            assert!(stats.breakdown.max_health >= 150.0);
            assert_eq!(hp.health.current(), 85.0);
        }

        // Overwrite save file with corrupt RON and verify Load rejects cleanly without mutating player state.
        let Ok(()) = std::fs::write(&save_path, "(schema_version: 999, invalid_field: true)")
        else {
            panic!("failed writing corrupt save test file");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();

        let status = &app.world().resource::<InventoryPanelState>().status_message;
        assert!(
            status.contains("Load failed") || status.contains("Load rejected"),
            "unexpected status after corrupt save load: {status}"
        );
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&PlayerEquipment, With<Player>>();
            let Ok(eq) = q.single(app.world()) else {
                panic!("expected PlayerEquipment");
            };
            assert_eq!(
                eq.equipment
                    .get(EquipmentSlot::Armor)
                    .map(|i| i.instance_id),
                Some(hauberk_id),
                "corrupt load must not clobber existing state"
            );
        }

        let _ = std::fs::remove_file(&save_path);
    }

    fn player_progression_snapshot(
        app: &mut App,
    ) -> arpg_domain::progression::CharacterProgression {
        let mut q = app
            .world_mut()
            .query_filtered::<&PlayerProgression, With<Player>>();
        let Ok(prog) = q.single(app.world()) else {
            panic!("expected single PlayerProgression");
        };
        prog.progression.clone()
    }

    fn total_xp_earned(progression: &arpg_domain::progression::CharacterProgression) -> u64 {
        use arpg_domain::progression::xp_required_for_next_level;

        (1..progression.level())
            .filter_map(xp_required_for_next_level)
            .sum::<u64>()
            .saturating_add(progression.xp())
    }

    fn passive_id(raw: &str) -> PassiveNodeId {
        let Ok(id) = PassiveNodeId::parse(raw) else {
            panic!("invalid passive ID literal: {raw}");
        };
        id
    }

    #[test]
    fn enemy_defeat_awards_xp_once_levels_up_and_preserves_missing_hp() {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -24.0));
        teleport_enemy(&mut app, stalker, Vec3::new(0.0, 0.0, -4.5));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));

        // Injure player to 75/100 HP first to ensure leveling up never grants a silent heal.
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&mut CombatantHealth, With<Player>>();
            let Ok(mut hp) = q.single_mut(app.world_mut()) else {
                panic!("expected Player CombatantHealth");
            };
            hp.health.apply_damage(25.0);
        }

        // Defeat Ashen Stalker (60 XP -> Level 1 with 60/100 XP).
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
        });
        for _ in 0..55 {
            app.update();
        }
        for _ in 0..2 {
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: basic_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..30 {
                app.update();
            }
        }
        assert!(app.world().get::<CombatantDead>(stalker).is_some());
        assert!(app.world().get::<EnemyXpAwarded>(stalker).is_some());

        let after_stalker = player_progression_snapshot(&mut app);
        assert_eq!(after_stalker.level(), 1);
        assert_eq!(after_stalker.xp(), 60);

        // Advance past death presentation despawn — Stalker XP must never double-count.
        for _ in 0..50 {
            app.update();
        }
        assert_eq!(player_progression_snapshot(&mut app).xp(), 60);

        // Move Mauler into range and defeat it (110 XP -> total 170 XP => Level 2 with 70/200 XP).
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -4.5));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));
        let mut level_up_events: Vec<PlayerLevelUpMessage> = Vec::new();
        for _ in 0..2 {
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: heavy_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..85 {
                app.update();
                let mut reader = app
                    .world_mut()
                    .resource_mut::<Messages<PlayerLevelUpMessage>>();
                for msg in reader.drain() {
                    level_up_events.push(msg);
                }
            }
        }
        for _ in 0..5 {
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: basic_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..35 {
                app.update();
                let mut reader = app
                    .world_mut()
                    .resource_mut::<Messages<PlayerLevelUpMessage>>();
                for msg in reader.drain() {
                    level_up_events.push(msg);
                }
            }
            if app.world().get::<CombatantDead>(mauler).is_some() {
                break;
            }
        }
        assert!(app.world().get::<CombatantDead>(mauler).is_some());

        let after_mauler = player_progression_snapshot(&mut app);
        assert_eq!(after_mauler.level(), 2);
        assert_eq!(after_mauler.xp(), 70);
        assert_eq!(after_mauler.available_attribute_points(), 2);
        assert_eq!(after_mauler.available_passive_points(), 1);
        assert_eq!(level_up_events.len(), 1);
        assert_eq!(level_up_events[0].previous_level, 1);
        assert_eq!(level_up_events[0].new_level, 2);
        assert_eq!(level_up_events[0].levels_gained, 1);

        // Player HP remained at 75.0 (or below if hit by Mauler) — never healed back to 100.0!
        assert!(player_health_current(&mut app) <= 75.0);
    }

    #[test]
    fn allocating_attributes_and_passives_updates_live_combat_damage_health_and_evade_zero_damage()
    {
        let mut app = setup_in_world_gameplay_app();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, stalker, Vec3::new(24.0, 0.0, -24.0));
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -4.5));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));

        // Injure player to 75/100 HP and advance to Level 3 (4 attr pts, 2 passive pts).
        {
            let mut q = app
                .world_mut()
                .query_filtered::<(&mut CombatantHealth, &mut PlayerProgression), With<Player>>();
            let Ok((mut hp, mut prog)) = q.single_mut(app.world_mut()) else {
                panic!("expected Player health & progression");
            };
            hp.health.apply_damage(25.0);
            let Ok(_) = prog.progression.award_xp(300) else {
                panic!("award 300 XP");
            };
        }

        // Equip Oak Maul (+8 flat strike, +10% strike damage).
        let oak_maul = make_catalog_item(&mut app, "item.oak_maul", ItemRarity::Normal);
        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            let Ok(_) = inv.inventory.add_item(oak_maul, &catalog) else {
                panic!("add oak_maul");
            };
        }
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 0 });
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Might,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Might,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Vitality,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Agility,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.battle_origin",
            )));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.heavy_impact",
            )));
        app.update();

        let stats = player_effective_breakdown(&mut app);
        // Max HP = 100 base + 8 (1 Vitality) + 15 (Battle Origin) = 123.0; current HP stays 75.0!
        assert!((stats.max_health - 123.0).abs() < 1e-4);
        assert_eq!(player_health_current(&mut app), 75.0);
        // Flat strike = 8.0 (Oak Maul) + 3.0 (2 Might) + 3.0 (Heavy Impact) = 14.0.
        assert!((stats.flat_strike_damage - 14.0).abs() < 1e-4);
        // Damage mult = 1.0 + 0.10 (Oak Maul) + 0.06 (2 Might) + 0.08 (Battle Origin) + 0.10 (Heavy Impact) = 1.34.
        assert!((stats.damage_multiplier - 1.34).abs() < 1e-4);
        assert!((stats.action_speed_multiplier - 1.02).abs() < 1e-4);
        assert!((stats.movement_speed_multiplier - 1.015).abs() < 1e-4);

        // Evade must remain strictly zero-damage even with +14 flat & x1.34 multipliers!
        let mauler_hp_before = entity_health(&app, mauler);
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
        });
        for _ in 0..35 {
            app.update();
        }
        assert_eq!(entity_health(&app, mauler), mauler_hp_before);

        // Basic Strike (12 base) -> (12 + 14) * 1.34 = 34.84 damage!
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));
        teleport_enemy(&mut app, mauler, Vec3::new(0.0, 0.0, -4.5));
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
        });
        for _ in 0..25 {
            app.update();
        }
        let expected_hp = mauler_hp_before - 34.84;
        assert!(
            (entity_health(&app, mauler) - expected_hp).abs() < 1e-2,
            "expected Mauler HP {expected_hp:.2}, got {:.2}",
            entity_health(&app, mauler)
        );
    }

    #[test]
    fn passive_prerequisites_refund_and_full_respec_enforce_graph_invariants() {
        let mut app = setup_in_world_gameplay_app();
        {
            let mut q = app
                .world_mut()
                .query_filtered::<(&mut CombatantHealth, &mut PlayerProgression), With<Player>>();
            let Ok((mut hp, mut prog)) = q.single_mut(app.world_mut()) else {
                panic!("expected Player");
            };
            hp.health.apply_damage(20.0);
            let Ok(_) = prog.progression.award_xp(300) else {
                panic!("award 300 XP");
            };
        }

        // Cannot allocate child node before root prerequisite.
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.heavy_impact",
            )));
        app.update();
        let snap = player_progression_snapshot(&mut app);
        assert!(snap.allocated_passives().is_empty());
        assert_eq!(snap.available_passive_points(), 2);

        // Allocate parent then child cleanly.
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.battle_origin",
            )));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.heavy_impact",
            )));
        app.update();
        assert_eq!(
            player_progression_snapshot(&mut app).available_passive_points(),
            0
        );

        // Cannot refund parent while dependent child is allocated.
        app.world_mut()
            .write_message(ProgressionCommandRequest::RefundPassive(passive_id(
                "passive.battle_origin",
            )));
        app.update();
        assert_eq!(
            player_progression_snapshot(&mut app)
                .allocated_passives()
                .len(),
            2
        );

        // Refund child leaf then parent root -> succeeds.
        app.world_mut()
            .write_message(ProgressionCommandRequest::RefundPassive(passive_id(
                "passive.heavy_impact",
            )));
        app.world_mut()
            .write_message(ProgressionCommandRequest::RefundPassive(passive_id(
                "passive.battle_origin",
            )));
        app.update();
        let snap = player_progression_snapshot(&mut app);
        assert!(snap.allocated_passives().is_empty());
        assert_eq!(snap.available_passive_points(), 2);

        // Allocate attributes + passives then trigger RespecAll -> everything restores cleanly!
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Might,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Vitality,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.battle_origin",
            )));
        app.update();
        assert!(player_effective_breakdown(&mut app).max_health > 120.0);

        app.world_mut()
            .write_message(ProgressionCommandRequest::RespecAll);
        app.update();
        let after_respec = player_progression_snapshot(&mut app);
        assert_eq!(after_respec.attributes().might, 5);
        assert_eq!(after_respec.attributes().vitality, 5);
        assert_eq!(after_respec.attributes().agility, 5);
        assert_eq!(after_respec.available_attribute_points(), 4);
        assert_eq!(after_respec.available_passive_points(), 2);
        assert!(after_respec.allocated_passives().is_empty());
        assert_eq!(player_effective_breakdown(&mut app).max_health, 100.0);
        assert_eq!(player_health_current(&mut app), 80.0);
    }

    #[test]
    fn progression_panel_key_p_toggles_and_blocks_world_movement_and_skills() {
        let mut app = setup_in_world_gameplay_app();
        let spawn = app.world().resource::<NavWorld>().spawn_position();
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let mauler = enemy_by_archetype(&mut app, &ashen_mauler_id());
        teleport_enemy(&mut app, mauler, Vec3::new(-24.0, 0.0, -24.0));
        teleport_enemy(&mut app, stalker, Vec3::new(24.0, 0.0, -24.0));

        // Open Inventory first, then press [P] -> opens Progression and closes Inventory cleanly.
        app.world_mut()
            .resource_mut::<InventoryPanelState>()
            .is_open = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyP);
        app.update();
        assert!(app.world().resource::<ProgressionPanelState>().is_open);
        assert!(!app.world().resource::<InventoryPanelState>().is_open);

        // Simulate LMB + Space while [P] modal is open -> player actions must stay blocked.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(KeyCode::KeyP);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert_eq!(
            player_translation(&mut app),
            Vec3::new(spawn.x, 0.0, spawn.z)
        );
        assert_eq!(player_phase(&mut app), MovementPhase::Idle);
        assert_eq!(player_action_phase(&mut app), ActionPhase::Idle);

        // Press [P] again to close Progression -> Space Evade works again.
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyP);
        app.update();
        assert!(!app.world().resource::<ProgressionPanelState>().is_open);

        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::Space);
        app.update();
        assert_ne!(player_action_phase(&mut app), ActionPhase::Idle);
    }

    #[test]
    fn save_v3_roundtrip_persists_enemy_xp_ledger_and_v1_migration_and_corrupt_progression_rejection()
     {
        let mut app = setup_in_world_gameplay_app();
        let save_path = std::env::temp_dir().join(format!(
            "project_arpg_phase5_save_test_{}.ron",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&save_path);
        app.insert_resource(SaveFileConfig {
            path: save_path.clone(),
        });

        let cleaver = make_catalog_item(&mut app, "item.iron_cleaver", ItemRarity::Normal);
        let cleaver_id = cleaver.instance_id;
        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app.world_mut().query_filtered::<(
                &mut PlayerInventory,
                &mut PlayerProgression,
                &mut CombatantHealth,
            ), With<Player>>();
            let Ok((mut inv, mut prog, mut hp)) = q.single_mut(app.world_mut()) else {
                panic!("expected Player components");
            };
            let Ok(_) = inv.inventory.add_item(cleaver, &catalog) else {
                panic!("add cleaver");
            };
            let Ok(_) = prog.progression.award_xp(160) else {
                panic!("award 160 XP");
            };
            hp.health.apply_damage(35.0);
        }
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 0 });
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Might,
            ));
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocatePassive(passive_id(
                "passive.battle_origin",
            )));
        teleport_player(&mut app, Vec3::new(2.0, 0.0, 5.0));
        app.update();

        // Simulate an enemy reward paid earlier in the encounter and persist its stable identity.
        let stalker = enemy_by_archetype(&mut app, &ashen_stalker_id());
        let Some(drop_meta) = app.world().get::<EnemyDropMeta>(stalker) else {
            panic!("expected stable enemy spawn metadata");
        };
        let paid_spawn_id = drop_meta.spawn_id.clone();
        app.world_mut()
            .resource_mut::<PaidEnemyXpLedger>()
            .paid_spawn_ids
            .insert(paid_spawn_id.clone());

        // Save V4 snapshot, including progression, paid enemy XP ledger, and campaign state.
        app.world_mut().write_message(SaveLoadRequest::Save);
        app.update();
        let Ok(saved_text) = std::fs::read_to_string(&save_path) else {
            panic!("expected V4 save file on disk");
        };
        assert!(saved_text.contains(&format!("schema_version: {SAVE_SCHEMA_VERSION}")));
        assert!(saved_text.contains("paid_enemy_xp:"));
        assert!(saved_text.contains("progression:"));
        assert!(saved_text.contains("campaign:"));

        // Clear the in-memory ledger and mutate player state, then reload V3 snapshot.
        app.world_mut()
            .resource_mut::<PaidEnemyXpLedger>()
            .paid_spawn_ids
            .clear();
        let shard = make_catalog_item(&mut app, "item.ashen_shard", ItemRarity::Normal);
        let _ = spawn_pickup_at(&mut app, PlanarPoint::new(0.0, 4.0), shard);
        app.world_mut()
            .write_message(ProgressionCommandRequest::RespecAll);
        teleport_player(&mut app, Vec3::new(-4.0, 0.0, 7.0));
        app.update();

        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        assert!(world_pickup_entities(&mut app).is_empty());
        assert_eq!(player_translation(&mut app), Vec3::new(2.0, 0.0, 5.0));
        let restored_prog = player_progression_snapshot(&mut app);
        assert_eq!(restored_prog.level(), 2);
        assert_eq!(restored_prog.xp(), 60);
        assert_eq!(restored_prog.attributes().might, 6);
        assert_eq!(restored_prog.available_attribute_points(), 1);
        assert_eq!(restored_prog.available_passive_points(), 0);
        assert!(
            restored_prog
                .allocated_passives()
                .contains(&passive_id("passive.battle_origin"))
        );
        assert_eq!(player_health_current(&mut app), 65.0);
        assert!(
            app.world()
                .resource::<PaidEnemyXpLedger>()
                .paid_spawn_ids
                .contains(&paid_spawn_id)
        );

        // F9 load also removes already-paid copies that had spawned earlier in this session.
        let xp_before_repeat = player_progression_snapshot(&mut app).xp();
        assert!(app.world().get::<EnemyDropMeta>(stalker).is_none());
        assert_eq!(player_progression_snapshot(&mut app).xp(), xp_before_repeat);

        // Corrupt progression save must reject cleanly without mutating live player state.
        let bad_prog_save = saved_text.replace(
            "available_attribute_points: 1",
            "available_attribute_points: 99",
        );
        let Ok(()) = std::fs::write(&save_path, bad_prog_save) else {
            panic!("failed writing corrupt progression save");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        let status = &app
            .world()
            .resource::<ProgressionPanelState>()
            .status_message;
        assert!(
            status.contains("Load rejected") || status.contains("Load failed"),
            "expected error diagnostic, got: {status}"
        );
        assert_eq!(player_progression_snapshot(&mut app).level(), 2);
        assert_eq!(player_progression_snapshot(&mut app).attributes().might, 6);

        // Legacy Phase 4 SaveFileV1 on disk migrates cleanly to Level 1 while preserving gear/HP/pos.
        let v1_dto = {
            let mut q = app
                .world_mut()
                .query_filtered::<(&PlayerInventory, &PlayerEquipment, &CombatantHealth), With<Player>>();
            let Ok((inv, eq, hp)) = q.single(app.world()) else {
                panic!("expected Player state");
            };
            to_save_file_v1(
                app.world().resource::<ItemIdCounter>().generator,
                &inv.inventory,
                &eq.equipment,
                &hp.health,
                PlanarPoint::new(1.0, 3.0),
            )
        };
        let Ok(v1_ron) = ron::ser::to_string_pretty(&v1_dto, ron::ser::PrettyConfig::default())
        else {
            panic!("serialize v1 fixture");
        };
        let Ok(()) = std::fs::write(&save_path, v1_ron) else {
            panic!("write v1 fixture");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        let migrated = player_progression_snapshot(&mut app);
        assert_eq!(migrated.level(), 1);
        assert_eq!(migrated.xp(), 0);
        assert_eq!(migrated.attributes().might, 5);
        assert_eq!(player_translation(&mut app), Vec3::new(1.0, 0.0, 3.0));
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&PlayerEquipment, With<Player>>();
            let Ok(eq) = q.single(app.world()) else {
                panic!("expected PlayerEquipment");
            };
            assert_eq!(
                eq.equipment
                    .get(EquipmentSlot::Weapon)
                    .map(|i| i.instance_id),
                Some(cleaver_id)
            );
        }

        let _ = std::fs::remove_file(&save_path);
    }

    fn zone_id(raw: &str) -> ZoneId {
        let Ok(id) = ZoneId::parse(raw) else {
            panic!("invalid test ZoneId literal: {raw}");
        };
        id
    }

    fn objective_id(raw: &str) -> ObjectiveId {
        let Ok(id) = ObjectiveId::parse(raw) else {
            panic!("invalid test ObjectiveId literal: {raw}");
        };
        id
    }

    fn encounter_id(raw: &str) -> EncounterId {
        let Ok(id) = EncounterId::parse(raw) else {
            panic!("invalid test EncounterId literal: {raw}");
        };
        id
    }

    fn checkpoint_id(raw: &str) -> CheckpointId {
        let Ok(id) = CheckpointId::parse(raw) else {
            panic!("invalid test CheckpointId literal: {raw}");
        };
        id
    }

    fn enemy_by_spawn_id(app: &mut App, spawn_raw: &str) -> Entity {
        let mut query = app
            .world_mut()
            .query_filtered::<(Entity, &EnemyDropMeta), With<Enemy>>();
        for (entity, meta) in query.iter(app.world()) {
            if meta.spawn_id.as_str() == spawn_raw {
                return entity;
            }
        }
        panic!("expected enemy with spawn_id {spawn_raw}");
    }

    fn defeat_enemy_via_combat(app: &mut App, target: Entity, safe_park: Vec3) {
        let living_others: Vec<Entity> = {
            let mut q = app
                .world_mut()
                .query_filtered::<(Entity, &CombatantHealth), With<Enemy>>();
            q.iter(app.world())
                .filter(|(e, hp)| *e != target && hp.health.is_alive())
                .map(|(e, _)| e)
                .collect()
        };
        for other in living_others {
            teleport_enemy(app, other, safe_park);
        }

        // Wait until any previous skill cooldown/recovery clears before starting.
        for _ in 0..80 {
            if player_action_phase(app) == ActionPhase::Idle {
                break;
            }
            app.update();
        }

        teleport_enemy(app, target, Vec3::new(0.0, 0.0, -4.5));
        teleport_player(app, Vec3::new(0.0, 0.0, -3.0));
        for _ in 0..3 {
            if app.world().get::<CombatantDead>(target).is_some() {
                return;
            }
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: heavy_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..85 {
                app.update();
            }
        }
        for _ in 0..5 {
            if app.world().get::<CombatantDead>(target).is_some() {
                return;
            }
            app.world_mut().write_message(PlayerActionRequest {
                skill_id: basic_strike_id(),
                cursor_world_aim: Some(PlanarPoint::new(0.0, -4.5)),
            });
            for _ in 0..35 {
                app.update();
            }
        }
        assert!(
            app.world().get::<CombatantDead>(target).is_some(),
            "expected enemy {target:?} to be defeated via combat"
        );
    }

    fn enter_forgotten_ruins_from_courtyard(app: &mut App) {
        let stalker = enemy_by_spawn_id(app, "spawn.courtyard_ashen_stalker");
        let mauler = enemy_by_spawn_id(app, "spawn.courtyard_ashen_mauler");
        defeat_enemy_via_combat(app, stalker, Vec3::new(0.0, 0.0, -24.0));
        defeat_enemy_via_combat(app, mauler, Vec3::new(0.0, 0.0, -24.0));
        teleport_player(app, Vec3::new(0.0, 0.0, -13.0));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );
    }

    #[test]
    fn locked_gate_blocks_until_courtyard_cleared_then_transition_swaps_zone_and_snaps_camera() {
        let mut app = setup_in_world_gameplay_app();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.clear_courtyard")),
            ObjectiveStatus::Active
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.enter_ruins")),
            ObjectiveStatus::NotStarted
        );

        // Attempting to cross Ruins Gate while Courtyard Vanguard is undefeated stays blocked.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -13.0));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );
        assert!(
            app.world()
                .resource::<CampaignRuntime>()
                .status_message
                .contains("Locked")
        );

        // Defeat both Courtyard enemies -> encounter clears, objective completes, Ruins Gate unlocks.
        let stalker = enemy_by_spawn_id(&mut app, "spawn.courtyard_ashen_stalker");
        let mauler = enemy_by_spawn_id(&mut app, "spawn.courtyard_ashen_mauler");
        defeat_enemy_via_combat(&mut app, stalker, Vec3::new(0.0, 0.0, -24.0));
        defeat_enemy_via_combat(&mut app, mauler, Vec3::new(0.0, 0.0, -24.0));

        // 60 + 110 (kills) + 25 (encounter) + 40 (objective) = 235 total XP -> Level 2 with 135 XP.
        let prog_after_clear = player_progression_snapshot(&mut app);
        assert_eq!(prog_after_clear.level(), 2);
        assert_eq!(prog_after_clear.xp(), 135);
        assert!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .cleared_encounters
                .contains(&encounter_id("enc.courtyard_vanguard"))
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.clear_courtyard")),
            ObjectiveStatus::Completed
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.enter_ruins")),
            ObjectiveStatus::Active
        );

        // Advancing extra frames never duplicates encounter or objective XP.
        for _ in 0..50 {
            app.update();
        }
        assert_eq!(player_progression_snapshot(&mut app).xp(), 135);

        // Seed transient combat/nav/pickup state before crossing the gate to verify atomic cleanup.
        let shard = make_catalog_item(&mut app, "item.ashen_shard", ItemRarity::Normal);
        let _ = spawn_pickup_at(&mut app, PlanarPoint::new(1.0, 4.0), shard);
        app.world_mut()
            .resource_mut::<GroundSelection>()
            .last_world_position = Some(Vec3::new(2.0, 0.0, 2.0));
        app.world_mut()
            .resource_mut::<CombatTargetSelection>()
            .selected_enemy = Some(stalker);
        app.world_mut().resource_mut::<AreaBurstCueState>().active = true;
        app.world_mut().resource_mut::<EvadeCueState>().active = true;

        teleport_player(&mut app, Vec3::new(0.0, 0.0, -13.0));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();

        // Single-frame atomic swap to Forgotten Ruins + immediate camera snap + Ruins spawns.
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );
        assert_eq!(
            app.world().resource::<NavWorld>().zone_id(),
            &zone_id("zone.forgotten_ruins")
        );
        assert_eq!(app.world().resource::<NavWorld>().half_extent(), 34.0);
        assert_eq!(player_translation(&mut app), Vec3::new(0.0, 0.0, 14.0));
        assert_eq!(
            app.world().resource::<CameraTarget>().position,
            Vec3::new(0.0, 0.0, 14.0)
        );
        let expected_cam = compute_camera_transform(
            Vec3::new(0.0, 0.0, 14.0),
            app.world().resource::<CameraConfig>(),
        );
        let mut cam_q = app
            .world_mut()
            .query_filtered::<&Transform, With<MainCamera>>();
        let Ok(cam_tf) = cam_q.single(app.world()) else {
            panic!("expected single MainCamera");
        };
        assert!((cam_tf.translation - expected_cam.translation).length() < 1e-4);

        assert!(world_pickup_entities(&mut app).is_empty());
        assert!(
            app.world()
                .resource::<GroundSelection>()
                .last_world_position
                .is_none()
        );
        assert!(
            app.world()
                .resource::<CombatTargetSelection>()
                .selected_enemy
                .is_none()
        );
        assert!(!app.world().resource::<AreaBurstCueState>().active);
        assert!(!app.world().resource::<EvadeCueState>().active);
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.enter_ruins")),
            ObjectiveStatus::Completed
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.break_ruins_blockade")),
            ObjectiveStatus::Active
        );
        assert_eq!(player_progression_snapshot(&mut app).xp(), 165);
        assert_eq!(enemy_entities(&mut app).len(), 4);
    }

    #[test]
    fn zone_revisit_preserves_cleared_encounters_and_prevents_duplicate_xp_or_spawns() {
        let mut app = setup_in_world_gameplay_app();
        enter_forgotten_ruins_from_courtyard(&mut app);
        let xp_before_return = player_progression_snapshot(&mut app).xp();

        // Take return portal from Forgotten Ruins back to Ashen Courtyard.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, 16.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();

        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );
        assert_eq!(app.world().resource::<NavWorld>().half_extent(), 32.0);
        assert_eq!(player_translation(&mut app), Vec3::new(0.0, 0.0, -11.0));
        assert!(
            enemy_entities(&mut app).is_empty(),
            "cleared Courtyard encounter must not respawn on revisit"
        );
        assert_eq!(player_progression_snapshot(&mut app).xp(), xp_before_return);
        assert!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .cleared_encounters
                .contains(&encounter_id("enc.courtyard_vanguard"))
        );

        // Travel back into Forgotten Ruins again -> 0 duplicate objective XP, uncleared Ruins enemies present.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -13.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );
        assert_eq!(player_progression_snapshot(&mut app).xp(), xp_before_return);
        assert_eq!(enemy_entities(&mut app).len(), 4);
    }

    #[test]
    fn full_campaign_chain_unlocks_sanctum_reliquary_and_shortcut_to_courtyard() {
        let mut app = setup_in_world_gameplay_app();
        enter_forgotten_ruins_from_courtyard(&mut app);

        // Sanctum Stair is locked before clearing Gate Wardens.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -16.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );

        // Defeat Gate Wardens pack in Forgotten Ruins.
        let warden = enemy_by_spawn_id(&mut app, "spawn.ruins_mauler_warden");
        let escort = enemy_by_spawn_id(&mut app, "spawn.ruins_stalker_escort");
        defeat_enemy_via_combat(&mut app, warden, Vec3::new(0.0, 0.0, -24.0));
        defeat_enemy_via_combat(&mut app, escort, Vec3::new(0.0, 0.0, -24.0));

        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.break_ruins_blockade")),
            ObjectiveStatus::Completed
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.reclaim_sanctum")),
            ObjectiveStatus::Active
        );

        // Enter Obsidian Sanctum via northern stair.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -16.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.obsidian_sanctum")
        );
        assert_eq!(app.world().resource::<NavWorld>().half_extent(), 28.0);
        assert_eq!(player_translation(&mut app), Vec3::new(0.0, 0.0, 13.5));

        // Shortcut waystone to Courtyard remains locked until Reliquary location is reached.
        teleport_player(&mut app, Vec3::new(9.5, 0.0, 11.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.obsidian_sanctum")
        );

        // Step onto Obsidian Reliquary trigger (0.0, -9.5) -> completes final campaign objective!
        let xp_before_reliquary = total_xp_earned(&player_progression_snapshot(&mut app));
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -9.5));
        app.update();
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .objective_status(&objective_id("obj.reclaim_sanctum")),
            ObjectiveStatus::Completed
        );
        assert_eq!(
            total_xp_earned(&player_progression_snapshot(&mut app)),
            xp_before_reliquary + 150
        );
        for _ in 0..10 {
            app.update();
        }
        assert_eq!(
            total_xp_earned(&player_progression_snapshot(&mut app)),
            xp_before_reliquary + 150
        );

        // Take unlocked Sanctum Waystone shortcut back to Ashen Courtyard (6.0, 4.5).
        teleport_player(&mut app, Vec3::new(9.5, 0.0, 11.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );
        assert_eq!(player_translation(&mut app), Vec3::new(6.0, 0.0, 4.5));
    }

    #[test]
    fn checkpoint_activation_and_cross_zone_death_recovery_preserves_progression_and_world_state() {
        let mut app = setup_in_world_gameplay_app();
        enter_forgotten_ruins_from_courtyard(&mut app);

        // Bind Ruins Shrine checkpoint (-6.0, 11.5).
        teleport_player(&mut app, Vec3::new(-6.0, 0.0, 11.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .active_checkpoint,
            Some(checkpoint_id("chk.ruins_shrine"))
        );

        // Acquire & equip an item, allocate attribute point, and clear Gate Wardens (leaving Ruins Outpost alive).
        let oak_maul = make_catalog_item(&mut app, "item.oak_maul", ItemRarity::Normal);
        let maul_id = oak_maul.instance_id;
        {
            let catalog = app.world().resource::<GameItemCatalog>().items.clone();
            let mut q = app
                .world_mut()
                .query_filtered::<&mut PlayerInventory, With<Player>>();
            let Ok(mut inv) = q.single_mut(app.world_mut()) else {
                panic!("expected PlayerInventory");
            };
            let Ok(_) = inv.inventory.add_item(oak_maul, &catalog) else {
                panic!("add oak_maul");
            };
        }
        app.world_mut()
            .write_message(EquipmentCommandRequest::EquipFromInventory { inventory_slot: 0 });
        app.world_mut()
            .write_message(ProgressionCommandRequest::AllocateAttribute(
                AttributeId::Might,
            ));
        app.update();

        let warden = enemy_by_spawn_id(&mut app, "spawn.ruins_mauler_warden");
        let escort = enemy_by_spawn_id(&mut app, "spawn.ruins_stalker_escort");
        defeat_enemy_via_combat(&mut app, warden, Vec3::new(0.0, 0.0, -24.0));
        defeat_enemy_via_combat(&mut app, escort, Vec3::new(0.0, 0.0, -24.0));

        // Enter Obsidian Sanctum and die to a Sanctum Keeper attack.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -16.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.obsidian_sanctum")
        );

        let keeper = enemy_by_spawn_id(&mut app, "spawn.sanctum_mauler_keeper");
        let acolyte = enemy_by_spawn_id(&mut app, "spawn.sanctum_stalker_acolyte");
        teleport_enemy(&mut app, acolyte, Vec3::new(0.0, 0.0, -22.0));
        teleport_enemy(&mut app, keeper, Vec3::new(0.0, 0.0, -4.5));
        {
            let mut q = app
                .world_mut()
                .query_filtered::<&mut CombatantHealth, With<Player>>();
            let Ok(mut hp) = q.single_mut(app.world_mut()) else {
                panic!("expected Player CombatantHealth");
            };
            let drain = (hp.health.current() - 1.0).max(0.0);
            hp.health.apply_damage(drain);
        }
        teleport_player(&mut app, Vec3::new(0.0, 0.0, -3.0));
        let mut player_is_dead = false;
        for _ in 0..240 {
            app.update();
            let mut q = app
                .world_mut()
                .query_filtered::<Option<&CombatantDead>, With<Player>>();
            let Ok(dead_opt) = q.single(app.world()) else {
                panic!("expected Player");
            };
            if dead_opt.is_some() {
                player_is_dead = true;
                break;
            }
        }
        assert!(player_is_dead, "expected Keeper strike to defeat player");

        let prog_before_respawn = player_progression_snapshot(&mut app);
        let cleared_before_respawn = app
            .world()
            .resource::<CampaignRuntime>()
            .state
            .cleared_encounters
            .clone();

        // Press [R] while dead -> recovers across zones back to Ruins Shrine checkpoint!
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyR);
        app.update();

        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );
        assert_eq!(app.world().resource::<NavWorld>().half_extent(), 34.0);
        assert_eq!(player_translation(&mut app), Vec3::new(-6.0, 0.0, 11.5));
        assert_eq!(
            app.world().resource::<CameraTarget>().position,
            Vec3::new(-6.0, 0.0, 11.5)
        );
        let expected_max_hp = player_effective_breakdown(&mut app).max_health;
        assert_eq!(player_health_current(&mut app), expected_max_hp);
        {
            let mut q = app
                .world_mut()
                .query_filtered::<(Option<&CombatantDead>, &PlayerEquipment), With<Player>>();
            let Ok((dead_opt, eq)) = q.single(app.world()) else {
                panic!("expected Player");
            };
            assert!(dead_opt.is_none());
            assert_eq!(
                eq.equipment
                    .get(EquipmentSlot::Weapon)
                    .map(|i| i.instance_id),
                Some(maul_id)
            );
        }
        assert_eq!(player_progression_snapshot(&mut app), prog_before_respawn);
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .cleared_encounters,
            cleared_before_respawn
        );
        // Cleared Ruins Wardens stay gone; uncleared Ruins Outpost spawns intact.
        assert_eq!(enemy_entities(&mut app).len(), 2);
    }

    #[test]
    fn save_v4_cross_zone_persistence_and_v2_v3_migrations_and_rejection() {
        let mut app = setup_in_world_gameplay_app();
        let save_path = std::env::temp_dir().join(format!(
            "project_arpg_phase6_save_test_{}.ron",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&save_path);
        app.insert_resource(SaveFileConfig {
            path: save_path.clone(),
        });

        enter_forgotten_ruins_from_courtyard(&mut app);
        teleport_player(&mut app, Vec3::new(-6.0, 0.0, 11.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        teleport_player(&mut app, Vec3::new(2.0, 0.0, 8.0));

        app.world_mut().write_message(SaveLoadRequest::Save);
        app.update();
        let Ok(v4_raw) = std::fs::read_to_string(&save_path) else {
            panic!("expected V4 save on disk");
        };
        assert!(v4_raw.contains(&format!("schema_version: {SAVE_SCHEMA_VERSION}")));
        assert!(v4_raw.contains("zone.forgotten_ruins"));
        assert!(v4_raw.contains("chk.ruins_shrine"));

        // Travel back to Courtyard and confirm Load atomically restores Forgotten Ruins + camera + half_extent.
        teleport_player(&mut app, Vec3::new(0.0, 0.0, 16.5));
        app.world_mut().write_message(ZoneInteractRequest);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );

        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );
        assert_eq!(app.world().resource::<NavWorld>().half_extent(), 34.0);
        assert_eq!(player_translation(&mut app), Vec3::new(2.0, 0.0, 8.0));
        assert_eq!(
            app.world().resource::<CameraTarget>().position,
            Vec3::new(2.0, 0.0, 8.0)
        );
        assert_eq!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .active_checkpoint,
            Some(checkpoint_id("chk.ruins_shrine"))
        );

        // Corrupt V4 referencing unknown zone & blocked coordinate must reject atomically.
        let bad_zone = v4_raw.replace("zone.forgotten_ruins", "zone.nonexistent_void");
        let Ok(()) = std::fs::write(&save_path, &bad_zone) else {
            panic!("write bad_zone save");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );

        let blocked_pos = v4_raw
            .replace(
                "player_position: (\n        2.0,\n        8.0,\n    )",
                "player_position: (0.0, 0.0)",
            )
            .replace("player_position: (2.0, 8.0)", "player_position: (0.0, 0.0)");
        let Ok(()) = std::fs::write(&save_path, &blocked_pos) else {
            panic!("write blocked_pos save");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.forgotten_ruins")
        );
        assert_eq!(player_translation(&mut app), Vec3::new(2.0, 0.0, 8.0));

        // Legacy V2 save migrates cleanly into starting zone while preserving progression & coords.
        let Ok(hp) = arpg_domain::combat::Health::new(88.0) else {
            panic!("valid health");
        };
        let mut legacy_prog = arpg_domain::progression::CharacterProgression::new();
        let Ok(_) = legacy_prog.award_xp(120) else {
            panic!("award xp");
        };
        let v2_dto = to_save_file_v2(
            arpg_domain::ids::ItemInstanceIdGenerator::default(),
            &arpg_domain::inventory::Inventory::default(),
            &arpg_domain::equipment::EquipmentState::default(),
            &legacy_prog,
            &hp,
            PlanarPoint::new(1.5, 4.0),
        );
        let Ok(v2_ron) = ron::ser::to_string_pretty(&v2_dto, ron::ser::PrettyConfig::default())
        else {
            panic!("serialize v2 save");
        };
        let Ok(()) = std::fs::write(&save_path, v2_ron) else {
            panic!("write v2 save");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );
        assert_eq!(app.world().resource::<NavWorld>().half_extent(), 32.0);
        assert_eq!(player_translation(&mut app), Vec3::new(1.5, 0.0, 4.0));
        assert_eq!(player_progression_snapshot(&mut app).level(), 2);

        // Legacy V3 save migrates cleanly and reconciles Courtyard encounter if both spawns paid.
        let Ok(s1) = EnemySpawnId::parse("spawn.courtyard_ashen_stalker") else {
            panic!("valid spawn id");
        };
        let Ok(s2) = EnemySpawnId::parse("spawn.courtyard_ashen_mauler") else {
            panic!("valid spawn id");
        };
        let v3_paid = std::collections::BTreeSet::from([s1, s2]);
        let v3_dto = to_save_file_v3(
            arpg_domain::ids::ItemInstanceIdGenerator::default(),
            &arpg_domain::inventory::Inventory::default(),
            &arpg_domain::equipment::EquipmentState::default(),
            &legacy_prog,
            &v3_paid,
            &hp,
            PlanarPoint::new(0.0, 3.5),
        );
        let Ok(v3_ron) = ron::ser::to_string_pretty(&v3_dto, ron::ser::PrettyConfig::default())
        else {
            panic!("serialize v3 save");
        };
        let Ok(()) = std::fs::write(&save_path, v3_ron) else {
            panic!("write v3 save");
        };
        app.world_mut().write_message(SaveLoadRequest::Load);
        app.update();
        assert_eq!(
            app.world().resource::<CampaignRuntime>().state.current_zone,
            zone_id("zone.phase0_test_ground")
        );
        assert!(enemy_entities(&mut app).is_empty());

        let _ = std::fs::remove_file(&save_path);
    }

    #[test]
    fn combat_evade_pickups_and_ui_capture_work_in_secondary_zones() {
        let mut app = setup_in_world_gameplay_app();

        // Authoritative assets/data directory loads cleanly, while broken fixtures fail explicitly.
        let assets_root =
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data"));
        let Ok(loaded_catalog) = GameCampaignCatalog::load_from_directory(assets_root) else {
            panic!("expected assets/data campaign catalog to load cleanly");
        };
        assert_eq!(loaded_catalog.zones().count(), 3);
        assert_eq!(loaded_catalog.objectives_ordered().count(), 4);

        for bad_fixture in [
            "invalid_campaign",
            "invalid_objective",
            "invalid_transition",
        ] {
            let fixture_path = std::path::PathBuf::from(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../tests/fixtures"
            ))
            .join(bad_fixture);
            assert!(
                GameCampaignCatalog::load_from_directory(&fixture_path).is_err(),
                "fixture {bad_fixture} must fail validation explicitly"
            );
        }

        enter_forgotten_ruins_from_courtyard(&mut app);

        // Evade southward toward Ruins central plinth (0.0, 0.0, r=1.1 + agent=0.45) clamps safely outside.
        for _ in 0..70 {
            if player_action_phase(&mut app) == ActionPhase::Idle {
                break;
            }
            app.update();
        }
        teleport_player(&mut app, Vec3::new(0.0, 0.0, 2.5));
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: Some(PlanarPoint::new(0.0, -4.0)),
        });
        for _ in 0..35 {
            app.update();
        }
        let post_evade = player_translation(&mut app);
        assert!(
            post_evade.z >= 1.45,
            "evade must not penetrate Forgotten Ruins central plinth (got z={})",
            post_evade.z
        );
        assert!(
            app.world()
                .resource::<NavWorld>()
                .grid()
                .is_world_point_clear(PlanarPoint::new(post_evade.x, post_evade.z))
        );

        // Open Inventory blocks [E] interaction at Ruins Shrine (-6.0, 11.5).
        teleport_player(&mut app, Vec3::new(-6.0, 0.0, 11.5));
        app.world_mut()
            .resource_mut::<InventoryPanelState>()
            .is_open = true;
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyE);
        app.update();
        assert!(
            app.world()
                .resource::<CampaignRuntime>()
                .state
                .active_checkpoint
                != Some(checkpoint_id("chk.ruins_shrine"))
        );

        // Combat against Ruins Outpost enemy works cleanly in secondary zone.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.world_mut()
            .resource_mut::<InventoryPanelState>()
            .is_open = false;
        app.update();

        let west_stalker = enemy_by_spawn_id(&mut app, "spawn.ruins_stalker_west");
        let hp_before = entity_health(&app, west_stalker);
        teleport_enemy(&mut app, west_stalker, Vec3::new(-5.0, 0.0, 1.5));
        teleport_player(&mut app, Vec3::new(-5.0, 0.0, 3.0));
        app.world_mut().write_message(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: Some(PlanarPoint::new(-5.0, 1.5)),
        });
        for _ in 0..25 {
            app.update();
        }
        assert!(entity_health(&app, west_stalker) < hp_before);
    }
}
