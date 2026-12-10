//! Phase 6 connected multi-zone campaign runtime, transitions, checkpoints, death recovery, and HUD.

use std::collections::BTreeSet;
use std::path::Path;

use arpg_content::{load_content_directory, validate_bundle};
use arpg_domain::campaign::{
    CampaignCatalog, CampaignError, CampaignEvent, CampaignRuntimeState, ObjectiveStatus,
    ZoneDefinition,
};
use arpg_domain::ids::{CheckpointId, EncounterId, TransitionId, ZoneId};
use arpg_domain::movement::PlanarMovementState;
use arpg_domain::navigation::PlanarPoint;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::plugins::GameplaySet;
use crate::plugins::camera::{
    CameraConfig, CameraFollowConfig, CameraTarget, MainCamera, clamp_camera_target_to_zone,
    compute_camera_transform,
};
use crate::plugins::combat::{
    ActionAnticipationState, AreaBurstCueState, AttackCueState, CombatTargetSelection,
    CombatantDead, CombatantHealth, DeathPresentationState, Enemy, EvadeCueState,
    GameCombatCatalog, HitFlashState,
};
use crate::plugins::enemy::{EnemyDropMeta, EnemyEncounterMember, spawn_enemies_for_zone};
use crate::plugins::input::{GroundSelection, handle_ground_click};
use crate::plugins::inventory_ui::UiBlockerNode;
use crate::plugins::items::{
    PlayerEffectiveStats, PlayerPickupApproach, WorldPickup, process_save_load_requests,
};
use crate::plugins::player::{
    Player, PlayerActionState, PlayerMovementState, resolve_player_combat,
};
use crate::plugins::progression::{
    PaidEnemyXpLedger, PlayerLevelUpMessage, PlayerProgression, award_xp_on_enemy_death,
};
use crate::plugins::world::{
    CheckpointVisualMarker, NavWorld, TransitionVisualMarker, ZoneScopedEntity,
    spawn_zone_environment,
};
use crate::states::AppState;

/// Authoritative Phase 6 campaign catalog loaded from `assets/data` when available.
///
/// Any parse or validation failure inside a present `assets/data` folder is preserved
/// explicitly in [`Self::load_error`] so broken authored campaigns are never masked silently.
#[derive(Resource, Debug, Clone)]
pub struct GameCampaignCatalog {
    /// Validated campaign topology, zones, encounters, checkpoints, and objective DAG.
    pub catalog: CampaignCatalog,
    /// Non-`None` when required authored campaign/zone/objective content is missing or invalid.
    pub load_error: Option<String>,
}

impl Default for GameCampaignCatalog {
    fn default() -> Self {
        Self::load_or_report()
    }
}

impl GameCampaignCatalog {
    /// Returns true only when all required authored campaign content loaded and validated.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.load_error.is_none()
    }

    /// Loads and validates campaign, zone, and objective definitions from `data_root`.
    pub fn load_from_directory(data_root: &Path) -> Result<CampaignCatalog, String> {
        let bundle = load_content_directory(data_root).map_err(|err| err.to_string())?;
        let issues = validate_bundle(&bundle);
        if !issues.is_empty() {
            let summary = issues
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("content validation issues: {summary}"));
        }

        if bundle.campaigns.len() != 1 {
            return Err(format!(
                "expected exactly one campaign manifest, found {}",
                bundle.campaigns.len()
            ));
        }
        let campaign_record = &bundle.campaigns[0];
        if bundle.zones.len() != campaign_record.data.zones.len() {
            return Err(format!(
                "campaign lists {} zones but {} zone definition files were loaded",
                campaign_record.data.zones.len(),
                bundle.zones.len()
            ));
        }

        let mut zone_defs = Vec::with_capacity(campaign_record.data.zones.len());
        for zone_id in &campaign_record.data.zones {
            let Some(zone_rec) = bundle.zones.iter().find(|z| &z.data.id == zone_id) else {
                return Err(format!("campaign references missing zone '{zone_id}'"));
            };
            let Some(zone_def) = zone_rec.data.to_zone_definition() else {
                return Err(format!("zone '{zone_id}' is missing authored layout"));
            };
            zone_defs.push(zone_def);
        }

        let objective_defs = bundle
            .objectives
            .iter()
            .map(|r| r.data.to_domain())
            .collect();

        let domain = campaign_record
            .data
            .to_domain(zone_defs, objective_defs);
        CampaignCatalog::new(domain).map_err(|err| err.to_string())
    }

    /// Loads `assets/data` campaign definitions when present, preserving errors explicitly.
    #[must_use]
    pub fn load_or_report() -> Self {
        let candidates = [
            Path::new("assets/data"),
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")),
        ];
        for candidate in candidates {
            if candidate.is_dir() {
                return match Self::load_from_directory(candidate) {
                    Ok(catalog) => Self {
                        catalog,
                        load_error: None,
                    },
                    Err(err) => {
                        error!(
                            "Failed loading campaign catalog from '{}': {err}",
                            candidate.display()
                        );
                        Self {
                            catalog: CampaignCatalog::baseline_phase6(),
                            load_error: Some(err),
                        }
                    }
                };
            }
        }

        let err = "required assets/data campaign content directory was not found".to_owned();
        error!("{err}");
        Self {
            // Retained only as a structurally valid inert placeholder for resource construction.
            // All gameplay entry points must check is_valid() before consulting this catalog.
            catalog: CampaignCatalog::baseline_phase6(),
            load_error: Some(err),
        }
    }
}

/// Authoritative runtime campaign state tracking active zone, checkpoint, encounters, and objectives.
#[derive(Resource, Debug, Clone)]
pub struct CampaignRuntime {
    /// Pure-domain campaign progression, cleared encounters, checkpoints, and reward ledger.
    pub state: CampaignRuntimeState,
    /// Player-facing campaign status line displayed in the Campaign HUD.
    pub status_message: String,
}

impl FromWorld for CampaignRuntime {
    fn from_world(world: &mut World) -> Self {
        let catalog = &world.resource::<GameCampaignCatalog>().catalog;
        let state = CampaignRuntimeState::new(catalog);
        let zone_name = catalog
            .zone(&state.current_zone)
            .map_or_else(|| state.current_zone.as_str().to_owned(), |z| z.display_name.clone());
        Self {
            state,
            status_message: format!("Entered {zone_name}. Clear enemies or explore [E]."),
        }
    }
}

/// Request describing a deterministic zone swap or checkpoint reload to execute this frame.
#[derive(Debug, Clone, PartialEq)]
pub struct ZoneReloadPlan {
    /// Destination zone identifier to load.
    pub zone_id: ZoneId,
    /// Validated walkable world planar coordinate where the player spawns.
    pub position: PlanarPoint,
    /// Status message displayed in Campaign HUD after swap completes.
    pub status_message: String,
}

/// Queued single-frame zone swap / reload plan processed in [`GameplaySet::Combat`].
#[derive(Resource, Debug, Default, Clone)]
pub struct PendingZoneReload {
    /// Pending zone load request, consumed once executed.
    pub request: Option<ZoneReloadPlan>,
}

/// Explicit player interaction message (`[E]` or HUD button) for transitions and checkpoints.
#[derive(Message, Debug, Clone, Copy, Default)]
pub struct ZoneInteractRequest;

/// Explicit player death-recovery message (`[R]` or HUD Respawn button).
#[derive(Message, Debug, Clone, Copy, Default)]
pub struct RespawnAtCheckpointRequest;

/// Guard marker attached once to a defeated enemy after campaign kill tracking runs.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct CampaignKillProcessed;

/// Registers Phase 6 campaign state, interaction handling, zone swaps, death recovery, and HUD.
#[derive(Debug, Clone, Copy)]
pub struct CampaignPlugin {
    /// Spawns the top-right Campaign HUD overlay when `true`; `false` in headless tests.
    pub enable_ui: bool,
}

impl Default for CampaignPlugin {
    fn default() -> Self {
        Self { enable_ui: true }
    }
}

impl CampaignPlugin {
    /// Creates a headless-compatible [`CampaignPlugin`] without Bevy UI nodes.
    #[must_use]
    pub const fn headless() -> Self {
        Self { enable_ui: false }
    }
}

impl Plugin for CampaignPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameCampaignCatalog>()
            .init_resource::<CampaignRuntime>()
            .init_resource::<PendingZoneReload>()
            .add_message::<ZoneInteractRequest>()
            .add_message::<RespawnAtCheckpointRequest>()
            .add_systems(
                Update,
                (
                    track_campaign_encounters_and_locations
                        .after(resolve_player_combat)
                        .after(award_xp_on_enemy_death)
                        .before(process_campaign_interactions),
                    process_campaign_interactions
                        .after(crate::plugins::enemy::resolve_enemy_combat)
                        .before(process_save_load_requests),
                    execute_pending_zone_reload.after(process_save_load_requests),
                )
                    .in_set(GameplaySet::Combat),
            );

        if self.enable_ui {
            app.add_systems(OnEnter(AppState::InWorld), spawn_campaign_ui)
                .add_systems(
                    Update,
                    handle_campaign_ui_buttons
                        .in_set(GameplaySet::Input)
                        .before(handle_ground_click),
                )
                .add_systems(
                    Update,
                    (sync_campaign_ui, sync_zone_marker_visuals).in_set(GameplaySet::VisualSync),
                );
        }
    }
}

#[derive(SystemParam)]
struct CampaignTrackerParams<'w> {
    commands: Commands<'w, 'static>,
    campaign_catalog: Res<'w, GameCampaignCatalog>,
    campaign: ResMut<'w, CampaignRuntime>,
    paid_xp: Res<'w, PaidEnemyXpLedger>,
    level_ups: MessageWriter<'w, PlayerLevelUpMessage>,

fn award_campaign_xp_and_notify(
    granted_xp: u64,
    player_prog: &mut PlayerProgression,
    level_ups: &mut MessageWriter<PlayerLevelUpMessage>,
) {
    if granted_xp == 0 {
        return;
    }
    let Ok(gain) = player_prog.progression.award_xp(granted_xp) else {
        return;
    };
    if gain.levels_gained > 0 {
        level_ups.write(PlayerLevelUpMessage {
            previous_level: gain.previous_level,
            new_level: gain.new_level,
            levels_gained: gain.levels_gained,
            available_attribute_points: player_prog.progression.available_attribute_points(),
            available_passive_points: player_prog.progression.available_passive_points(),
        });
    }
}

fn track_campaign_encounters_and_locations(
    mut params: CampaignTrackerParams,
    mut player_query: Query<
        (&Transform, &CombatantHealth, &mut PlayerProgression),
        (With<Player>, Without<Enemy>),
    >,
    unprocessed_enemies: Query<
        (
            Entity,
            &CombatantHealth,
            &EnemyDropMeta,
            &EnemyEncounterMember,
        ),
        (With<Enemy>, Without<CampaignKillProcessed>, Without<Player>),
    >,
    all_enemies: Query<(&CombatantHealth, &EnemyEncounterMember), (With<Enemy>, Without<Player>)>,
) {
    if !params.campaign_catalog.is_valid() {
        return;
    }
    let Ok((player_tf, player_health, mut player_prog)) = player_query.single_mut() else {
        return;
    };

    let mut touched_encounters = BTreeSet::new();
    for (enemy_entity, enemy_hp, drop_meta, enc_member) in &unprocessed_enemies {
        if enemy_hp.health.is_dead() {
            params
                .commands
                .entity(enemy_entity)
                .insert(CampaignKillProcessed);
            let outcome = params.campaign.state.apply_event(
                &CampaignEvent::EnemySpawnDefeated(drop_meta.spawn_id.clone()),
                &params.campaign_catalog.catalog,
            );
            award_campaign_xp_and_notify(
                outcome.granted_xp,
                &mut player_prog,
                &mut params.level_ups,
            );
            touched_encounters.insert(enc_member.0.clone());
        }
    }

    for enc_id in touched_encounters {
        if params.campaign.state.cleared_encounters.contains(&enc_id) {
            continue;
        }
        let any_alive_in_enc = all_enemies
            .iter()
            .any(|(hp, member)| member.0 == enc_id && hp.health.is_alive());
        if !any_alive_in_enc {
            let outcome = params.campaign.state.apply_event(
                &CampaignEvent::EncounterCleared(enc_id.clone()),
                &params.campaign_catalog.catalog,
            );
            award_campaign_xp_and_notify(
                outcome.granted_xp,
                &mut player_prog,
                &mut params.level_ups,
            );
            if !outcome.completed_objectives.is_empty() {
                if let Some(done_id) = outcome.completed_objectives.last()
                    && let Some(obj_def) = params.campaign_catalog.catalog.objective(done_id)
                {
                    params.campaign.status_message =
                        format!("Objective complete: {}.", obj_def.display_name);
                }
            } else if let Some((_, enc_def)) = params.campaign_catalog.catalog.encounter(&enc_id) {
                params.campaign.status_message =
                    format!("Cleared encounter: {}.", enc_def.display_name);
            }
        }
    }

    // Reconcile durable per-spawn XP history with encounter completion. This covers a save/load
    // boundary between the final spawn's XP award and the campaign encounter-clear event.
    for zone in params.campaign_catalog.catalog.zones() {
        for encounter in &zone.encounters {
            if params.campaign.state.cleared_encounters.contains(&encounter.id) {
                continue;
            }
            let all_spawns_paid = encounter
                .spawns
                .iter()
                .all(|spawn| params.paid_xp.paid_spawn_ids.contains(&spawn.spawn_id));
            if all_spawns_paid {
                let outcome = params.campaign.state.apply_event(
                    &CampaignEvent::EncounterCleared(encounter.id.clone()),
                    &params.campaign_catalog.catalog,
                );
                award_campaign_xp_and_notify(
                    outcome.granted_xp,
                    &mut player_prog,
                    &mut params.level_ups,
                );
                if !outcome.completed_objectives.is_empty() {
                    if let Some(done_id) = outcome.completed_objectives.last()
                        && let Some(obj_def) = params.campaign_catalog.catalog.objective(done_id)
                    {
                        params.campaign.status_message =
                            format!("Objective complete: {}.", obj_def.display_name);
                    }
                } else if outcome.granted_xp > 0 {
                    params.campaign.status_message =
                        format!("Encounter cleared: {}.", encounter.display_name);
                }
            }
        }
    }

    if player_health.health.is_alive() {
        let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);
        let active_zone_id = params.campaign.state.current_zone.clone();
        if let Some(zone_def) = params.campaign_catalog.catalog.zone(&active_zone_id) {
            let triggered_locs: Vec<_> = zone_def
                .location_triggers
                .iter()
                .filter(|loc| player_pos.distance(loc.position) <= loc.trigger_radius)
                .map(|loc| (loc.id.clone(), loc.display_name.clone()))
                .collect();

            for (loc_id, loc_name) in triggered_locs {
                let outcome = params.campaign.state.apply_event(
                    &CampaignEvent::LocationReached(loc_id),
                    &params.campaign_catalog.catalog,
                );
                award_campaign_xp_and_notify(
                    outcome.granted_xp,
                    &mut player_prog,
                    &mut params.level_ups,
                );
                if let Some(done_id) = outcome.completed_objectives.last()
                    && let Some(obj_def) = params.campaign_catalog.catalog.objective(done_id)
                {
                    params.campaign.status_message = format!(
                        "Reached {loc_name}: completed '{}'.",
                        obj_def.display_name
                    );
                }
            }
        }
    }
}

#[derive(Debug, Clone)]
enum NearbyInteractable {
    Transition {
        id: TransitionId,
        display_name: String,
        unlocked: bool,
        required_objective_name: Option<String>,
        distance: f32,
    },
    Checkpoint {
        id: CheckpointId,
        display_name: String,
        is_active: bool,
        distance: f32,
    },
}

fn find_nearest_interactable(
    zone: &ZoneDefinition,
    player_pos: PlanarPoint,
    state: &CampaignRuntimeState,
    catalog: &CampaignCatalog,
) -> Option<NearbyInteractable> {
    let mut best: Option<NearbyInteractable> = None;
    let mut best_dist = f32::INFINITY;

    for tr in &zone.transitions {
        let dist = player_pos.distance(tr.position);
        if dist <= tr.interact_radius && dist < best_dist {
            best_dist = dist;
            let unlocked = state.is_transition_unlocked(tr);
            let req_name = tr
                .required_objective
                .as_ref()
                .and_then(|id| catalog.objective(id))
                .map(|o| o.display_name.clone());
            best = Some(NearbyInteractable::Transition {
                id: tr.id.clone(),
                display_name: tr.display_name.clone(),
                unlocked,
                required_objective_name: req_name,
                distance: dist,
            });
        }
    }

    for chk in &zone.checkpoints {
        let dist = player_pos.distance(chk.position);
        if dist <= chk.interact_radius && dist < best_dist {
            best_dist = dist;
            best = Some(NearbyInteractable::Checkpoint {
                id: chk.id.clone(),
                display_name: chk.display_name.clone(),
                is_active: state.active_checkpoint.as_ref() == Some(&chk.id),
                distance: dist,
            });
        }
    }

    best
}

#[derive(SystemParam)]
struct InteractionParams<'w, 's> {
    commands: Commands<'w, 'static>,
    interact_requests: MessageReader<'w, 's, ZoneInteractRequest>,
    respawn_requests: MessageReader<'w, 's, RespawnAtCheckpointRequest>,
    campaign_catalog: Res<'w, GameCampaignCatalog>,
    campaign: ResMut<'w, CampaignRuntime>,
    pending_reload: ResMut<'w, PendingZoneReload>,
    level_ups: MessageWriter<'w, PlayerLevelUpMessage>,
}

fn process_campaign_interactions(
    mut params: InteractionParams,
    world_pickups: Query<(), With<WorldPickup>>,
    mut player_query: Query<
        (
            Entity,
            &Transform,
            &mut CombatantHealth,
            &PlayerEffectiveStats,
            &mut PlayerProgression,
            &mut DeathPresentationState,
            &mut HitFlashState,
            &mut AttackCueState,
        ),
        With<Player>,
    >,
) {
    if !params.campaign_catalog.is_valid() {
        params.interact_requests.clear();
        params.respawn_requests.clear();
        params.campaign.status_message = "Campaign unavailable: authored content failed validation.".to_owned();
        return;
    }
    let Ok((
        player_entity,
        player_tf,
        mut player_health,
        effective_stats,
        mut player_prog,
        mut death_presentation,
        mut hit_flash,
        mut attack_cue,
    )) = player_query.single_mut()
    else {
        params.interact_requests.clear();
        params.respawn_requests.clear();
        return;
    };

    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);

    // 1. Handle explicit death recovery first when dead.
    let mut respawn_requested = false;
    for _ in params.respawn_requests.read() {
        respawn_requested = true;
    }

    if respawn_requested {
        if player_health.health.is_dead() {
            let recovery = params
                .campaign
                .state
                .compute_death_recovery(&params.campaign_catalog.catalog);
            let outcome = params.campaign.state.apply_event(
                &CampaignEvent::ZoneEntered(recovery.zone_id.clone()),
                &params.campaign_catalog.catalog,
            );
            award_campaign_xp_and_notify(
                outcome.granted_xp,
                &mut player_prog,
                &mut params.level_ups,
            );

            let _ = player_health
                .health
                .reconcile_max_health(effective_stats.breakdown.max_health);
            player_health.health.restore_full();
            params
                .commands
                .entity(player_entity)
                .remove::<CombatantDead>();
            *death_presentation = DeathPresentationState::default();
            *hit_flash = HitFlashState::default();
            *attack_cue = AttackCueState::default();

            let drop_notice = if world_pickups.is_empty() { String::new() } else { " Unclaimed ground drops were forfeited during recovery.".to_owned() };
            let label = recovery
                .checkpoint_id
                .as_ref()
                .and_then(|id| params.campaign_catalog.catalog.checkpoint(id))
                .map_or_else(
                    || "Ashen Courtyard".to_owned(),
                    |(_, chk)| chk.display_name.clone(),
                );
            params.pending_reload.request = Some(ZoneReloadPlan {
                zone_id: recovery.zone_id,
                position: recovery.position,
                status_message: format!("Recovered at {label}.{drop_notice}"),
            });
            params.interact_requests.clear();
            return;
        }
        params.campaign.status_message = "Respawn [R] is only available while dead.".to_owned();
    }

    // 2. Handle [E] proximity interactions when alive.
    let mut interact_requested = false;
    for _ in params.interact_requests.read() {
        interact_requested = true;
    }
    if !interact_requested {
        return;
    }

    if player_health.health.is_dead() {
        params.campaign.status_message = "You are defeated. Press [R] to Respawn.".to_owned();
        return;
    }

    let current_zone_id = params.campaign.state.current_zone.clone();
    let Some(zone_def) = params.campaign_catalog.catalog.zone(&current_zone_id) else {
        return;
    };

    let Some(nearest) = find_nearest_interactable(
        zone_def,
        player_pos,
        &params.campaign.state,
        &params.campaign_catalog.catalog,
    ) else {
        params.campaign.status_message =
            "Move closer to a gate or checkpoint brazier to interact [E].".to_owned();
        return;
    };

    match nearest {
        NearbyInteractable::Checkpoint {
            id, display_name, ..
        } => {
            match params
                .campaign
                .state
                .activate_checkpoint(&id, &params.campaign_catalog.catalog)
            {
                Ok(outcome) => {
                    award_campaign_xp_and_notify(
                        outcome.granted_xp,
                        &mut player_prog,
                        &mut params.level_ups,
                    );
                    params.campaign.status_message =
                        format!("Checkpoint bound: {display_name}.");
                }
                Err(err) => {
                    params.campaign.status_message = format!("Checkpoint error: {err}");
                }
            }
        }
        NearbyInteractable::Transition { id, .. } => {
            match params.campaign.state.try_use_transition(
                &id,
                player_pos,
                &params.campaign_catalog.catalog,
            ) {
                Ok((tr_def, outcome)) => {
                    award_campaign_xp_and_notify(
                        outcome.granted_xp,
                        &mut player_prog,
                        &mut params.level_ups,
                    );
                    let dest_name = params
                        .campaign_catalog
                        .catalog
                        .zone(&tr_def.destination_zone)
                        .map_or_else(
                            || tr_def.destination_zone.as_str().to_owned(),
                            |z| z.display_name.clone(),
                        );
                    let drop_notice = if world_pickups.is_empty() {
                        String::new()
                    } else {
                        " Unclaimed ground drops in the departing zone are forfeited.".to_owned()
                    };
                    params.pending_reload.request = Some(ZoneReloadPlan {
                        zone_id: tr_def.destination_zone,
                        position: tr_def.arrival_point,
                        status_message: format!("Travelled to {dest_name}.{drop_notice}"),
                    });
                }
                Err(CampaignError::TransitionLocked {
                    required_objective,
                    ..
                }) => {
                    let obj_label = params
                        .campaign_catalog
                        .catalog
                        .objective(&required_objective)
                        .map_or_else(
                            || required_objective.as_str().to_owned(),
                            |o| o.display_name.clone(),
                        );
                    params.campaign.status_message =
                        format!("Locked: complete '{obj_label}' first.");
                }
                Err(err) => {
                    params.campaign.status_message = format!("Cannot travel: {err}.");
                }
            }
        }
    }
}

#[derive(SystemParam)]
struct ZoneSwapCatalogParams<'w> {
    commands: Commands<'w, 'static>,
    pending_reload: ResMut<'w, PendingZoneReload>,
    campaign_catalog: Res<'w, GameCampaignCatalog>,
    campaign: ResMut<'w, CampaignRuntime>,
    combat_catalog: Res<'w, GameCombatCatalog>,
    paid_xp: Res<'w, PaidEnemyXpLedger>,
    nav_world: ResMut<'w, NavWorld>,
    meshes: Option<ResMut<'w, Assets<Mesh>>>,
    materials: Option<ResMut<'w, Assets<StandardMaterial>>>,
}

#[derive(SystemParam)]
struct ZoneSwapResetParams<'w> {
    combat_selection: ResMut<'w, CombatTargetSelection>,
    ground_selection: ResMut<'w, GroundSelection>,
    area_burst_cue: ResMut<'w, AreaBurstCueState>,
    evade_cue: ResMut<'w, EvadeCueState>,
    camera_config: Res<'w, CameraConfig>,
    follow_config: Res<'w, CameraFollowConfig>,
    camera_target: ResMut<'w, CameraTarget>,
}

fn execute_pending_zone_reload(
    mut cat: ZoneSwapCatalogParams,
    mut reset: ZoneSwapResetParams,
    zone_entities: Query<Entity, With<ZoneScopedEntity>>,
    mut player_query: Query<
        (
            &mut Transform,
            &mut PlayerMovementState,
            &mut PlayerActionState,
            &mut ActionAnticipationState,
            &mut PlayerPickupApproach,
        ),
        (With<Player>, Without<MainCamera>),
    >,
    mut camera_query: Query<&mut Transform, (With<MainCamera>, Without<Player>)>,
) {
    let Some(plan) = cat.pending_reload.request.take() else {
        return;
    };
    if !cat.campaign_catalog.is_valid() {
        cat.campaign.status_message = "Zone change rejected: authored campaign content is unavailable.".to_owned();
        return;
    }

    let Some(zone_def) = cat.campaign_catalog.catalog.zone(&plan.zone_id).cloned() else {
        cat.campaign.status_message =
            format!("Zone swap aborted: unknown zone '{}'.", plan.zone_id);
        return;
    };

    // Despawn all entities scoped to the previous zone instance.
    for entity in &zone_entities {
        cat.commands.entity(entity).despawn();
    }

    // Rebuild authoritative runtime navigation grid for the target zone.
    *cat.nav_world = NavWorld::from_zone(&zone_def);

    // Spawn new zone environment and uncleared/unpaid encounters.
    let mut meshes_res = cat.meshes.as_deref_mut();
    let mut materials_res = cat.materials.as_deref_mut();
    spawn_zone_environment(
        &mut cat.commands,
        &zone_def,
        &cat.campaign.state,
        meshes_res.as_mut().map(|m| &mut **m),
        materials_res.as_mut().map(|m| &mut **m),
    );
    spawn_enemies_for_zone(
        &mut cat.commands,
        &zone_def,
        &cat.campaign.state,
        &cat.paid_xp,
        &cat.combat_catalog,
        cat.nav_world.grid(),
        cat.nav_world.spawn_position(),
        meshes_res,
        materials_res,
    );

    // Place player at validated arrival/recovery point and clear stale combat/nav/evade state.
    if let Ok((
        mut player_tf,
        mut movement_state,
        mut action_state,
        mut anticipation,
        mut pickup_approach,
    )) = player_query.single_mut()
    {
        movement_state.state = PlanarMovementState::new(plan.position, 0.0);
        player_tf.translation = Vec3::new(plan.position.x, 0.0, plan.position.z);
        player_tf.rotation = Quat::from_rotation_y(0.0);
        action_state.runtime.reset_all();
        action_state.pending_active_resolution = false;
        action_state.active_evade = None;
        anticipation.active = false;
        anticipation.is_heavy = false;
        pickup_approach.target = None;
    }

    reset.combat_selection.selected_enemy = None;
    reset.ground_selection.last_world_position = None;
    reset.area_burst_cue.active = false;
    reset.area_burst_cue.remaining = 0.0;
    reset.evade_cue.active = false;
    reset.evade_cue.remaining = 0.0;

    // Snap camera target and camera transform immediately with zero drag lag.
    reset.camera_target.position = clamp_camera_target_to_zone(
        Vec3::new(plan.position.x, 0.0, plan.position.z),
        cat.nav_world.half_extent(),
        reset.follow_config.edge_margin,
        reset.follow_config.focus_y_offset,
    );
    for mut cam_tf in &mut camera_query {
        *cam_tf = compute_camera_transform(reset.camera_target.position, &reset.camera_config);
    }

    cat.campaign.status_message = plan.status_message;
}

// ---------------------------------------------------------------------------
// Minimal Phase 6 Campaign HUD (Top-Right Overlay, Non-Overlapping)
// ---------------------------------------------------------------------------

#[derive(Component, Debug)]
struct CampaignHudRoot;

#[derive(Component, Debug)]
struct CampaignZoneHeaderText;

#[derive(Component, Debug)]
struct CampaignObjectiveBodyText;

#[derive(Component, Debug)]
struct CampaignCheckpointText;

#[derive(Component, Debug)]
struct CampaignStatusLineText;

#[derive(Component, Debug)]
struct CampaignInteractButton;

#[derive(Component, Debug)]
struct CampaignInteractButtonText;

#[derive(Component, Debug)]
struct CampaignRespawnButton;

#[derive(Component, Debug)]
struct CampaignRespawnButtonText;

#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
enum CampaignUiAction {
    InteractNearby,
    RespawnAtCheckpoint,
}

fn spawn_campaign_ui(mut commands: Commands) {
    commands
        .spawn((
            CampaignHudRoot,
            UiBlockerNode,
            Interaction::None,
            Node {
                position_type: PositionType::Absolute,
                top: Val::Px(12.0),
                right: Val::Px(12.0),
                width: Val::Px(376.0),
                padding: UiRect::all(Val::Px(10.0)),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(6.0),
                border: UiRect::all(Val::Px(1.5)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.08, 0.09, 0.12, 0.92)),
            BorderColor::all(Color::srgb(0.36, 0.32, 0.24)),
        ))
        .with_children(|panel| {
            panel.spawn((
                CampaignZoneHeaderText,
                Text::new("ZONE: Ashen Courtyard"),
                TextFont::from_font_size(14.0),
                TextColor(Color::srgb(0.96, 0.82, 0.45)),
            ));
            panel.spawn((
                CampaignObjectiveBodyText,
                Text::new("Objective: Loading..."),
                TextFont::from_font_size(12.5),
                TextColor(Color::srgb(0.90, 0.90, 0.88)),
            ));
            panel.spawn((
                CampaignCheckpointText,
                Text::new("Checkpoint: Courtyard Brazier"),
                TextFont::from_font_size(12.0),
                TextColor(Color::srgb(0.76, 0.84, 0.92)),
            ));
            panel.spawn((
                CampaignStatusLineText,
                Text::new("Press [E] near gates or braziers."),
                TextFont::from_font_size(11.5),
                TextColor(Color::srgb(0.78, 0.76, 0.72)),
            ));

            panel
                .spawn((
                    Button,
                    CampaignInteractButton,
                    CampaignUiAction::InteractNearby,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(28.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        display: Display::None,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.16, 0.26, 0.28)),
                    BorderColor::all(Color::srgb(0.38, 0.68, 0.68)),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        CampaignInteractButtonText,
                        Text::new("[E] Interact"),
                        TextFont::from_font_size(12.5),
                        TextColor(Color::srgb(0.94, 0.96, 0.95)),
                    ));
                });

            panel
                .spawn((
                    Button,
                    CampaignRespawnButton,
                    CampaignUiAction::RespawnAtCheckpoint,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(30.0),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        display: Display::None,
                        border: UiRect::all(Val::Px(1.5)),
                        ..default()
                    },
                    BackgroundColor(Color::srgb(0.42, 0.15, 0.14)),
                    BorderColor::all(Color::srgb(0.86, 0.36, 0.30)),
                ))
                .with_children(|btn| {
                    btn.spawn((
                        CampaignRespawnButtonText,
                        Text::new("[R] Respawn at Checkpoint"),
                        TextFont::from_font_size(13.0),
                        TextColor(Color::srgb(0.98, 0.90, 0.86)),
                    ));
                });
        });
}

fn handle_campaign_ui_buttons(
    changed_buttons: Query<(&Interaction, &CampaignUiAction), Changed<Interaction>>,
    mut interact_writer: MessageWriter<ZoneInteractRequest>,
    mut respawn_writer: MessageWriter<RespawnAtCheckpointRequest>,
) {
    for (interaction, action) in &changed_buttons {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match *action {
            CampaignUiAction::InteractNearby => {
                interact_writer.write(ZoneInteractRequest);
            }
            CampaignUiAction::RespawnAtCheckpoint => {
                respawn_writer.write(RespawnAtCheckpointRequest);
            }
        }
    }
}

#[derive(SystemParam)]
struct CampaignUiSyncQueries<'w, 's> {
    zone_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<CampaignZoneHeaderText>,
            Without<CampaignObjectiveBodyText>,
            Without<CampaignCheckpointText>,
            Without<CampaignStatusLineText>,
            Without<CampaignInteractButtonText>,
            Without<CampaignRespawnButtonText>,
        ),
    >,
    objective_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<CampaignObjectiveBodyText>,
            Without<CampaignZoneHeaderText>,
            Without<CampaignCheckpointText>,
            Without<CampaignStatusLineText>,
            Without<CampaignInteractButtonText>,
            Without<CampaignRespawnButtonText>,
        ),
    >,
    checkpoint_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<CampaignCheckpointText>,
            Without<CampaignZoneHeaderText>,
            Without<CampaignObjectiveBodyText>,
            Without<CampaignStatusLineText>,
            Without<CampaignInteractButtonText>,
            Without<CampaignRespawnButtonText>,
        ),
    >,
    status_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<CampaignStatusLineText>,
            Without<CampaignZoneHeaderText>,
            Without<CampaignObjectiveBodyText>,
            Without<CampaignCheckpointText>,
            Without<CampaignInteractButtonText>,
            Without<CampaignRespawnButtonText>,
        ),
    >,
    interact_btn_node: Query<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (With<CampaignInteractButton>, Without<CampaignRespawnButton>),
    >,
    interact_btn_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<CampaignInteractButtonText>,
            Without<CampaignZoneHeaderText>,
            Without<CampaignObjectiveBodyText>,
            Without<CampaignCheckpointText>,
            Without<CampaignStatusLineText>,
            Without<CampaignRespawnButtonText>,
        ),
    >,
    respawn_btn_node: Query<
        'w,
        's,
        &'static mut Node,
        (With<CampaignRespawnButton>, Without<CampaignInteractButton>),
    >,
    respawn_btn_text: Query<
        'w,
        's,
        &'static mut Text,
        (
            With<CampaignRespawnButtonText>,
            Without<CampaignZoneHeaderText>,
            Without<CampaignObjectiveBodyText>,
            Without<CampaignCheckpointText>,
            Without<CampaignStatusLineText>,
            Without<CampaignInteractButtonText>,
        ),
    >,
}

fn sync_campaign_ui(
    campaign_catalog: Res<GameCampaignCatalog>,
    campaign: Res<CampaignRuntime>,
    player_query: Query<(&Transform, &CombatantHealth), With<Player>>,
    mut ui: CampaignUiSyncQueries,
) {
    let Ok((player_tf, player_health)) = player_query.single() else {
        return;
    };

    let current_zone = campaign_catalog
        .catalog
        .zone(&campaign.state.current_zone);
    let zone_title = current_zone.map_or_else(
        || campaign.state.current_zone.as_str().to_owned(),
        |z| z.display_name.clone(),
    );
    let visited_count = campaign.state.visited_zones.len();
    let total_zones = campaign_catalog.catalog.zones().count();

    for mut txt in &mut ui.zone_text {
        **txt = format!("ZONE: {zone_title} ({visited_count}/{total_zones})");
    }

    let completed_count = campaign.state.completed_objectives.len();
    let total_objectives = campaign_catalog.catalog.objectives_ordered().count();
    let objective_summary = if let Some(active_obj) = campaign_catalog
        .catalog
        .objectives_ordered()
        .find(|o| campaign.state.objective_status(&o.id) == ObjectiveStatus::Active)
    {
        format!(
            "Objective ({completed_count}/{total_objectives}): {}\n{}",
            active_obj.display_name, active_obj.description
        )
    } else if completed_count == total_objectives {
        format!("Campaign Complete ({completed_count}/{total_objectives}): Return or explore.")
    } else {
        format!("Objectives: {completed_count}/{total_objectives} completed")
    };
    for mut txt in &mut ui.objective_text {
        **txt = objective_summary.clone();
    }

    let checkpoint_label = campaign
        .state
        .active_checkpoint
        .as_ref()
        .and_then(|chk_id| campaign_catalog.catalog.checkpoint(chk_id))
        .map_or_else(
            || "None (Start Entry)".to_owned(),
            |(z, chk)| format!("{} ({})", chk.display_name, z.display_name),
        );
    for mut txt in &mut ui.checkpoint_text {
        **txt = format!("Checkpoint: {checkpoint_label}");
    }

    let status_line = if let Some(err) = &campaign_catalog.load_error {
        format!("Content Warning: {err}")
    } else {
        campaign.status_message.clone()
    };
    for mut txt in &mut ui.status_text {
        **txt = status_line.clone();
    }

    let player_dead = player_health.health.is_dead();
    for mut node in &mut ui.respawn_btn_node {
        node.display = if player_dead {
            Display::Flex
        } else {
            Display::None
        };
    }
    for mut txt in &mut ui.respawn_btn_text {
        **txt = format!("[R] Respawn at {checkpoint_label}");
    }

    let player_pos = PlanarPoint::new(player_tf.translation.x, player_tf.translation.z);
    let nearby = (!player_dead)
        .then_some(current_zone)
        .flatten()
        .and_then(|zone| {
            find_nearest_interactable(
                zone,
                player_pos,
                &campaign.state,
                &campaign_catalog.catalog,
            )
        });

    for (mut node, mut bg) in &mut ui.interact_btn_node {
        match &nearby {
            Some(NearbyInteractable::Transition { unlocked, .. }) => {
                node.display = Display::Flex;
                *bg = if *unlocked {
                    BackgroundColor(Color::srgb(0.14, 0.30, 0.32))
                } else {
                    BackgroundColor(Color::srgb(0.30, 0.16, 0.12))
                };
            }
            Some(NearbyInteractable::Checkpoint { .. }) => {
                node.display = Display::Flex;
                *bg = BackgroundColor(Color::srgb(0.28, 0.24, 0.12));
            }
            None => {
                node.display = Display::None;
            }
        }
    }

    if let Some(interactable) = nearby {
        let label = match interactable {
            NearbyInteractable::Transition {
                display_name,
                unlocked,
                required_objective_name,
                ..
            } => {
                if unlocked {
                    format!("[E] Enter {display_name}")
                } else {
                    let req = required_objective_name.unwrap_or_else(|| "Objective".to_owned());
                    format!("[E] {display_name} (Locked: {req})")
                }
            }
            NearbyInteractable::Checkpoint {
                display_name,
                is_active,
                ..
            } => {
                if is_active {
                    format!("[E] {display_name} (Active)")
                } else {
                    format!("[E] Bind Checkpoint: {display_name}")
                }
            }
        };
        for mut txt in &mut ui.interact_btn_text {
            **txt = label.clone();
        }
    }
}

fn sync_zone_marker_visuals(
    campaign_catalog: Res<GameCampaignCatalog>,
    campaign: Res<CampaignRuntime>,
    mut materials: Option<ResMut<Assets<StandardMaterial>>>,
    transitions: Query<
        (&TransitionVisualMarker, &MeshMaterial3d<StandardMaterial>),
        Without<CheckpointVisualMarker>,
    >,
    checkpoints: Query<
        (&CheckpointVisualMarker, &MeshMaterial3d<StandardMaterial>),
        Without<TransitionVisualMarker>,
    >,
) {
    if !campaign.is_changed() {
        return;
    }
    let Some(materials) = materials.as_deref_mut() else {
        return;
    };
    let Some(zone_def) = campaign_catalog
        .catalog
        .zone(&campaign.state.current_zone)
    else {
        return;
    };

    for (marker, mat_handle) in &transitions {
        if let Some(tr) = zone_def.transitions.iter().find(|t| t.id == marker.0)
            && let Some(mat) = materials.get_mut(&mat_handle.0)
        {
            if campaign.state.is_transition_unlocked(tr) {
                mat.base_color = Color::srgb(0.18, 0.78, 0.72);
                mat.emissive = LinearRgba::rgb(0.25, 1.35, 1.25);
            } else {
                mat.base_color = Color::srgb(0.62, 0.22, 0.14);
                mat.emissive = LinearRgba::rgb(0.85, 0.20, 0.10);
            }
        }
    }

    for (marker, mat_handle) in &checkpoints {
        if let Some(mat) = materials.get_mut(&mat_handle.0) {
            if campaign.state.active_checkpoint.as_ref() == Some(&marker.0) {
                mat.base_color = Color::srgb(0.95, 0.72, 0.16);
                mat.emissive = LinearRgba::rgb(1.45, 0.92, 0.18);
            } else {
                mat.base_color = Color::srgb(0.32, 0.34, 0.40);
                mat.emissive = LinearRgba::rgb(0.12, 0.14, 0.18);
            }
        }
    }
}
