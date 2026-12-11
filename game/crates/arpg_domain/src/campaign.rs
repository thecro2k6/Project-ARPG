//! Pure Rust multi-zone campaign topology, encounter lifecycle, checkpoints, and objective DAG.
//!
//! This module contains zero Bevy dependencies so all zone reachability, objective DAG
//! invariants, idempotent rewards, and death-recovery calculations can be tested cleanly.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{
    CampaignId, CheckpointId, EncounterId, EnemyArchetypeId, EnemySpawnId, LocationTriggerId,
    ObjectiveId, RewardId, TransitionId, ZoneId,
};
use crate::navigation::{
    NavError, NavGrid2d, NavGridConfig, ObstacleFootprint, PathResult, PlanarPoint,
};

/// Maximum player planar distance to activate a nearby zone transition or checkpoint.
pub const DEFAULT_INTERACT_RADIUS: f32 = 2.6;

/// Lifecycle state of a named authored enemy encounter inside a zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum EncounterStatus {
    /// Encounter has not been spawned or engaged yet.
    NotActivated,
    /// Encounter has at least one living spawn currently active in the zone.
    Active,
    /// All spawns in this encounter were defeated in the current clear.
    Completed,
    /// Encounter is permanently recorded in `cleared_encounters` and will not re-spawn.
    PermanentlyCleared,
}

/// Lifecycle state of a data-driven campaign objective.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ObjectiveStatus {
    /// Prerequisites have not yet been satisfied.
    NotStarted,
    /// Currently tracked and eligible to complete when its requirement triggers.
    Active,
    /// Completed and recorded persistently.
    Completed,
}

/// Authored interactive transition connecting one zone to another.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneTransitionDef {
    /// Stable transition identifier (`tr.<name>`).
    pub id: TransitionId,
    /// Player-facing label shown in proximity prompt and HUD.
    pub display_name: String,
    /// Walkable planar world coordinate inside the source zone.
    pub position: PlanarPoint,
    /// Planar distance within which `[E]` interaction can trigger this transition.
    pub interact_radius: f32,
    /// Destination zone identifier (`zone.<name>`).
    pub destination_zone: ZoneId,
    /// Walkable planar arrival position inside `destination_zone`.
    pub arrival_point: PlanarPoint,
    /// Optional objective that must be [`ObjectiveStatus::Completed`] before use.
    pub required_objective: Option<ObjectiveId>,
}

/// Authored walkable checkpoint within a zone for death recovery persistence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CheckpointDef {
    /// Stable checkpoint identifier (`chk.<name>`).
    pub id: CheckpointId,
    /// Player-facing checkpoint name.
    pub display_name: String,
    /// Walkable planar coordinate inside the owning zone.
    pub position: PlanarPoint,
    /// Planar distance within which `[E]` activates this checkpoint.
    pub interact_radius: f32,
}

/// Authored walkable landmark trigger that can satisfy `ReachLocation` objectives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocationTriggerDef {
    /// Stable location trigger identifier (`loc.<name>`).
    pub id: LocationTriggerId,
    /// Player-facing landmark name.
    pub display_name: String,
    /// Walkable planar coordinate inside the owning zone.
    pub position: PlanarPoint,
    /// Planar distance within which the trigger fires.
    pub trigger_radius: f32,
}

/// Authored enemy spawn slot inside an encounter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncounterSpawnDef {
    /// Stable enemy spawn identifier (`spawn.<name>`).
    pub spawn_id: EnemySpawnId,
    /// Enemy archetype identifier (`enemy.<name>`).
    pub archetype_id: EnemyArchetypeId,
    /// Walkable planar spawn position inside the owning zone.
    pub position: PlanarPoint,
}

/// Named authored encounter within a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncounterDef {
    /// Stable encounter identifier (`enc.<name>`).
    pub id: EncounterId,
    /// Player-facing encounter name.
    pub display_name: String,
    /// Non-empty authored enemy spawns belonging to this encounter.
    pub spawns: Vec<EncounterSpawnDef>,
    /// Optional idempotent milestone reward identifier claimed when clearing this encounter.
    pub reward_id: Option<RewardId>,
    /// Optional bonus XP granted once when `reward_id` is claimed.
    pub reward_xp: u32,
}

/// Authored pure-domain zone geometry, navigation config, transitions, checkpoints, and encounters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDefinition {
    /// Stable zone identifier (`zone.<name>`).
    pub id: ZoneId,
    /// Player-facing zone name.
    pub display_name: String,
    /// Half-extent of the square ground plane in metres (`> 0.0`).
    pub half_extent: f32,
    /// Navigation grid cell size in metres (`> 0.0`).
    pub cell_size: f32,
    /// Navigating agent collision radius in metres (`>= 0.0`).
    pub agent_radius: f32,
    /// Maximum obstacle-click clamp radius in metres (`>= 0.0`).
    pub max_click_clamp_radius: f32,
    /// Default walkable planar entry coordinate for initial spawn / fallback entry.
    pub default_entry: PlanarPoint,
    /// Static circular/AABB obstacle footprints inside this zone.
    pub obstacles: Vec<ObstacleFootprint>,
    /// Authored interactive transitions exiting this zone.
    pub transitions: Vec<ZoneTransitionDef>,
    /// Authored checkpoints inside this zone.
    pub checkpoints: Vec<CheckpointDef>,
    /// Authored landmark triggers inside this zone.
    pub location_triggers: Vec<LocationTriggerDef>,
    /// Authored enemy encounters inside this zone.
    pub encounters: Vec<EncounterDef>,
}

impl ZoneDefinition {
    /// Builds and validates the pure-domain [`NavGrid2d`] for this zone.
    pub fn build_nav_grid(&self) -> Result<NavGrid2d, NavError> {
        let cfg = NavGridConfig::square_centered(
            self.half_extent,
            self.cell_size,
            self.agent_radius,
            self.max_click_clamp_radius,
        )?;
        NavGrid2d::new(cfg, self.obstacles.clone())
    }
}

/// Concrete gameplay condition required to complete an [`ObjectiveDefinition`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectiveRequirement {
    /// Complete when all spawns of the named encounter are cleared.
    ClearEncounter(EncounterId),
    /// Complete when the specified enemy spawn is defeated.
    DefeatEnemySpawn(EnemySpawnId),
    /// Complete upon entering the specified zone.
    EnterZone(ZoneId),
    /// Complete upon stepping inside the specified location trigger radius.
    ReachLocation(LocationTriggerId),
    /// Complete upon activating the specified checkpoint.
    ActivateCheckpoint(CheckpointId),
}

/// Optional idempotent reward granted strictly once when an objective completes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveReward {
    /// Globally unique idempotent reward identifier (`rew.<name>`).
    pub reward_id: RewardId,
    /// Experience points awarded on first completion.
    pub xp: u64,
}

/// Data-driven campaign objective node in an acyclic prerequisite DAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveDefinition {
    /// Stable objective identifier (`obj.<name>`).
    pub id: ObjectiveId,
    /// Concise objective title displayed in the Campaign HUD.
    pub display_name: String,
    /// Player-facing instruction text.
    pub description: String,
    /// Prerequisite objectives that must be completed before this objective activates.
    pub prerequisites: Vec<ObjectiveId>,
    /// Gameplay event condition that marks this active objective complete.
    pub requirement: ObjectiveRequirement,
    /// Optional idempotent milestone reward granted once on completion.
    pub reward: Option<ObjectiveReward>,
}

/// Top-level authored campaign manifest linking zones and objectives.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CampaignDefinition {
    /// Stable campaign identifier (`campaign.<name>`).
    pub id: CampaignId,
    /// Human-readable campaign title.
    pub display_name: String,
    /// Zone loaded at the start of a new game.
    pub starting_zone: ZoneId,
    /// Optional initial checkpoint active at the start of a new game (must live in `starting_zone`).
    pub starting_checkpoint: Option<CheckpointId>,
    /// All handcrafted zones belonging to this campaign.
    pub zones: Vec<ZoneDefinition>,
    /// All campaign objectives forming a DAG.
    pub objectives: Vec<ObjectiveDefinition>,
}

/// Validation or runtime errors produced by campaign topology, objectives, or checkpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignError {
    /// Campaign definition failed structural validation.
    InvalidCampaign(String),
    /// Navigation grid construction failed inside a zone.
    ZoneNavigation {
        /// Offending zone identifier.
        zone_id: ZoneId,
        /// Underlying navigation error text.
        reason: String,
    },
    /// Duplicate zone, transition, checkpoint, location, encounter, spawn, objective, or reward ID.
    DuplicateId {
        /// Kind of entity (`"zone"`, `"transition"`, `"checkpoint"`, etc.).
        kind: &'static str,
        /// Duplicated identifier string.
        id: String,
    },
    /// Referenced zone does not exist in the catalog.
    UnknownZone(ZoneId),
    /// Referenced transition does not exist in the catalog or active zone.
    UnknownTransition(TransitionId),
    /// Referenced checkpoint does not exist in the catalog or active zone.
    UnknownCheckpoint(CheckpointId),
    /// Referenced location trigger does not exist in the catalog.
    UnknownLocation(LocationTriggerId),
    /// Referenced encounter does not exist in the catalog.
    UnknownEncounter(EncounterId),
    /// Referenced enemy spawn does not exist in the catalog.
    UnknownEnemySpawn(EnemySpawnId),
    /// Referenced reward does not exist in the catalog.
    UnknownReward(RewardId),
    /// Referenced objective does not exist in the catalog.
    UnknownObjective(ObjectiveId),
    /// A coordinate inside a zone was non-finite, unwalkable, or disconnected from zone entry.
    UnwalkablePoint {
        /// Zone containing the invalid coordinate.
        zone_id: ZoneId,
        /// Diagnostic description.
        detail: String,
    },
    /// A zone cannot be reached via transitions starting from `starting_zone`.
    UnreachableZone(ZoneId),
    /// Objective prerequisite graph contains a cycle or invalid prerequisite reference.
    InvalidObjectiveDag(String),
    /// Transition is still locked by an incomplete required objective.
    TransitionLocked {
        /// Transition identifier.
        transition_id: TransitionId,
        /// Required objective identifier.
        required_objective: ObjectiveId,
    },
    /// Player attempted to interact with a transition or checkpoint outside `interact_radius`.
    OutOfRange(String),
    /// Persisted campaign state violated consistency invariants.
    InconsistentSaveState(String),
}

impl fmt::Display for CampaignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCampaign(msg) => write!(f, "invalid campaign definition: {msg}"),
            Self::ZoneNavigation { zone_id, reason } => {
                write!(f, "zone '{zone_id}' navigation error: {reason}")
            }
            Self::DuplicateId { kind, id } => write!(f, "duplicate {kind} ID '{id}'"),
            Self::UnknownZone(id) => write!(f, "unknown zone '{id}'"),
            Self::UnknownTransition(id) => write!(f, "unknown transition '{id}'"),
            Self::UnknownCheckpoint(id) => write!(f, "unknown checkpoint '{id}'"),
            Self::UnknownLocation(id) => write!(f, "unknown location trigger '{id}'"),
            Self::UnknownEncounter(id) => write!(f, "unknown encounter '{id}'"),
            Self::UnknownEnemySpawn(id) => write!(f, "unknown enemy spawn '{id}'"),
            Self::UnknownReward(id) => write!(f, "unknown reward '{id}'"),
            Self::UnknownObjective(id) => write!(f, "unknown objective '{id}'"),
            Self::UnwalkablePoint { zone_id, detail } => {
                write!(f, "zone '{zone_id}' unwalkable point: {detail}")
            }
            Self::UnreachableZone(id) => {
                write!(f, "zone '{id}' is unreachable from starting zone")
            }
            Self::InvalidObjectiveDag(msg) => write!(f, "invalid objective DAG: {msg}"),
            Self::TransitionLocked {
                transition_id,
                required_objective,
            } => write!(
                f,
                "transition '{transition_id}' requires objective '{required_objective}'"
            ),
            Self::OutOfRange(msg) => write!(f, "{msg}"),
            Self::InconsistentSaveState(msg) => {
                write!(f, "inconsistent campaign save state: {msg}")
            }
        }
    }
}

impl std::error::Error for CampaignError {}

/// Validated multi-zone campaign catalog with prebuilt per-zone navigation grids.
#[derive(Debug, Clone)]
pub struct CampaignCatalog {
    definition: CampaignDefinition,
    zones_by_id: BTreeMap<ZoneId, ZoneDefinition>,
    nav_grids: BTreeMap<ZoneId, NavGrid2d>,
    objectives_by_id: BTreeMap<ObjectiveId, ObjectiveDefinition>,
    objective_order: Vec<ObjectiveId>,
    checkpoint_zone: BTreeMap<CheckpointId, ZoneId>,
    encounter_zone: BTreeMap<EncounterId, ZoneId>,
    spawn_encounter: BTreeMap<EnemySpawnId, EncounterId>,
    location_zone: BTreeMap<LocationTriggerId, ZoneId>,
    reward_ids: BTreeSet<RewardId>,
}

impl Default for CampaignCatalog {
    fn default() -> Self {
        Self::baseline_phase6()
    }
}

impl CampaignCatalog {
    /// Validates a [`CampaignDefinition`] completely and constructs a [`CampaignCatalog`].
    pub fn new(definition: CampaignDefinition) -> Result<Self, CampaignError> {
        if definition.display_name.trim().is_empty() {
            return Err(CampaignError::InvalidCampaign(
                "campaign display_name cannot be empty".to_owned(),
            ));
        }
        if definition.zones.is_empty() {
            return Err(CampaignError::InvalidCampaign(
                "campaign must define at least one zone".to_owned(),
            ));
        }

        let mut zones_by_id = BTreeMap::new();
        let mut nav_grids = BTreeMap::new();
        let mut seen_transitions = BTreeSet::new();
        let mut checkpoint_zone = BTreeMap::new();
        let mut encounter_zone = BTreeMap::new();
        let mut spawn_encounter = BTreeMap::new();
        let mut location_zone = BTreeMap::new();
        let mut reward_ids = BTreeSet::new();

        for zone in &definition.zones {
            if zone.display_name.trim().is_empty() {
                return Err(CampaignError::InvalidCampaign(format!(
                    "zone '{}' has empty display_name",
                    zone.id
                )));
            }
            if zones_by_id.contains_key(&zone.id) {
                return Err(CampaignError::DuplicateId {
                    kind: "zone",
                    id: zone.id.as_str().to_owned(),
                });
            }

            let grid = zone
                .build_nav_grid()
                .map_err(|err| CampaignError::ZoneNavigation {
                    zone_id: zone.id.clone(),
                    reason: err.to_string(),
                })?;

            if !grid.is_world_walkable(zone.default_entry) {
                return Err(CampaignError::UnwalkablePoint {
                    zone_id: zone.id.clone(),
                    detail: format!(
                        "default_entry ({:.2}, {:.2}) is not walkable",
                        zone.default_entry.x, zone.default_entry.z
                    ),
                });
            }

            for tr in &zone.transitions {
                if tr.display_name.trim().is_empty() {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "transition '{}' has empty display_name",
                        tr.id
                    )));
                }
                if !seen_transitions.insert(tr.id.clone()) {
                    return Err(CampaignError::DuplicateId {
                        kind: "transition",
                        id: tr.id.as_str().to_owned(),
                    });
                }
                if !tr.interact_radius.is_finite() || tr.interact_radius <= 0.0 {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "transition '{}' interact_radius must be finite and > 0",
                        tr.id
                    )));
                }
                if !grid.is_world_walkable(tr.position) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: zone.id.clone(),
                        detail: format!("transition '{}' position is not walkable", tr.id),
                    });
                }
                if !matches!(
                    grid.find_path(zone.default_entry, tr.position),
                    PathResult::Found(_)
                ) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: zone.id.clone(),
                        detail: format!(
                            "transition '{}' is not reachable from default_entry",
                            tr.id
                        ),
                    });
                }
            }

            for chk in &zone.checkpoints {
                if chk.display_name.trim().is_empty() {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "checkpoint '{}' has empty display_name",
                        chk.id
                    )));
                }
                if checkpoint_zone.contains_key(&chk.id) {
                    return Err(CampaignError::DuplicateId {
                        kind: "checkpoint",
                        id: chk.id.as_str().to_owned(),
                    });
                }
                if !chk.interact_radius.is_finite() || chk.interact_radius <= 0.0 {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "checkpoint '{}' interact_radius must be finite and > 0",
                        chk.id
                    )));
                }
                if !grid.is_world_walkable(chk.position) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: zone.id.clone(),
                        detail: format!("checkpoint '{}' position is not walkable", chk.id),
                    });
                }
                if !matches!(
                    grid.find_path(zone.default_entry, chk.position),
                    PathResult::Found(_)
                ) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: zone.id.clone(),
                        detail: format!(
                            "checkpoint '{}' is not reachable from default_entry",
                            chk.id
                        ),
                    });
                }
                checkpoint_zone.insert(chk.id.clone(), zone.id.clone());
            }

            for loc in &zone.location_triggers {
                if loc.display_name.trim().is_empty() {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "location trigger '{}' has empty display_name",
                        loc.id
                    )));
                }
                if location_zone.contains_key(&loc.id) {
                    return Err(CampaignError::DuplicateId {
                        kind: "location_trigger",
                        id: loc.id.as_str().to_owned(),
                    });
                }
                if !loc.trigger_radius.is_finite() || loc.trigger_radius <= 0.0 {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "location trigger '{}' trigger_radius must be finite and > 0",
                        loc.id
                    )));
                }
                if !grid.is_world_walkable(loc.position) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: zone.id.clone(),
                        detail: format!("location trigger '{}' position is not walkable", loc.id),
                    });
                }
                if !matches!(
                    grid.find_path(zone.default_entry, loc.position),
                    PathResult::Found(_)
                ) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: zone.id.clone(),
                        detail: format!(
                            "location trigger '{}' is not reachable from default_entry",
                            loc.id
                        ),
                    });
                }
                location_zone.insert(loc.id.clone(), zone.id.clone());
            }

            for enc in &zone.encounters {
                if enc.display_name.trim().is_empty() {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "encounter '{}' has empty display_name",
                        enc.id
                    )));
                }
                if encounter_zone.contains_key(&enc.id) {
                    return Err(CampaignError::DuplicateId {
                        kind: "encounter",
                        id: enc.id.as_str().to_owned(),
                    });
                }
                if enc.spawns.is_empty() {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "encounter '{}' must define at least one enemy spawn",
                        enc.id
                    )));
                }
                if let Some(rew_id) = &enc.reward_id
                    && !reward_ids.insert(rew_id.clone())
                {
                    return Err(CampaignError::DuplicateId {
                        kind: "reward",
                        id: rew_id.as_str().to_owned(),
                    });
                }
                for spawn in &enc.spawns {
                    if spawn_encounter.contains_key(&spawn.spawn_id) {
                        return Err(CampaignError::DuplicateId {
                            kind: "enemy_spawn",
                            id: spawn.spawn_id.as_str().to_owned(),
                        });
                    }
                    if !grid.is_world_walkable(spawn.position) {
                        return Err(CampaignError::UnwalkablePoint {
                            zone_id: zone.id.clone(),
                            detail: format!(
                                "enemy spawn '{}' position is not walkable",
                                spawn.spawn_id
                            ),
                        });
                    }
                    if !matches!(
                        grid.find_path(zone.default_entry, spawn.position),
                        PathResult::Found(_)
                    ) {
                        return Err(CampaignError::UnwalkablePoint {
                            zone_id: zone.id.clone(),
                            detail: format!(
                                "enemy spawn '{}' is not reachable from default_entry",
                                spawn.spawn_id
                            ),
                        });
                    }
                    spawn_encounter.insert(spawn.spawn_id.clone(), enc.id.clone());
                }
                encounter_zone.insert(enc.id.clone(), zone.id.clone());
            }

            zones_by_id.insert(zone.id.clone(), zone.clone());
            nav_grids.insert(zone.id.clone(), grid);
        }

        if !zones_by_id.contains_key(&definition.starting_zone) {
            return Err(CampaignError::UnknownZone(definition.starting_zone.clone()));
        }
        if let Some(start_chk) = &definition.starting_checkpoint {
            match checkpoint_zone.get(start_chk) {
                Some(owner) if owner == &definition.starting_zone => {}
                Some(_) => {
                    return Err(CampaignError::InvalidCampaign(format!(
                        "starting_checkpoint '{}' does not belong to starting_zone '{}'",
                        start_chk, definition.starting_zone
                    )));
                }
                None => return Err(CampaignError::UnknownCheckpoint(start_chk.clone())),
            }
        }

        // Validate objective definitions & rewards first.
        let mut objectives_by_id = BTreeMap::new();
        for obj in &definition.objectives {
            if obj.display_name.trim().is_empty() || obj.description.trim().is_empty() {
                return Err(CampaignError::InvalidObjectiveDag(format!(
                    "objective '{}' must have non-empty display_name and description",
                    obj.id
                )));
            }
            if objectives_by_id.contains_key(&obj.id) {
                return Err(CampaignError::DuplicateId {
                    kind: "objective",
                    id: obj.id.as_str().to_owned(),
                });
            }
            if let Some(reward) = &obj.reward
                && !reward_ids.insert(reward.reward_id.clone())
            {
                return Err(CampaignError::DuplicateId {
                    kind: "reward",
                    id: reward.reward_id.as_str().to_owned(),
                });
            }
            match &obj.requirement {
                ObjectiveRequirement::ClearEncounter(enc_id) => {
                    if !encounter_zone.contains_key(enc_id) {
                        return Err(CampaignError::UnknownEncounter(enc_id.clone()));
                    }
                }
                ObjectiveRequirement::DefeatEnemySpawn(spawn_id) => {
                    if !spawn_encounter.contains_key(spawn_id) {
                        return Err(CampaignError::UnknownEnemySpawn(spawn_id.clone()));
                    }
                }
                ObjectiveRequirement::EnterZone(zone_id) => {
                    if !zones_by_id.contains_key(zone_id) {
                        return Err(CampaignError::UnknownZone(zone_id.clone()));
                    }
                }
                ObjectiveRequirement::ReachLocation(loc_id) => {
                    if !location_zone.contains_key(loc_id) {
                        return Err(CampaignError::UnknownLocation(loc_id.clone()));
                    }
                }
                ObjectiveRequirement::ActivateCheckpoint(chk_id) => {
                    if !checkpoint_zone.contains_key(chk_id) {
                        return Err(CampaignError::UnknownCheckpoint(chk_id.clone()));
                    }
                }
            }
            objectives_by_id.insert(obj.id.clone(), obj.clone());
        }

        // Validate transition destinations, arrival walkability/reachability, and objective gates.
        for zone in &definition.zones {
            for tr in &zone.transitions {
                let Some(dest_zone) = zones_by_id.get(&tr.destination_zone) else {
                    return Err(CampaignError::UnknownZone(tr.destination_zone.clone()));
                };
                let Some(dest_grid) = nav_grids.get(&tr.destination_zone) else {
                    return Err(CampaignError::UnknownZone(tr.destination_zone.clone()));
                };
                if !dest_grid.is_world_walkable(tr.arrival_point) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: dest_zone.id.clone(),
                        detail: format!(
                            "arrival_point ({:.2}, {:.2}) from transition '{}' is not walkable",
                            tr.arrival_point.x, tr.arrival_point.z, tr.id
                        ),
                    });
                }
                if !matches!(
                    dest_grid.find_path(dest_zone.default_entry, tr.arrival_point),
                    PathResult::Found(_)
                ) {
                    return Err(CampaignError::UnwalkablePoint {
                        zone_id: dest_zone.id.clone(),
                        detail: format!(
                            "arrival_point from transition '{}' is disconnected from destination default_entry",
                            tr.id
                        ),
                    });
                }
                if let Some(req_obj) = &tr.required_objective
                    && !objectives_by_id.contains_key(req_obj)
                {
                    return Err(CampaignError::UnknownObjective(req_obj.clone()));
                }
            }
        }

        // Validate objective prerequisite DAG (no self-loop, no duplicate prereqs, no missing refs, acyclic).
        let mut indegree: BTreeMap<ObjectiveId, usize> = BTreeMap::new();
        let mut dependents: BTreeMap<ObjectiveId, Vec<ObjectiveId>> = BTreeMap::new();
        for obj in &definition.objectives {
            let mut seen_prereqs = BTreeSet::new();
            for prereq in &obj.prerequisites {
                if prereq == &obj.id {
                    return Err(CampaignError::InvalidObjectiveDag(format!(
                        "objective '{}' cannot depend on itself",
                        obj.id
                    )));
                }
                if !seen_prereqs.insert(prereq.clone()) {
                    return Err(CampaignError::InvalidObjectiveDag(format!(
                        "objective '{}' repeats prerequisite '{}'",
                        obj.id, prereq
                    )));
                }
                if !objectives_by_id.contains_key(prereq) {
                    return Err(CampaignError::UnknownObjective(prereq.clone()));
                }
                dependents
                    .entry(prereq.clone())
                    .or_default()
                    .push(obj.id.clone());
            }
            indegree.insert(obj.id.clone(), obj.prerequisites.len());
        }

        let mut ready: BTreeSet<ObjectiveId> = indegree
            .iter()
            .filter_map(|(id, deg)| (*deg == 0).then_some(id.clone()))
            .collect();
        let mut objective_order = Vec::with_capacity(objectives_by_id.len());
        while let Some(next_id) = ready.pop_first() {
            objective_order.push(next_id.clone());
            if let Some(children) = dependents.get(&next_id) {
                for child in children {
                    if let Some(deg) = indegree.get_mut(child) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(child.clone());
                        }
                    }
                }
            }
        }
        if objective_order.len() != objectives_by_id.len() {
            return Err(CampaignError::InvalidObjectiveDag(
                "cycle detected in objective prerequisites".to_owned(),
            ));
        }

        // Check structural reachability of every zone from starting_zone.
        let mut visited_graph = BTreeSet::from([definition.starting_zone.clone()]);
        let mut queue = VecDeque::from([definition.starting_zone.clone()]);
        while let Some(cur_id) = queue.pop_front() {
            if let Some(cur_zone) = zones_by_id.get(&cur_id) {
                for tr in &cur_zone.transitions {
                    if visited_graph.insert(tr.destination_zone.clone()) {
                        queue.push_back(tr.destination_zone.clone());
                    }
                }
            }
        }
        for zone_id in zones_by_id.keys() {
            if !visited_graph.contains(zone_id) {
                return Err(CampaignError::UnreachableZone(zone_id.clone()));
            }
        }

        // Progressive campaign solvability simulation: verify all objectives and zones are reachable
        // without deadlock from objective-gated transitions.
        let mut sim_zones = BTreeSet::from([definition.starting_zone.clone()]);
        let mut sim_completed = BTreeSet::new();
        loop {
            let mut progress = false;
            // Expand reachable zones using unlocked transitions.
            loop {
                let mut added_zone = false;
                let snapshot: Vec<ZoneId> = sim_zones.iter().cloned().collect();
                for z_id in snapshot {
                    if let Some(zone) = zones_by_id.get(&z_id) {
                        for tr in &zone.transitions {
                            let unlocked = tr
                                .required_objective
                                .as_ref()
                                .is_none_or(|req| sim_completed.contains(req));
                            if unlocked && sim_zones.insert(tr.destination_zone.clone()) {
                                added_zone = true;
                                progress = true;
                            }
                        }
                    }
                }
                if !added_zone {
                    break;
                }
            }

            // Complete any objectives whose prerequisites are satisfied and whose target lives in
            // an already-reachable zone.
            for obj_id in &objective_order {
                if sim_completed.contains(obj_id) {
                    continue;
                }
                let Some(obj) = objectives_by_id.get(obj_id) else {
                    continue;
                };
                if !obj.prerequisites.iter().all(|p| sim_completed.contains(p)) {
                    continue;
                }
                let target_zone = match &obj.requirement {
                    ObjectiveRequirement::ClearEncounter(enc_id) => encounter_zone.get(enc_id),
                    ObjectiveRequirement::DefeatEnemySpawn(spawn_id) => spawn_encounter
                        .get(spawn_id)
                        .and_then(|enc_id| encounter_zone.get(enc_id)),
                    ObjectiveRequirement::EnterZone(z_id) => Some(z_id),
                    ObjectiveRequirement::ReachLocation(loc_id) => location_zone.get(loc_id),
                    ObjectiveRequirement::ActivateCheckpoint(chk_id) => checkpoint_zone.get(chk_id),
                };
                if target_zone.is_some_and(|z| sim_zones.contains(z)) {
                    sim_completed.insert(obj_id.clone());
                    progress = true;
                }
            }

            if !progress {
                break;
            }
        }
        if sim_zones.len() != zones_by_id.len() || sim_completed.len() != objectives_by_id.len() {
            return Err(CampaignError::InvalidCampaign(
                "progression lock prevents reaching all zones or completing all objectives"
                    .to_owned(),
            ));
        }

        Ok(Self {
            definition,
            zones_by_id,
            nav_grids,
            objectives_by_id,
            objective_order,
            checkpoint_zone,
            encounter_zone,
            spawn_encounter,
            location_zone,
            reward_ids,
        })
    }

    /// Returns the authored built-in 3-zone Phase 6 campaign (`campaign.ashen_march`).
    #[must_use]
    pub fn baseline_phase6() -> Self {
        let courtyard_id = parse_zone("zone.phase0_test_ground");
        let ruins_id = parse_zone("zone.forgotten_ruins");
        let sanctum_id = parse_zone("zone.obsidian_sanctum");

        let stalker_arch = parse_enemy("enemy.ashen_stalker");
        let mauler_arch = parse_enemy("enemy.ashen_mauler");

        let obj_courtyard = parse_obj("obj.clear_courtyard");
        let obj_enter_ruins = parse_obj("obj.enter_ruins");
        let obj_break_ruins = parse_obj("obj.break_ruins_blockade");
        let obj_reclaim_sanctum = parse_obj("obj.reclaim_sanctum");

        let chk_courtyard = parse_chk("chk.courtyard_brazier");
        let chk_ruins = parse_chk("chk.ruins_shrine");
        let chk_sanctum = parse_chk("chk.sanctum_altar");

        let enc_courtyard = parse_enc("enc.courtyard_vanguard");
        let enc_ruins_outpost = parse_enc("enc.ruins_outpost");
        let enc_ruins_warden = parse_enc("enc.ruins_warden_pack");
        let enc_sanctum = parse_enc("enc.sanctum_guardians");

        let loc_reliquary = parse_loc("loc.sanctum_reliquary");

        let courtyard = ZoneDefinition {
            id: courtyard_id.clone(),
            display_name: "Ashen Courtyard".to_owned(),
            half_extent: 32.0,
            cell_size: 0.50,
            agent_radius: 0.45,
            max_click_clamp_radius: 4.0,
            default_entry: PlanarPoint::new(0.0, 3.5),
            obstacles: vec![
                ObstacleFootprint::Circle {
                    center: PlanarPoint::new(0.0, 0.0),
                    radius: 1.35,
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(-7.5, -7.5),
                    half_extents: PlanarPoint::new(0.55, 0.55),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(7.5, -7.5),
                    half_extents: PlanarPoint::new(0.55, 0.55),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(-7.5, 7.5),
                    half_extents: PlanarPoint::new(0.55, 0.55),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(7.5, 7.5),
                    half_extents: PlanarPoint::new(0.55, 0.55),
                },
            ],
            transitions: vec![ZoneTransitionDef {
                id: parse_tr("tr.courtyard_to_ruins"),
                display_name: "Ruins Gate".to_owned(),
                position: PlanarPoint::new(0.0, -14.0),
                interact_radius: DEFAULT_INTERACT_RADIUS,
                destination_zone: ruins_id.clone(),
                arrival_point: PlanarPoint::new(0.0, 14.0),
                required_objective: Some(obj_courtyard.clone()),
            }],
            checkpoints: vec![CheckpointDef {
                id: chk_courtyard.clone(),
                display_name: "Courtyard Brazier".to_owned(),
                position: PlanarPoint::new(0.0, 6.5),
                interact_radius: DEFAULT_INTERACT_RADIUS,
            }],
            location_triggers: Vec::new(),
            encounters: vec![EncounterDef {
                id: enc_courtyard.clone(),
                display_name: "Courtyard Vanguard".to_owned(),
                spawns: vec![
                    EncounterSpawnDef {
                        spawn_id: parse_spawn("spawn.courtyard_ashen_stalker"),
                        archetype_id: stalker_arch.clone(),
                        position: PlanarPoint::new(-4.0, -5.5),
                    },
                    EncounterSpawnDef {
                        spawn_id: parse_spawn("spawn.courtyard_ashen_mauler"),
                        archetype_id: mauler_arch.clone(),
                        position: PlanarPoint::new(2.5, -6.0),
                    },
                ],
                reward_id: Some(parse_rew("rew.courtyard_vanguard")),
                reward_xp: 25,
            }],
        };

        let ruins = ZoneDefinition {
            id: ruins_id.clone(),
            display_name: "Forgotten Ruins".to_owned(),
            half_extent: 34.0,
            cell_size: 0.50,
            agent_radius: 0.45,
            max_click_clamp_radius: 4.0,
            default_entry: PlanarPoint::new(0.0, 14.0),
            obstacles: vec![
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(-6.0, 5.0),
                    half_extents: PlanarPoint::new(1.2, 0.8),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(6.0, 5.0),
                    half_extents: PlanarPoint::new(1.2, 0.8),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(-6.5, -6.0),
                    half_extents: PlanarPoint::new(1.4, 0.8),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(6.5, -6.0),
                    half_extents: PlanarPoint::new(1.4, 0.8),
                },
                ObstacleFootprint::Circle {
                    center: PlanarPoint::new(0.0, 0.0),
                    radius: 1.1,
                },
            ],
            transitions: vec![
                ZoneTransitionDef {
                    id: parse_tr("tr.ruins_to_courtyard"),
                    display_name: "Return to Ashen Courtyard".to_owned(),
                    position: PlanarPoint::new(0.0, 17.0),
                    interact_radius: DEFAULT_INTERACT_RADIUS,
                    destination_zone: courtyard_id.clone(),
                    arrival_point: PlanarPoint::new(0.0, -11.0),
                    required_objective: None,
                },
                ZoneTransitionDef {
                    id: parse_tr("tr.ruins_to_sanctum"),
                    display_name: "Sanctum Stair".to_owned(),
                    position: PlanarPoint::new(0.0, -17.0),
                    interact_radius: DEFAULT_INTERACT_RADIUS,
                    destination_zone: sanctum_id.clone(),
                    arrival_point: PlanarPoint::new(0.0, 13.5),
                    required_objective: Some(obj_break_ruins.clone()),
                },
            ],
            checkpoints: vec![CheckpointDef {
                id: chk_ruins,
                display_name: "Ruins Shrine".to_owned(),
                position: PlanarPoint::new(-6.0, 11.5),
                interact_radius: DEFAULT_INTERACT_RADIUS,
            }],
            location_triggers: Vec::new(),
            encounters: vec![
                EncounterDef {
                    id: enc_ruins_outpost,
                    display_name: "Ruins Outpost".to_owned(),
                    spawns: vec![
                        EncounterSpawnDef {
                            spawn_id: parse_spawn("spawn.ruins_stalker_west"),
                            archetype_id: stalker_arch.clone(),
                            position: PlanarPoint::new(-5.0, 1.5),
                        },
                        EncounterSpawnDef {
                            spawn_id: parse_spawn("spawn.ruins_stalker_east"),
                            archetype_id: stalker_arch.clone(),
                            position: PlanarPoint::new(5.0, 1.5),
                        },
                    ],
                    reward_id: Some(parse_rew("rew.ruins_outpost")),
                    reward_xp: 35,
                },
                EncounterDef {
                    id: enc_ruins_warden.clone(),
                    display_name: "Gate Wardens".to_owned(),
                    spawns: vec![
                        EncounterSpawnDef {
                            spawn_id: parse_spawn("spawn.ruins_mauler_warden"),
                            archetype_id: mauler_arch.clone(),
                            position: PlanarPoint::new(0.0, -9.5),
                        },
                        EncounterSpawnDef {
                            spawn_id: parse_spawn("spawn.ruins_stalker_escort"),
                            archetype_id: stalker_arch.clone(),
                            position: PlanarPoint::new(-3.5, -10.5),
                        },
                    ],
                    reward_id: Some(parse_rew("rew.ruins_warden_pack")),
                    reward_xp: 45,
                },
            ],
        };

        let sanctum = ZoneDefinition {
            id: sanctum_id.clone(),
            display_name: "Obsidian Sanctum".to_owned(),
            half_extent: 28.0,
            cell_size: 0.50,
            agent_radius: 0.45,
            max_click_clamp_radius: 4.0,
            default_entry: PlanarPoint::new(0.0, 13.5),
            obstacles: vec![
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(-4.5, 2.0),
                    half_extents: PlanarPoint::new(0.75, 0.75),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(4.5, 2.0),
                    half_extents: PlanarPoint::new(0.75, 0.75),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(-4.5, -5.0),
                    half_extents: PlanarPoint::new(0.75, 0.75),
                },
                ObstacleFootprint::Aabb {
                    center: PlanarPoint::new(4.5, -5.0),
                    half_extents: PlanarPoint::new(0.75, 0.75),
                },
            ],
            transitions: vec![
                ZoneTransitionDef {
                    id: parse_tr("tr.sanctum_to_ruins"),
                    display_name: "Return to Forgotten Ruins".to_owned(),
                    position: PlanarPoint::new(0.0, 16.5),
                    interact_radius: DEFAULT_INTERACT_RADIUS,
                    destination_zone: ruins_id.clone(),
                    arrival_point: PlanarPoint::new(0.0, -14.0),
                    required_objective: None,
                },
                ZoneTransitionDef {
                    id: parse_tr("tr.sanctum_to_courtyard"),
                    display_name: "Sanctum Waystone (Ashen Courtyard)".to_owned(),
                    position: PlanarPoint::new(9.5, 11.5),
                    interact_radius: DEFAULT_INTERACT_RADIUS,
                    destination_zone: courtyard_id.clone(),
                    arrival_point: PlanarPoint::new(6.0, 4.5),
                    required_objective: Some(obj_reclaim_sanctum.clone()),
                },
            ],
            checkpoints: vec![CheckpointDef {
                id: chk_sanctum,
                display_name: "Sanctum Altar".to_owned(),
                position: PlanarPoint::new(-5.5, 10.5),
                interact_radius: DEFAULT_INTERACT_RADIUS,
            }],
            location_triggers: vec![LocationTriggerDef {
                id: loc_reliquary.clone(),
                display_name: "Obsidian Reliquary".to_owned(),
                position: PlanarPoint::new(0.0, -9.5),
                trigger_radius: 2.8,
            }],
            encounters: vec![EncounterDef {
                id: enc_sanctum.clone(),
                display_name: "Sanctum Keepers".to_owned(),
                spawns: vec![
                    EncounterSpawnDef {
                        spawn_id: parse_spawn("spawn.sanctum_mauler_keeper"),
                        archetype_id: mauler_arch,
                        position: PlanarPoint::new(1.5, -3.5),
                    },
                    EncounterSpawnDef {
                        spawn_id: parse_spawn("spawn.sanctum_stalker_acolyte"),
                        archetype_id: stalker_arch,
                        position: PlanarPoint::new(-2.0, -3.5),
                    },
                ],
                reward_id: Some(parse_rew("rew.sanctum_guardians")),
                reward_xp: 60,
            }],
        };

        let objectives = vec![
            ObjectiveDefinition {
                id: obj_courtyard.clone(),
                display_name: "Break the Courtyard Vanguard".to_owned(),
                description:
                    "Defeat the Ashen Stalker and Ashen Mauler guarding the Courtyard gate."
                        .to_owned(),
                prerequisites: Vec::new(),
                requirement: ObjectiveRequirement::ClearEncounter(enc_courtyard),
                reward: Some(ObjectiveReward {
                    reward_id: parse_rew("rew.courtyard_cleared"),
                    xp: 40,
                }),
            },
            ObjectiveDefinition {
                id: obj_enter_ruins.clone(),
                display_name: "Enter the Forgotten Ruins".to_owned(),
                description: "Unlock and step through the northern Ruins Gate [E].".to_owned(),
                prerequisites: vec![obj_courtyard],
                requirement: ObjectiveRequirement::EnterZone(ruins_id),
                reward: Some(ObjectiveReward {
                    reward_id: parse_rew("rew.ruins_scouted"),
                    xp: 30,
                }),
            },
            ObjectiveDefinition {
                id: obj_break_ruins.clone(),
                display_name: "Defeat the Ruins Wardens".to_owned(),
                description: "Clear the Gate Wardens pack blocking the Sanctum Stair.".to_owned(),
                prerequisites: vec![obj_enter_ruins],
                requirement: ObjectiveRequirement::ClearEncounter(enc_ruins_warden),
                reward: Some(ObjectiveReward {
                    reward_id: parse_rew("rew.ruins_blockade_broken"),
                    xp: 80,
                }),
            },
            ObjectiveDefinition {
                id: obj_reclaim_sanctum,
                display_name: "Reclaim the Obsidian Reliquary".to_owned(),
                description: "Enter the Obsidian Sanctum and reach the Obsidian Reliquary altar."
                    .to_owned(),
                prerequisites: vec![obj_break_ruins],
                requirement: ObjectiveRequirement::ReachLocation(loc_reliquary),
                reward: Some(ObjectiveReward {
                    reward_id: parse_rew("rew.sanctum_reclaimed"),
                    xp: 150,
                }),
            },
        ];

        let def = CampaignDefinition {
            id: parse_campaign("campaign.ashen_march"),
            display_name: "The Ashen March".to_owned(),
            starting_zone: courtyard_id,
            starting_checkpoint: Some(chk_courtyard),
            zones: vec![courtyard, ruins, sanctum],
            objectives,
        };

        match Self::new(def) {
            Ok(catalog) => catalog,
            Err(err) => panic!("built-in Phase 6 campaign catalog must be valid: {err}"),
        }
    }

    /// Returns the underlying campaign definition.
    #[must_use]
    pub const fn definition(&self) -> &CampaignDefinition {
        &self.definition
    }

    /// Returns the starting zone identifier.
    #[must_use]
    pub const fn starting_zone(&self) -> &ZoneId {
        &self.definition.starting_zone
    }

    /// Returns the initial checkpoint identifier, if authored.
    #[must_use]
    pub const fn starting_checkpoint(&self) -> Option<&CheckpointId> {
        self.definition.starting_checkpoint.as_ref()
    }

    /// Looks up a zone definition by ID.
    #[must_use]
    pub fn zone(&self, id: &ZoneId) -> Option<&ZoneDefinition> {
        self.zones_by_id.get(id)
    }

    /// Looks up a prebuilt navigation grid by zone ID.
    #[must_use]
    pub fn nav_grid(&self, id: &ZoneId) -> Option<&NavGrid2d> {
        self.nav_grids.get(id)
    }

    /// Iterates zones in deterministic authored order.
    pub fn zones(&self) -> impl Iterator<Item = &ZoneDefinition> {
        self.definition.zones.iter()
    }

    /// Looks up an objective definition by ID.
    #[must_use]
    pub fn objective(&self, id: &ObjectiveId) -> Option<&ObjectiveDefinition> {
        self.objectives_by_id.get(id)
    }

    /// Iterates objective definitions in deterministic topological order.
    pub fn objectives_ordered(&self) -> impl Iterator<Item = &ObjectiveDefinition> {
        self.objective_order
            .iter()
            .filter_map(|id| self.objectives_by_id.get(id))
    }

    /// Looks up which zone owns `checkpoint_id` and returns `(zone, checkpoint)`.
    #[must_use]
    pub fn checkpoint(&self, id: &CheckpointId) -> Option<(&ZoneDefinition, &CheckpointDef)> {
        let zone_id = self.checkpoint_zone.get(id)?;
        let zone = self.zones_by_id.get(zone_id)?;
        let chk = zone.checkpoints.iter().find(|c| &c.id == id)?;
        Some((zone, chk))
    }

    /// Looks up an encounter definition by ID.
    #[must_use]
    pub fn encounter(&self, id: &EncounterId) -> Option<(&ZoneDefinition, &EncounterDef)> {
        let zone_id = self.encounter_zone.get(id)?;
        let zone = self.zones_by_id.get(zone_id)?;
        let enc = zone.encounters.iter().find(|e| &e.id == id)?;
        Some((zone, enc))
    }

    /// Looks up which encounter owns `spawn_id`.
    #[must_use]
    pub fn encounter_for_spawn(&self, spawn_id: &EnemySpawnId) -> Option<&EncounterId> {
        self.spawn_encounter.get(spawn_id)
    }

    /// Returns the zone that owns a validated location trigger.
    #[must_use]
    pub fn zone_for_location_trigger(&self, trigger_id: &LocationTriggerId) -> Option<&ZoneId> {
        self.location_zone.get(trigger_id)
    }

    /// Returns whether `reward_id` exists in this campaign.
    #[must_use]
    pub fn has_reward(&self, reward_id: &RewardId) -> bool {
        self.reward_ids.contains(reward_id)
    }
}

/// Gameplay events fed into [`CampaignRuntimeState::apply_event`] to advance objectives and rewards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CampaignEvent {
    /// Player entered or respawned into `zone_id`.
    ZoneEntered(ZoneId),
    /// A specific enemy spawn slot was defeated.
    EnemySpawnDefeated(EnemySpawnId),
    /// All spawns in a named encounter were cleared.
    EncounterCleared(EncounterId),
    /// Player entered an authored landmark trigger radius.
    LocationReached(LocationTriggerId),
    /// Player activated an authored zone checkpoint.
    CheckpointActivated(CheckpointId),
}

/// Outcome returned by [`CampaignRuntimeState::apply_event`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CampaignEventOutcome {
    /// Objectives transitioned from `NotStarted` to `Active`.
    pub newly_activated_objectives: Vec<ObjectiveId>,
    /// Objectives transitioned from `Active` to `Completed`.
    pub completed_objectives: Vec<ObjectiveId>,
    /// Unique reward IDs claimed for the first time during this event.
    pub claimed_rewards: Vec<RewardId>,
    /// Total idempotent bonus XP earned from newly claimed encounter/objective rewards.
    pub granted_xp: u64,
}

/// Target zone and walkable coordinates resolved when recovering from player death.
#[derive(Debug, Clone, PartialEq)]
pub struct DeathRecoveryTarget {
    /// Destination zone where recovery places the player.
    pub zone_id: ZoneId,
    /// Active checkpoint ID used, if any.
    pub checkpoint_id: Option<CheckpointId>,
    /// Validated walkable planar coordinate in `zone_id`.
    pub position: PlanarPoint,
}

/// Persistent pure-domain runtime state for zones, checkpoints, encounters, rewards, and objectives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignRuntimeState {
    /// Zone currently occupied by the player.
    pub current_zone: ZoneId,
    /// Most recently activated checkpoint ID, if any.
    pub active_checkpoint: Option<CheckpointId>,
    /// Set of all zones visited by this character.
    pub visited_zones: BTreeSet<ZoneId>,
    /// Objectives currently active and awaiting completion.
    pub active_objectives: BTreeSet<ObjectiveId>,
    /// Objectives completed by this character.
    pub completed_objectives: BTreeSet<ObjectiveId>,
    /// Named encounters permanently cleared so revisits never duplicate enemies.
    pub cleared_encounters: BTreeSet<EncounterId>,
    /// Globally unique reward IDs already granted (idempotency guard).
    pub consumed_rewards: BTreeSet<RewardId>,
}

impl CampaignRuntimeState {
    /// Initializes fresh campaign state for the start of `catalog`.
    #[must_use]
    pub fn new(catalog: &CampaignCatalog) -> Self {
        let starting_zone = catalog.starting_zone().clone();
        let active_checkpoint = catalog.starting_checkpoint().cloned();
        let mut state = Self {
            current_zone: starting_zone.clone(),
            active_checkpoint,
            visited_zones: BTreeSet::from([starting_zone.clone()]),
            active_objectives: BTreeSet::new(),
            completed_objectives: BTreeSet::new(),
            cleared_encounters: BTreeSet::new(),
            consumed_rewards: BTreeSet::new(),
        };
        state.activate_ready_objectives(catalog);
        let _ = state.apply_event(&CampaignEvent::ZoneEntered(starting_zone), catalog);
        state
    }

    /// Reconstructs and strictly validates saved campaign state against `catalog`.
    pub fn from_validated_parts(
        current_zone: ZoneId,
        active_checkpoint: Option<CheckpointId>,
        visited_zones: BTreeSet<ZoneId>,
        active_objectives: BTreeSet<ObjectiveId>,
        completed_objectives: BTreeSet<ObjectiveId>,
        cleared_encounters: BTreeSet<EncounterId>,
        consumed_rewards: BTreeSet<RewardId>,
        catalog: &CampaignCatalog,
    ) -> Result<Self, CampaignError> {
        if catalog.zone(&current_zone).is_none() {
            return Err(CampaignError::UnknownZone(current_zone));
        }
        if let Some(chk_id) = &active_checkpoint
            && catalog.checkpoint(chk_id).is_none()
        {
            return Err(CampaignError::UnknownCheckpoint(chk_id.clone()));
        }
        for zone_id in &visited_zones {
            if catalog.zone(zone_id).is_none() {
                return Err(CampaignError::UnknownZone(zone_id.clone()));
            }
        }
        if !visited_zones.contains(&current_zone) {
            return Err(CampaignError::InconsistentSaveState(format!(
                "current_zone '{current_zone}' is missing from visited_zones"
            )));
        }
        for obj_id in &completed_objectives {
            let Some(def) = catalog.objective(obj_id) else {
                return Err(CampaignError::UnknownObjective(obj_id.clone()));
            };
            if active_objectives.contains(obj_id) {
                return Err(CampaignError::InconsistentSaveState(format!(
                    "objective '{obj_id}' cannot be both active and completed"
                )));
            }
            for prereq in &def.prerequisites {
                if !completed_objectives.contains(prereq) {
                    return Err(CampaignError::InconsistentSaveState(format!(
                        "completed objective '{obj_id}' is missing completed prerequisite '{prereq}'"
                    )));
                }
            }
        }
        for obj_id in &active_objectives {
            let Some(def) = catalog.objective(obj_id) else {
                return Err(CampaignError::UnknownObjective(obj_id.clone()));
            };
            for prereq in &def.prerequisites {
                if !completed_objectives.contains(prereq) {
                    return Err(CampaignError::InconsistentSaveState(format!(
                        "active objective '{obj_id}' has incomplete prerequisite '{prereq}'"
                    )));
                }
            }
        }
        for enc_id in &cleared_encounters {
            if catalog.encounter(enc_id).is_none() {
                return Err(CampaignError::UnknownEncounter(enc_id.clone()));
            }
        }
        for rew_id in &consumed_rewards {
            if !catalog.has_reward(rew_id) {
                return Err(CampaignError::UnknownReward(rew_id.clone()));
            }
        }

        let mut state = Self {
            current_zone,
            active_checkpoint,
            visited_zones,
            active_objectives,
            completed_objectives,
            cleared_encounters,
            consumed_rewards,
        };
        state.activate_ready_objectives(catalog);
        Ok(state)
    }

    /// Reconciles legacy pre-Phase-6 saves (V1/V2/V3) into valid campaign state on `catalog`.
    #[must_use]
    pub fn from_legacy_migration(
        paid_enemy_xp: &BTreeSet<EnemySpawnId>,
        catalog: &CampaignCatalog,
    ) -> Self {
        let mut state = Self::new(catalog);
        for zone in catalog.zones() {
            for enc in &zone.encounters {
                let all_paid = enc
                    .spawns
                    .iter()
                    .all(|spawn| paid_enemy_xp.contains(&spawn.spawn_id));
                if all_paid {
                    state.cleared_encounters.insert(enc.id.clone());
                    if let Some(rew) = &enc.reward_id {
                        state.consumed_rewards.insert(rew.clone());
                    }
                    let _ = state
                        .apply_event(&CampaignEvent::EncounterCleared(enc.id.clone()), catalog);
                }
            }
        }
        state
    }

    /// Returns the current lifecycle status of objective `id`.
    #[must_use]
    pub fn objective_status(&self, id: &ObjectiveId) -> ObjectiveStatus {
        if self.completed_objectives.contains(id) {
            ObjectiveStatus::Completed
        } else if self.active_objectives.contains(id) {
            ObjectiveStatus::Active
        } else {
            ObjectiveStatus::NotStarted
        }
    }

    /// Returns `true` when `transition` is currently unlocked for player travel.
    #[must_use]
    pub fn is_transition_unlocked(&self, transition: &ZoneTransitionDef) -> bool {
        transition
            .required_objective
            .as_ref()
            .is_none_or(|req| self.completed_objectives.contains(req))
    }

    /// Computes the current [`EncounterStatus`] of `encounter_id`.
    #[must_use]
    pub fn encounter_status(
        &self,
        encounter_id: &EncounterId,
        catalog: &CampaignCatalog,
        living_spawns_in_world: usize,
        paid_enemy_xp: &BTreeSet<EnemySpawnId>,
    ) -> EncounterStatus {
        if self.cleared_encounters.contains(encounter_id) {
            return EncounterStatus::PermanentlyCleared;
        }
        let Some((_, enc)) = catalog.encounter(encounter_id) else {
            return EncounterStatus::NotActivated;
        };
        if enc
            .spawns
            .iter()
            .all(|s| paid_enemy_xp.contains(&s.spawn_id))
        {
            return EncounterStatus::Completed;
        }
        if living_spawns_in_world > 0 {
            EncounterStatus::Active
        } else {
            EncounterStatus::NotActivated
        }
    }

    /// Activates checkpoint `checkpoint_id` (validating zone ownership and updating objectives).
    pub fn activate_checkpoint(
        &mut self,
        checkpoint_id: &CheckpointId,
        catalog: &CampaignCatalog,
    ) -> Result<CampaignEventOutcome, CampaignError> {
        let Some((zone, _)) = catalog.checkpoint(checkpoint_id) else {
            return Err(CampaignError::UnknownCheckpoint(checkpoint_id.clone()));
        };
        if zone.id != self.current_zone {
            return Err(CampaignError::OutOfRange(format!(
                "checkpoint '{}' belongs to zone '{}', not active zone '{}'",
                checkpoint_id, zone.id, self.current_zone
            )));
        }
        self.active_checkpoint = Some(checkpoint_id.clone());
        Ok(self.apply_event(
            &CampaignEvent::CheckpointActivated(checkpoint_id.clone()),
            catalog,
        ))
    }

    /// Transitions `current_zone` using `transition_id`, enforcing range & objective gating.
    pub fn try_use_transition(
        &mut self,
        transition_id: &TransitionId,
        player_pos: PlanarPoint,
        catalog: &CampaignCatalog,
    ) -> Result<(ZoneTransitionDef, CampaignEventOutcome), CampaignError> {
        let Some(source_zone) = catalog.zone(&self.current_zone) else {
            return Err(CampaignError::UnknownZone(self.current_zone.clone()));
        };
        let Some(transition) = source_zone
            .transitions
            .iter()
            .find(|t| &t.id == transition_id)
            .cloned()
        else {
            return Err(CampaignError::UnknownTransition(transition_id.clone()));
        };

        let dist = player_pos.distance(transition.position);
        if !dist.is_finite() || dist > transition.interact_radius {
            return Err(CampaignError::OutOfRange(format!(
                "move closer to '{}' to interact",
                transition.display_name
            )));
        }
        if let Some(req_obj) = &transition.required_objective
            && !self.completed_objectives.contains(req_obj)
        {
            return Err(CampaignError::TransitionLocked {
                transition_id: transition.id.clone(),
                required_objective: req_obj.clone(),
            });
        }

        let dest_id = transition.destination_zone.clone();
        self.current_zone = dest_id.clone();
        self.visited_zones.insert(dest_id.clone());
        let outcome = self.apply_event(&CampaignEvent::ZoneEntered(dest_id), catalog);
        Ok((transition, outcome))
    }

    /// Resolves the authoritative zone and walkable respawn coordinate for checkpoint death recovery.
    #[must_use]
    pub fn compute_death_recovery(&self, catalog: &CampaignCatalog) -> DeathRecoveryTarget {
        if let Some(chk_id) = &self.active_checkpoint
            && let Some((zone, chk)) = catalog.checkpoint(chk_id)
        {
            return DeathRecoveryTarget {
                zone_id: zone.id.clone(),
                checkpoint_id: Some(chk.id.clone()),
                position: chk.position,
            };
        }

        let start_id = catalog.starting_zone().clone();
        let entry = catalog
            .zone(&start_id)
            .map_or(PlanarPoint::default(), |zone| zone.default_entry);
        DeathRecoveryTarget {
            zone_id: start_id,
            checkpoint_id: None,
            position: entry,
        }
    }

    /// Applies one gameplay event, advancing encounters, objective DAG states, and idempotent rewards.
    pub fn apply_event(
        &mut self,
        event: &CampaignEvent,
        catalog: &CampaignCatalog,
    ) -> CampaignEventOutcome {
        let mut outcome = CampaignEventOutcome::default();

        if let CampaignEvent::ZoneEntered(zone_id) = event
            && catalog.zone(zone_id).is_some()
        {
            self.current_zone = zone_id.clone();
            self.visited_zones.insert(zone_id.clone());
        }

        if let CampaignEvent::EncounterCleared(enc_id) = event
            && let Some((_, enc)) = catalog.encounter(enc_id)
        {
            self.cleared_encounters.insert(enc_id.clone());
            if let Some(rew_id) = &enc.reward_id
                && self.consumed_rewards.insert(rew_id.clone())
            {
                outcome.claimed_rewards.push(rew_id.clone());
                outcome.granted_xp = outcome.granted_xp.saturating_add(u64::from(enc.reward_xp));
            }
        }

        // Loop until no further cascading objective completions/activations trigger.
        loop {
            let activated = self.activate_ready_objectives(catalog);
            outcome.newly_activated_objectives.extend(activated);

            let active_snapshot: Vec<ObjectiveId> =
                self.active_objectives.iter().cloned().collect();
            let mut completed_this_pass = Vec::new();
            for obj_id in active_snapshot {
                let Some(def) = catalog.objective(&obj_id) else {
                    continue;
                };
                if Self::requirement_satisfied_by_event(&def.requirement, event) {
                    completed_this_pass.push(obj_id);
                }
            }

            if completed_this_pass.is_empty() {
                break;
            }

            for obj_id in completed_this_pass {
                self.active_objectives.remove(&obj_id);
                if self.completed_objectives.insert(obj_id.clone()) {
                    outcome.completed_objectives.push(obj_id.clone());
                    if let Some(def) = catalog.objective(&obj_id)
                        && let Some(reward) = &def.reward
                        && self.consumed_rewards.insert(reward.reward_id.clone())
                    {
                        outcome.claimed_rewards.push(reward.reward_id.clone());
                        outcome.granted_xp = outcome.granted_xp.saturating_add(reward.xp);
                    }
                }
            }

            let post_activated = self.activate_ready_objectives(catalog);
            outcome.newly_activated_objectives.extend(post_activated);

            // Re-check newly activated objectives against this same ZoneEntered if entering
            // the zone just unlocked an immediate next step.
            if !matches!(event, CampaignEvent::ZoneEntered(_)) {
                break;
            }
        }

        outcome
    }

    /// Reconciles incomplete encounter state against the durable set of enemy spawns whose XP was paid.
    ///
    /// This closes the save boundary where the final spawn XP ledger entry is persisted but
    /// the corresponding encounter-clear event has not yet been applied. Reward IDs remain
    /// idempotent through apply_event.
    pub fn reconcile_paid_enemy_xp(
        &mut self,
        paid_enemy_xp: &BTreeSet<EnemySpawnId>,
        catalog: &CampaignCatalog,
    ) -> CampaignEventOutcome {
        let completed_encounters: Vec<EncounterId> = catalog
            .zones()
            .flat_map(|zone| zone.encounters.iter())
            .filter(|encounter| {
                !self.cleared_encounters.contains(&encounter.id)
                    && !encounter.spawns.is_empty()
                    && encounter
                        .spawns
                        .iter()
                        .all(|spawn| paid_enemy_xp.contains(&spawn.spawn_id))
            })
            .map(|encounter| encounter.id.clone())
            .collect();

        let mut combined = CampaignEventOutcome::default();
        for encounter_id in completed_encounters {
            let outcome = self.apply_event(&CampaignEvent::EncounterCleared(encounter_id), catalog);
            combined
                .newly_activated_objectives
                .extend(outcome.newly_activated_objectives);
            combined
                .completed_objectives
                .extend(outcome.completed_objectives);
            combined.claimed_rewards.extend(outcome.claimed_rewards);
            combined.granted_xp = combined.granted_xp.saturating_add(outcome.granted_xp);
        }
        combined
    }

    fn activate_ready_objectives(&mut self, catalog: &CampaignCatalog) -> Vec<ObjectiveId> {
        let mut newly_activated = Vec::new();
        for def in catalog.objectives_ordered() {
            if self.completed_objectives.contains(&def.id)
                || self.active_objectives.contains(&def.id)
            {
                continue;
            }
            let prereqs_met = def
                .prerequisites
                .iter()
                .all(|prereq| self.completed_objectives.contains(prereq));
            if prereqs_met {
                self.active_objectives.insert(def.id.clone());
                newly_activated.push(def.id.clone());
            }
        }
        newly_activated
    }

    fn requirement_satisfied_by_event(
        requirement: &ObjectiveRequirement,
        event: &CampaignEvent,
    ) -> bool {
        match (requirement, event) {
            (
                ObjectiveRequirement::ClearEncounter(expected),
                CampaignEvent::EncounterCleared(actual),
            ) => expected == actual,
            (
                ObjectiveRequirement::DefeatEnemySpawn(expected),
                CampaignEvent::EnemySpawnDefeated(actual),
            ) => expected == actual,
            (ObjectiveRequirement::EnterZone(expected), CampaignEvent::ZoneEntered(actual)) => {
                expected == actual
            }
            (
                ObjectiveRequirement::ReachLocation(expected),
                CampaignEvent::LocationReached(actual),
            ) => expected == actual,
            (
                ObjectiveRequirement::ActivateCheckpoint(expected),
                CampaignEvent::CheckpointActivated(actual),
            ) => expected == actual,
            _ => false,
        }
    }
}

fn parse_campaign(raw: &str) -> CampaignId {
    match CampaignId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in campaign ID '{raw}': {err}"),
    }
}

fn parse_zone(raw: &str) -> ZoneId {
    match ZoneId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in zone ID '{raw}': {err}"),
    }
}

fn parse_tr(raw: &str) -> TransitionId {
    match TransitionId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in transition ID '{raw}': {err}"),
    }
}

fn parse_chk(raw: &str) -> CheckpointId {
    match CheckpointId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in checkpoint ID '{raw}': {err}"),
    }
}

fn parse_loc(raw: &str) -> LocationTriggerId {
    match LocationTriggerId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in location ID '{raw}': {err}"),
    }
}

fn parse_enc(raw: &str) -> EncounterId {
    match EncounterId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in encounter ID '{raw}': {err}"),
    }
}

fn parse_spawn(raw: &str) -> EnemySpawnId {
    match EnemySpawnId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in enemy spawn ID '{raw}': {err}"),
    }
}

fn parse_enemy(raw: &str) -> EnemyArchetypeId {
    match EnemyArchetypeId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in enemy archetype ID '{raw}': {err}"),
    }
}

fn parse_obj(raw: &str) -> ObjectiveId {
    match ObjectiveId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in objective ID '{raw}': {err}"),
    }
}

fn parse_rew(raw: &str) -> RewardId {
    match RewardId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in reward ID '{raw}': {err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_campaign_validates_walkability_reachability_and_dag() {
        let catalog = CampaignCatalog::baseline_phase6();
        assert_eq!(catalog.zones().count(), 3);
        assert_eq!(catalog.objectives_ordered().count(), 4);

        let courtyard = parse_zone("zone.phase0_test_ground");
        let ruins = parse_zone("zone.forgotten_ruins");
        let sanctum = parse_zone("zone.obsidian_sanctum");
        assert!(catalog.nav_grid(&courtyard).is_some());
        assert!(catalog.nav_grid(&ruins).is_some());
        assert!(catalog.nav_grid(&sanctum).is_some());
    }

    #[test]
    fn objective_lifecycle_gating_revisit_and_idempotent_rewards() -> Result<(), CampaignError> {
        let catalog = CampaignCatalog::baseline_phase6();
        let mut state = CampaignRuntimeState::new(&catalog);

        let courtyard_id = parse_zone("zone.phase0_test_ground");
        let ruins_id = parse_zone("zone.forgotten_ruins");
        let obj_courtyard = parse_obj("obj.clear_courtyard");
        let obj_enter_ruins = parse_obj("obj.enter_ruins");
        let enc_courtyard = parse_enc("enc.courtyard_vanguard");
        let tr_to_ruins = parse_tr("tr.courtyard_to_ruins");

        assert_eq!(state.current_zone, courtyard_id);
        assert_eq!(
            state.objective_status(&obj_courtyard),
            ObjectiveStatus::Active
        );
        assert_eq!(
            state.objective_status(&obj_enter_ruins),
            ObjectiveStatus::NotStarted
        );

        // Transition is locked before clearing courtyard encounter.
        let gate_pos = PlanarPoint::new(0.0, -14.0);
        assert!(matches!(
            state.try_use_transition(&tr_to_ruins, gate_pos, &catalog),
            Err(CampaignError::TransitionLocked { .. })
        ));

        // Clearing courtyard encounter completes obj_courtyard, activates obj_enter_ruins, grants XP once.
        let outcome = state.apply_event(
            &CampaignEvent::EncounterCleared(enc_courtyard.clone()),
            &catalog,
        );
        assert_eq!(outcome.completed_objectives, vec![obj_courtyard.clone()]);
        assert_eq!(
            outcome.newly_activated_objectives,
            vec![obj_enter_ruins.clone()]
        );
        assert_eq!(outcome.granted_xp, 65); // 25 encounter + 40 objective

        // Re-applying same encounter clear grants 0 extra XP.
        let repeat = state.apply_event(&CampaignEvent::EncounterCleared(enc_courtyard), &catalog);
        assert_eq!(repeat.granted_xp, 0);
        assert!(repeat.claimed_rewards.is_empty());

        // Now transition unlocks and moves to Forgotten Ruins, completing obj_enter_ruins.
        let (tr, travel_outcome) = state.try_use_transition(&tr_to_ruins, gate_pos, &catalog)?;
        assert_eq!(tr.destination_zone, ruins_id);
        assert_eq!(state.current_zone, ruins_id);
        assert_eq!(travel_outcome.completed_objectives, vec![obj_enter_ruins]);
        assert_eq!(travel_outcome.granted_xp, 30);

        // Revisiting courtyard keeps cleared encounters & grants zero repeat rewards.
        let tr_back = parse_tr("tr.ruins_to_courtyard");
        let (_, revisit_outcome) =
            state.try_use_transition(&tr_back, PlanarPoint::new(0.0, 17.0), &catalog)?;
        assert_eq!(state.current_zone, courtyard_id);
        assert_eq!(revisit_outcome.granted_xp, 0);
        Ok(())
    }

    #[test]
    fn paid_spawn_reconciliation_completes_encounter_and_rewards_exactly_once() {
        let catalog = CampaignCatalog::baseline_phase6();
        let mut state = CampaignRuntimeState::new(&catalog);
        let courtyard = &catalog.definition().zones[0];
        let paid: BTreeSet<_> = courtyard.encounters[0]
            .spawns
            .iter()
            .map(|spawn| spawn.spawn_id.clone())
            .collect();

        let first = state.reconcile_paid_enemy_xp(&paid, &catalog);
        assert!(
            state
                .cleared_encounters
                .contains(&parse_enc("enc.courtyard_vanguard"))
        );
        assert_eq!(first.granted_xp, 65);
        assert_eq!(
            state.objective_status(&parse_obj("obj.clear_courtyard")),
            ObjectiveStatus::Completed
        );

        let repeated = state.reconcile_paid_enemy_xp(&paid, &catalog);
        assert_eq!(repeated.granted_xp, 0);
        assert!(repeated.claimed_rewards.is_empty());
    }

    #[test]
    fn paid_partial_encounter_does_not_clear_or_grant_encounter_reward() {
        let catalog = CampaignCatalog::baseline_phase6();
        let mut state = CampaignRuntimeState::new(&catalog);
        let courtyard = &catalog.definition().zones[0];
        let paid = BTreeSet::from([courtyard.encounters[0].spawns[0].spawn_id.clone()]);

        let outcome = state.reconcile_paid_enemy_xp(&paid, &catalog);
        assert_eq!(outcome.granted_xp, 0);
        assert!(
            !state
                .cleared_encounters
                .contains(&parse_enc("enc.courtyard_vanguard"))
        );
    }

    #[test]
    fn checkpoint_activation_and_cross_zone_death_recovery() -> Result<(), CampaignError> {
        let catalog = CampaignCatalog::baseline_phase6();
        let mut state = CampaignRuntimeState::new(&catalog);
        let obj_courtyard = parse_obj("obj.clear_courtyard");
        let enc_courtyard = parse_enc("enc.courtyard_vanguard");
        let tr_to_ruins = parse_tr("tr.courtyard_to_ruins");
        let chk_ruins = parse_chk("chk.ruins_shrine");

        let _ = state.apply_event(&CampaignEvent::EncounterCleared(enc_courtyard), &catalog);
        assert_eq!(
            state.objective_status(&obj_courtyard),
            ObjectiveStatus::Completed
        );
        let _ = state.try_use_transition(&tr_to_ruins, PlanarPoint::new(0.0, -14.0), &catalog)?;
        let _ = state.activate_checkpoint(&chk_ruins, &catalog)?;

        let recovery = state.compute_death_recovery(&catalog);
        assert_eq!(recovery.zone_id, parse_zone("zone.forgotten_ruins"));
        assert_eq!(recovery.checkpoint_id, Some(chk_ruins));
        assert_eq!(recovery.position, PlanarPoint::new(-6.0, 11.5));
        Ok(())
    }

    #[test]
    fn rejects_cycle_unreachable_zone_and_unwalkable_arrival() {
        let mut bad_cycle = CampaignCatalog::baseline_phase6().definition().clone();
        bad_cycle.objectives[0]
            .prerequisites
            .push(parse_obj("obj.reclaim_sanctum"));
        assert!(matches!(
            CampaignCatalog::new(bad_cycle),
            Err(CampaignError::InvalidObjectiveDag(_))
        ));

        let mut bad_arrival = CampaignCatalog::baseline_phase6().definition().clone();
        // Inside courtyard plinth radius (0, 0) is unwalkable.
        bad_arrival.zones[1].transitions[0].arrival_point = PlanarPoint::new(0.0, 0.0);
        assert!(matches!(
            CampaignCatalog::new(bad_arrival),
            Err(CampaignError::UnwalkablePoint { .. })
        ));

        let mut unreachable = CampaignCatalog::baseline_phase6().definition().clone();
        unreachable.zones[0].transitions.clear();
        assert!(matches!(
            CampaignCatalog::new(unreachable),
            Err(CampaignError::UnreachableZone(_))
        ));
    }
}
