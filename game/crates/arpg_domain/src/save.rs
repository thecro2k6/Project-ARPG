//! Explicit versioned save/load DTOs, schema migration (`SaveFileV1 -> SaveFileV5`),
//! and atomic state restoration validation.
//!
//! Per ADR-010, ADR-P022, ADR-P027, ADR-P028, and ADR-P034, persistence uses explicit
//! versioned pure-domain DTOs rather than direct ECS-world serialization. Uncollected
//! world drops are deliberately transient: they are forfeited when leaving a zone, loading
//! a save, or recovering through a zone reload; the runtime surfaces this policy to the player.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::attributes::Attributes;
use crate::campaign::{CampaignCatalog, CampaignError, CampaignRuntimeState};
use crate::combat::{CombatError, Health};
use crate::equipment::{EquipmentError, EquipmentState};
use crate::ids::{
    CheckpointId, EncounterId, EnemySpawnId, InstanceIdError, ItemDefinitionId, ItemInstanceId,
    ItemInstanceIdGenerator, ModId, ObjectiveId, PassiveNodeId, RewardId, ZoneId,
};
use crate::inventory::{INVENTORY_CAPACITY, Inventory, InventoryError};
use crate::item::{
    EquipmentSlot, ItemCatalog, ItemError, ItemInstance, ItemRarity, RolledModifier,
};
use crate::navigation::{NavGrid2d, PlanarPoint};
use crate::passives::PassiveCatalog;
use crate::progression::{CharacterProgression, ProgressionError};
use crate::replay::{ReplayError, ReplayState};
use crate::stats::{
    BaseCharacterStats, ExternalStatModifiers, aggregate_character_stats_with_progression,
};

/// Current explicit save schema version.
pub const SAVE_SCHEMA_VERSION: u32 = 5;

#[derive(Deserialize)]
struct SaveVersionHeader {
    schema_version: u32,
}

/// Phase 4 explicit versioned save DTO (`schema_version = 1`), retained for migration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV1 {
    /// Schema version (`1`).
    pub schema_version: u32,
    /// Monotonic counter floor for allocating future runtime item instance IDs.
    pub next_item_instance_id: u64,
    /// Occupied inventory slots (`(slot_index, SavedItemInstance)`).
    pub inventory_slots: Vec<SavedInventorySlot>,
    /// Currently equipped items across slots.
    pub equipment: SavedEquipment,
    /// Player current remaining health (`0.0..=effective_max_health`).
    pub player_current_health: f32,
    /// Player planar world coordinates `(x, z)`.
    pub player_position: [f32; 2],
}

/// Phase 5 schema-2 save DTO retained for migration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV2 {
    /// Schema version (`2`).
    pub schema_version: u32,
    /// Monotonic counter floor for allocating future runtime item instance IDs.
    pub next_item_instance_id: u64,
    /// Occupied inventory slots.
    pub inventory_slots: Vec<SavedInventorySlot>,
    /// Currently equipped items across slots.
    pub equipment: SavedEquipment,
    /// Saved character progression snapshot.
    pub progression: SavedProgression,
    /// Player current remaining health.
    pub player_current_health: f32,
    /// Player planar world coordinates `(x, z)`.
    pub player_position: [f32; 2],
}

/// Phase 5 schema-3 save DTO including the persistent enemy XP reward ledger, retained for migration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV3 {
    /// Schema version (`3`).
    pub schema_version: u32,
    /// Monotonic counter floor for allocating future runtime item instance IDs.
    pub next_item_instance_id: u64,
    /// Occupied inventory slots.
    pub inventory_slots: Vec<SavedInventorySlot>,
    /// Currently equipped items across slots.
    pub equipment: SavedEquipment,
    /// Saved character progression snapshot.
    pub progression: SavedProgression,
    /// Stable enemy spawn identities whose XP reward has already been paid.
    pub paid_enemy_xp: BTreeSet<EnemySpawnId>,
    /// Player current remaining health.
    pub player_current_health: f32,
    /// Player planar world coordinates `(x, z)`.
    pub player_position: [f32; 2],
}

/// Phase 6 current schema-4 save DTO including multi-zone campaign, objective, and checkpoint state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV4 {
    /// Schema version (`4`).
    pub schema_version: u32,
    /// Monotonic counter floor for allocating future runtime item instance IDs.
    pub next_item_instance_id: u64,
    /// Occupied inventory slots.
    pub inventory_slots: Vec<SavedInventorySlot>,
    /// Currently equipped items across slots.
    pub equipment: SavedEquipment,
    /// Saved character progression snapshot.
    pub progression: SavedProgression,
    /// Stable enemy spawn identities whose XP reward has already been paid.
    pub paid_enemy_xp: BTreeSet<EnemySpawnId>,
    /// Persistent campaign zone, checkpoint, encounter, reward, and objective snapshot.
    pub campaign: SavedCampaignState,
    /// Player current remaining health.
    pub player_current_health: f32,
    /// Player planar world coordinates `(x, z)` within `campaign.current_zone`.
    pub player_position: [f32; 2],
}

/// Phase 7 explicit save DTO (schema_version = 5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV5 {
    /// Schema version (5).
    pub schema_version: u32,
    /// Monotonic counter floor for allocating future runtime item instance IDs.
    pub next_item_instance_id: u64,
    /// Occupied inventory slots.
    pub inventory_slots: Vec<SavedInventorySlot>,
    /// Currently equipped items across slots.
    pub equipment: SavedEquipment,
    /// Saved character progression snapshot.
    pub progression: SavedProgression,
    /// Stable enemy spawn identities whose XP reward has already been paid.
    pub paid_enemy_xp: BTreeSet<EnemySpawnId>,
    /// Persistent campaign snapshot.
    pub campaign: SavedCampaignState,
    /// Player current remaining health.
    pub player_current_health: f32,
    /// Player planar world coordinates (x, z) within campaign.current_zone.
    pub player_position: [f32; 2],
    /// Next non-zero crafting operation sequence; used for deterministic affix selection.
    pub crafting_sequence: u64,
    /// Persisted Echo replay run identity, seed, status, and reward ledger.
    pub replay: ReplayState,
}

impl From<SaveFileV2> for SaveFileV3 {
    fn from(v2: SaveFileV2) -> Self {
        Self {
            schema_version: 3,
            next_item_instance_id: v2.next_item_instance_id,
            inventory_slots: v2.inventory_slots,
            equipment: v2.equipment,
            progression: v2.progression,
            // Older schemas have no reward history to migrate.
            paid_enemy_xp: BTreeSet::new(),
            player_current_health: v2.player_current_health,
            player_position: v2.player_position,
        }
    }
}

impl From<SaveFileV3> for SaveFileV4 {
    fn from(v3: SaveFileV3) -> Self {
        let catalog = CampaignCatalog::baseline_phase6();
        let migrated_campaign =
            CampaignRuntimeState::from_legacy_migration(&v3.paid_enemy_xp, &catalog);
        Self {
            schema_version: 4,
            next_item_instance_id: v3.next_item_instance_id,
            inventory_slots: v3.inventory_slots,
            equipment: v3.equipment,
            progression: v3.progression,
            paid_enemy_xp: v3.paid_enemy_xp,
            campaign: SavedCampaignState::from_domain(&migrated_campaign),
            player_current_health: v3.player_current_health,
            player_position: v3.player_position,
        }
    }
}

/// Serialized campaign zone, checkpoint, objective, encounter, and reward snapshot inside [`SaveFileV4`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedCampaignState {
    /// Active zone ID occupied by the player (`zone.<name>`).
    pub current_zone: ZoneId,
    /// Active checkpoint ID for death recovery, if activated.
    pub active_checkpoint: Option<CheckpointId>,
    /// All zones visited so far.
    pub visited_zones: BTreeSet<ZoneId>,
    /// Objectives currently active (`ObjectiveStatus::Active`).
    pub active_objectives: BTreeSet<ObjectiveId>,
    /// Objectives completed (`ObjectiveStatus::Completed`).
    pub completed_objectives: BTreeSet<ObjectiveId>,
    /// Named encounters permanently cleared (`EncounterStatus::PermanentlyCleared`).
    pub cleared_encounters: BTreeSet<EncounterId>,
    /// Idempotent milestone/encounter reward IDs already granted.
    pub consumed_rewards: BTreeSet<RewardId>,
}

impl SavedCampaignState {
    /// Converts live domain [`CampaignRuntimeState`] into its explicit save DTO.
    #[must_use]
    pub fn from_domain(state: &CampaignRuntimeState) -> Self {
        Self {
            current_zone: state.current_zone.clone(),
            active_checkpoint: state.active_checkpoint.clone(),
            visited_zones: state.visited_zones.clone(),
            active_objectives: state.active_objectives.clone(),
            completed_objectives: state.completed_objectives.clone(),
            cleared_encounters: state.cleared_encounters.clone(),
            consumed_rewards: state.consumed_rewards.clone(),
        }
    }

    /// Validates and reconstructs live [`CampaignRuntimeState`] against `catalog`.
    pub fn to_domain(&self, catalog: &CampaignCatalog) -> Result<CampaignRuntimeState, SaveError> {
        CampaignRuntimeState::from_validated_parts(
            self.current_zone.clone(),
            self.active_checkpoint.clone(),
            self.visited_zones.clone(),
            self.active_objectives.clone(),
            self.completed_objectives.clone(),
            self.cleared_encounters.clone(),
            self.consumed_rewards.clone(),
            catalog,
        )
        .map_err(SaveError::Campaign)
    }
}

/// Serialized character progression snapshot inside [`SaveFileV2`]..[`SaveFileV4`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedProgression {
    /// Saved character level (`1..=MAX_CHARACTER_LEVEL`).
    pub level: u32,
    /// Saved experience points toward next level (`0` at max level).
    pub xp: u64,
    /// Saved core attribute totals (`BASE_ATTRIBUTE_VALUE..=MAX_ATTRIBUTE_VALUE`).
    pub attributes: Attributes,
    /// Unspent core attribute points.
    pub available_attribute_points: u32,
    /// Allocated passive node identifiers.
    pub allocated_passive_nodes: Vec<PassiveNodeId>,
    /// Unspent passive graph skill points.
    pub available_passive_points: u32,
}

impl Default for SavedProgression {
    fn default() -> Self {
        Self::from_domain(&CharacterProgression::new())
    }
}

impl SavedProgression {
    /// Converts live domain [`CharacterProgression`] into its explicit save DTO.
    #[must_use]
    pub fn from_domain(progression: &CharacterProgression) -> Self {
        Self {
            level: progression.level(),
            xp: progression.xp(),
            attributes: progression.attributes(),
            available_attribute_points: progression.available_attribute_points(),
            allocated_passive_nodes: progression.allocated_passives().iter().cloned().collect(),
            available_passive_points: progression.available_passive_points(),
        }
    }

    /// Validates and reconstructs live [`CharacterProgression`] against `passive_catalog`.
    pub fn to_domain(
        &self,
        passive_catalog: &PassiveCatalog,
    ) -> Result<CharacterProgression, SaveError> {
        CharacterProgression::from_parts_validated(
            self.level,
            self.xp,
            self.attributes,
            self.available_attribute_points,
            &self.allocated_passive_nodes,
            self.available_passive_points,
            passive_catalog,
        )
        .map_err(SaveError::Progression)
    }
}

/// Serialized `(slot, item)` pair inside save files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedInventorySlot {
    /// Zero-based slot index inside `0..INVENTORY_CAPACITY`.
    pub slot: usize,
    /// Saved item instance.
    pub item: SavedItemInstance,
}

/// Serialized equipment slots inside save files.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SavedEquipment {
    /// Equipped weapon, if any.
    pub weapon: Option<SavedItemInstance>,
    /// Equipped armor, if any.
    pub armor: Option<SavedItemInstance>,
    /// Equipped trinket, if any.
    pub trinket: Option<SavedItemInstance>,
}

/// Serialized concrete item instance DTO.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedItemInstance {
    /// Unique non-zero runtime instance ID.
    pub instance_id: u64,
    /// Catalog item definition ID (`item.<name>`).
    pub definition_id: ItemDefinitionId,
    /// Rarity tier.
    pub rarity: ItemRarity,
    /// Stack quantity.
    pub quantity: u32,
    /// Rolled modifiers attached to this instance.
    pub rolled_modifiers: Vec<SavedRolledModifier>,
}

/// Serialized rolled modifier entry inside [`SavedItemInstance`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedRolledModifier {
    /// Modifier catalog ID (`mod.<name>`).
    pub mod_id: ModId,
    /// Modifier value (validated finite and matching bounds).
    pub value: f32,
}

/// Validated runtime snapshot extracted from [`SaveFileV4`] (migrated from `V1`, `V2`, or `V3`).
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredGameState {
    /// Next non-zero deterministic crafting operation sequence.
    pub crafting_sequence: u64,
    /// Restored Echo replay lifecycle and reward ledger.
    pub replay: ReplayState,
    /// Reconstructed monotonic ID generator advanced past all loaded instances.
    pub id_generator: ItemInstanceIdGenerator,
    /// Reconstructed fixed-slot player inventory.
    pub inventory: Inventory,
    /// Reconstructed equipped gear slots.
    pub equipment: EquipmentState,
    /// Reconstructed validated character progression state.
    pub progression: CharacterProgression,
    /// Stable enemy spawn identities whose XP reward has already been paid.
    pub paid_enemy_xp: BTreeSet<EnemySpawnId>,
    /// Reconstructed validated multi-zone campaign, objective, and checkpoint state.
    pub campaign: CampaignRuntimeState,
    /// Reconstructed player health clamped against effective equipped + progression max health.
    pub health: Health,
    /// Validated walkable planar player position inside `campaign.current_zone`.
    pub position: PlanarPoint,
}

/// Errors produced when parsing, migrating, or restoring save files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// RON save file failed syntax or field deserialization.
    MalformedFormat(String),
    /// Save schema version is unsupported (not one of the supported versions `1..=5`).
    UnsupportedSchemaVersion {
        /// Found schema version.
        found: u32,
        /// Supported current schema version.
        supported: u32,
    },
    /// Invalid runtime item instance ID (`0` or counter overflow).
    InvalidInstanceId(InstanceIdError),
    /// Inventory capacity or slot placement failed.
    Inventory(InventoryError),
    /// Equipment slot validation failed.
    Equipment(EquipmentError),
    /// Item or modifier failed validation against the content catalog.
    Item(ItemError),
    /// Referenced [`ItemDefinitionId`] is missing from catalog.
    UnknownItemDefinition(ItemDefinitionId),
    /// Referenced [`ModId`] is missing from catalog or incompatible with item category.
    InvalidModifierReference(ModId),
    /// Same [`ItemInstanceId`] appeared more than once across inventory/equipment.
    DuplicateInstanceId(ItemInstanceId),
    /// Saved progression state violated level, XP, attribute, or passive graph invariants.
    Progression(ProgressionError),
    /// Saved campaign state failed zone, checkpoint, objective DAG, or reward validation.
    Campaign(CampaignError),
    /// Saved player health failed finite/bounds validation.
    InvalidHealth(CombatError),
    /// Saved player position was non-finite or unwalkable on [`NavGrid2d`].
    InvalidPosition,
    /// Saved crafting sequence was zero.
    InvalidCraftingSequence,
    /// Saved Echo replay state violated run/reward invariants.
    Replay(ReplayError),
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedFormat(msg) => write!(f, "malformed save file format: {msg}"),
            Self::UnsupportedSchemaVersion { found, supported } => write!(
                f,
                "unsupported save schema version {found} (supported: 1..={supported})"
            ),
            Self::InvalidInstanceId(err) => write!(f, "invalid saved instance ID: {err}"),
            Self::Inventory(err) => write!(f, "invalid saved inventory: {err}"),
            Self::Equipment(err) => write!(f, "invalid saved equipment: {err}"),
            Self::Item(err) => write!(f, "invalid saved item: {err}"),
            Self::UnknownItemDefinition(id) => {
                write!(f, "save references unknown item definition '{id}'")
            }
            Self::InvalidModifierReference(id) => {
                write!(f, "save references unknown or incompatible modifier '{id}'")
            }
            Self::DuplicateInstanceId(id) => {
                write!(f, "save contains duplicate item instance ID {id}")
            }
            Self::Progression(err) => write!(f, "invalid saved progression: {err}"),
            Self::Campaign(err) => write!(f, "invalid saved campaign state: {err}"),
            Self::InvalidHealth(err) => write!(f, "invalid saved player health: {err}"),
            Self::InvalidPosition => write!(f, "saved player position is non-finite or blocked"),
            Self::InvalidCraftingSequence => write!(f, "saved crafting sequence must be non-zero"),
            Self::Replay(err) => write!(f, "invalid saved Echo replay state: {err}"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Explicitly migrates a Phase 4 [`SaveFileV1`] snapshot into a Phase 5 [`SaveFileV2`] snapshot.
pub fn migrate_v1_to_v2(v1: SaveFileV1) -> Result<SaveFileV2, SaveError> {
    if v1.schema_version != 1 {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: v1.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(SaveFileV2 {
        schema_version: 2,
        next_item_instance_id: v1.next_item_instance_id,
        inventory_slots: v1.inventory_slots,
        equipment: v1.equipment,
        progression: SavedProgression::default(),
        player_current_health: v1.player_current_health,
        player_position: v1.player_position,
    })
}

/// Explicitly migrates schema `2` to schema `3` with an empty historical reward ledger.
pub fn migrate_v2_to_v3(v2: SaveFileV2) -> Result<SaveFileV3, SaveError> {
    if v2.schema_version != 2 {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: v2.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(v2.into())
}

/// Explicitly migrates schema `3` to schema `4`, seeding initial campaign state and reconciling
/// any fully cleared encounters implied by `paid_enemy_xp`.
pub fn migrate_v3_to_v4(v3: SaveFileV3) -> Result<SaveFileV4, SaveError> {
    if v3.schema_version != 3 {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: v3.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(v3.into())
}

/// Converts a legacy V4 snapshot into V5 with default Phase 7 crafting/replay state.
pub fn migrate_v4_to_v5(v4: SaveFileV4) -> Result<SaveFileV5, SaveError> {
    if v4.schema_version != 4 {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: v4.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(SaveFileV5 {
        schema_version: SAVE_SCHEMA_VERSION,
        next_item_instance_id: v4.next_item_instance_id,
        inventory_slots: v4.inventory_slots,
        equipment: v4.equipment,
        progression: v4.progression,
        paid_enemy_xp: v4.paid_enemy_xp,
        campaign: v4.campaign,
        player_current_health: v4.player_current_health,
        player_position: v4.player_position,
        crafting_sequence: 1,
        replay: ReplayState::default(),
    })
}

/// Conversion contract used by restoration so callers may provide current V5 or legacy V4.
pub trait IntoSaveFileV5 {
    fn into_save_file_v5(self) -> Result<SaveFileV5, SaveError>;
}

impl IntoSaveFileV5 for SaveFileV5 {
    fn into_save_file_v5(self) -> Result<SaveFileV5, SaveError> {
        if self.schema_version != SAVE_SCHEMA_VERSION {
            return Err(SaveError::UnsupportedSchemaVersion {
                found: self.schema_version,
                supported: SAVE_SCHEMA_VERSION,
            });
        }
        Ok(self)
    }
}

impl IntoSaveFileV5 for SaveFileV4 {
    fn into_save_file_v5(self) -> Result<SaveFileV5, SaveError> {
        migrate_v4_to_v5(self)
    }
}

/// Validates a current V5 envelope or migrates a legacy V4 envelope.
pub fn migrate_save_to_current(save: impl IntoSaveFileV5) -> Result<SaveFileV5, SaveError> {
    save.into_save_file_v5()
}

/// Parses raw RON save text (V1 through V5) and migrates cleanly to SaveFileV5.
pub fn parse_and_migrate_save_ron(raw: &str) -> Result<SaveFileV5, SaveError> {
    let header: SaveVersionHeader =
        ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
    match header.schema_version {
        5 => ron::from_str::<SaveFileV5>(raw)
            .map_err(|err| SaveError::MalformedFormat(err.to_string())),
        4 => {
            let v4: SaveFileV4 =
                ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
            migrate_v4_to_v5(v4)
        }
        3 => {
            let v3: SaveFileV3 =
                ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
            migrate_v4_to_v5(migrate_v3_to_v4(v3)?)
        }
        2 => {
            let v2: SaveFileV2 =
                ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
            migrate_v4_to_v5(migrate_v3_to_v4(migrate_v2_to_v3(v2)?)?)
        }
        1 => {
            let v1: SaveFileV1 =
                ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
            migrate_v4_to_v5(migrate_v3_to_v4(migrate_v2_to_v3(migrate_v1_to_v2(v1)?)?)?)
        }
        other => Err(SaveError::UnsupportedSchemaVersion {
            found: other,
            supported: SAVE_SCHEMA_VERSION,
        }),
    }
}

/// Captures live runtime domain state into a Phase 4 [`SaveFileV1`] DTO (for tests and tooling).
#[must_use]
pub fn to_save_file_v1(
    id_generator: ItemInstanceIdGenerator,
    inventory: &Inventory,
    equipment: &EquipmentState,
    health: &Health,
    position: PlanarPoint,
) -> SaveFileV1 {
    let (inventory_slots, saved_eq) = encode_items(inventory, equipment);
    SaveFileV1 {
        schema_version: 1,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        player_current_health: health.current(),
        player_position: [position.x, position.z],
    }
}

/// Captures live runtime domain state including progression into a [`SaveFileV2`] DTO.
#[must_use]
pub fn to_save_file_v2(
    id_generator: ItemInstanceIdGenerator,
    inventory: &Inventory,
    equipment: &EquipmentState,
    progression: &CharacterProgression,
    health: &Health,
    position: PlanarPoint,
) -> SaveFileV2 {
    let (inventory_slots, saved_eq) = encode_items(inventory, equipment);
    SaveFileV2 {
        schema_version: 2,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        progression: SavedProgression::from_domain(progression),
        player_current_health: health.current(),
        player_position: [position.x, position.z],
    }
}

/// Captures runtime state and the persistent enemy XP reward ledger in a schema-3 DTO (for migration tests).
#[must_use]
pub fn to_save_file_v3(
    id_generator: ItemInstanceIdGenerator,
    inventory: &Inventory,
    equipment: &EquipmentState,
    progression: &CharacterProgression,
    paid_enemy_xp: &BTreeSet<EnemySpawnId>,
    health: &Health,
    position: PlanarPoint,
) -> SaveFileV3 {
    let (inventory_slots, saved_eq) = encode_items(inventory, equipment);
    SaveFileV3 {
        schema_version: 3,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        progression: SavedProgression::from_domain(progression),
        paid_enemy_xp: paid_enemy_xp.clone(),
        player_current_health: health.current(),
        player_position: [position.x, position.z],
    }
}

/// Captures complete Phase 6 runtime state into the authoritative schema-4 DTO.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn to_save_file_v4(
    id_generator: ItemInstanceIdGenerator,
    inventory: &Inventory,
    equipment: &EquipmentState,
    progression: &CharacterProgression,
    paid_enemy_xp: &BTreeSet<EnemySpawnId>,
    campaign: &CampaignRuntimeState,
    health: &Health,
    position: PlanarPoint,
) -> SaveFileV4 {
    let (inventory_slots, saved_eq) = encode_items(inventory, equipment);
    SaveFileV4 {
        schema_version: 4,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        progression: SavedProgression::from_domain(progression),
        paid_enemy_xp: paid_enemy_xp.clone(),
        campaign: SavedCampaignState::from_domain(campaign),
        player_current_health: health.current(),
        player_position: [position.x, position.z],
    }
}

/// Captures all current gameplay progression plus Phase 7 crafting/replay state.
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn to_save_file_v5(
    id_generator: ItemInstanceIdGenerator,
    inventory: &Inventory,
    equipment: &EquipmentState,
    progression: &CharacterProgression,
    paid_enemy_xp: &BTreeSet<EnemySpawnId>,
    campaign: &CampaignRuntimeState,
    health: &Health,
    position: PlanarPoint,
    crafting_sequence: u64,
    replay: &ReplayState,
) -> SaveFileV5 {
    let (inventory_slots, saved_eq) = encode_items(inventory, equipment);
    SaveFileV5 {
        schema_version: SAVE_SCHEMA_VERSION,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        progression: SavedProgression::from_domain(progression),
        paid_enemy_xp: paid_enemy_xp.clone(),
        campaign: SavedCampaignState::from_domain(campaign),
        player_current_health: health.current(),
        player_position: [position.x, position.z],
        crafting_sequence,
        replay: replay.clone(),
    }
}

fn encode_items(
    inventory: &Inventory,
    equipment: &EquipmentState,
) -> (Vec<SavedInventorySlot>, SavedEquipment) {
    let inventory_slots = inventory
        .iter_slots()
        .filter_map(|(slot, item)| {
            item.map(|instance| SavedInventorySlot {
                slot,
                item: SavedItemInstance::from_domain(instance),
            })
        })
        .collect();

    let saved_eq = SavedEquipment {
        weapon: equipment
            .get(EquipmentSlot::Weapon)
            .map(SavedItemInstance::from_domain),
        armor: equipment
            .get(EquipmentSlot::Armor)
            .map(SavedItemInstance::from_domain),
        trinket: equipment
            .get(EquipmentSlot::Trinket)
            .map(SavedItemInstance::from_domain),
    };
    (inventory_slots, saved_eq)
}

/// Validates and converts a [`SaveFileV4`] DTO into atomic domain state without partial updates.
///
/// When `campaign_catalog` is provided, campaign references, objective DAG invariants,
/// active checkpoint ownership, and `player_position` walkability inside the destination zone's
/// [`NavGrid2d`] are strictly verified before returning success.
pub fn restore_from_save_file(
    raw_save: impl IntoSaveFileV5,
    item_catalog: &ItemCatalog,
    passive_catalog: &PassiveCatalog,
    campaign_catalog: Option<&CampaignCatalog>,
    base_stats: &BaseCharacterStats,
    external_mods: &ExternalStatModifiers,
    nav_grid: Option<&NavGrid2d>,
) -> Result<RestoredGameState, SaveError> {
    let save = migrate_save_to_current(raw_save)?;
    if save.crafting_sequence == 0 {
        return Err(SaveError::InvalidCraftingSequence);
    }
    save.replay.validate().map_err(SaveError::Replay)?;
    let mut id_generator = ItemInstanceIdGenerator::from_next_id(save.next_item_instance_id)
        .map_err(SaveError::InvalidInstanceId)?;

    let mut seen_ids = BTreeSet::new();
    let mut inventory =
        Inventory::with_capacity(INVENTORY_CAPACITY).map_err(SaveError::Inventory)?;
    for saved_slot in &save.inventory_slots {
        let instance = saved_slot.item.to_domain(item_catalog)?;
        if !seen_ids.insert(instance.instance_id) {
            return Err(SaveError::DuplicateInstanceId(instance.instance_id));
        }
        id_generator
            .advance_past(instance.instance_id)
            .map_err(SaveError::InvalidInstanceId)?;
        inventory
            .insert_at_empty(saved_slot.slot, instance, item_catalog)
            .map_err(SaveError::Inventory)?;
    }

    let mut equipment = EquipmentState::default();
    for (slot, saved_opt) in [
        (EquipmentSlot::Weapon, save.equipment.weapon.as_ref()),
        (EquipmentSlot::Armor, save.equipment.armor.as_ref()),
        (EquipmentSlot::Trinket, save.equipment.trinket.as_ref()),
    ] {
        let Some(saved_item) = saved_opt else {
            continue;
        };
        let instance = saved_item.to_domain(item_catalog)?;
        if !seen_ids.insert(instance.instance_id) {
            return Err(SaveError::DuplicateInstanceId(instance.instance_id));
        }
        id_generator
            .advance_past(instance.instance_id)
            .map_err(SaveError::InvalidInstanceId)?;
        equipment
            .set_slot_validated(slot, instance, item_catalog)
            .map_err(SaveError::Equipment)?;
    }

    let progression = save.progression.to_domain(passive_catalog)?;
    let progression_mods = progression.stat_modifiers(passive_catalog);
    let stats = aggregate_character_stats_with_progression(
        base_stats,
        &progression_mods,
        external_mods,
        &equipment,
        item_catalog,
    );
    let health = Health::from_parts(save.player_current_health, stats.max_health)
        .map_err(SaveError::InvalidHealth)?;

    let campaign = if let Some(catalog) = campaign_catalog {
        save.campaign.to_domain(catalog)?
    } else {
        CampaignRuntimeState {
            current_zone: save.campaign.current_zone,
            active_checkpoint: save.campaign.active_checkpoint,
            visited_zones: save.campaign.visited_zones,
            active_objectives: save.campaign.active_objectives,
            completed_objectives: save.campaign.completed_objectives,
            cleared_encounters: save.campaign.cleared_encounters,
            consumed_rewards: save.campaign.consumed_rewards,
        }
    };

    let pos = PlanarPoint::new(save.player_position[0], save.player_position[1]);
    if !pos.is_finite() {
        return Err(SaveError::InvalidPosition);
    }

    if let Some(catalog) = campaign_catalog {
        let zone_grid = catalog.nav_grid(&campaign.current_zone).ok_or_else(|| {
            SaveError::Campaign(CampaignError::UnknownZone(campaign.current_zone.clone()))
        })?;
        if !zone_grid.is_world_walkable(pos) {
            return Err(SaveError::InvalidPosition);
        }
    } else if let Some(grid) = nav_grid
        && !grid.is_world_walkable(pos)
    {
        return Err(SaveError::InvalidPosition);
    }

    Ok(RestoredGameState {
        crafting_sequence: save.crafting_sequence,
        replay: save.replay,
        id_generator,
        inventory,
        equipment,
        progression,
        paid_enemy_xp: save.paid_enemy_xp,
        campaign,
        health,
        position: pos,
    })
}

/// Parses raw RON save text (`V1`..=`V4`), migrates to V4, and restores state atomically.
pub fn restore_from_save_ron(
    raw_ron: &str,
    item_catalog: &ItemCatalog,
    passive_catalog: &PassiveCatalog,
    campaign_catalog: Option<&CampaignCatalog>,
    base_stats: &BaseCharacterStats,
    external_mods: &ExternalStatModifiers,
    nav_grid: Option<&NavGrid2d>,
) -> Result<RestoredGameState, SaveError> {
    let save_v5 = parse_and_migrate_save_ron(raw_ron)?;
    restore_from_save_file(
        save_v5,
        item_catalog,
        passive_catalog,
        campaign_catalog,
        base_stats,
        external_mods,
        nav_grid,
    )
}

impl SavedItemInstance {
    /// Converts a live domain [`ItemInstance`] into its explicit save DTO.
    #[must_use]
    pub fn from_domain(item: &ItemInstance) -> Self {
        Self {
            instance_id: item.instance_id.get(),
            definition_id: item.definition_id.clone(),
            rarity: item.rarity,
            quantity: item.quantity,
            rolled_modifiers: item
                .rolled_modifiers
                .iter()
                .map(|m| SavedRolledModifier {
                    mod_id: m.mod_id.clone(),
                    value: m.modifier.value,
                })
                .collect(),
        }
    }

    /// Validates and reconstructs a live [`ItemInstance`] from saved fields against `catalog`.
    pub fn to_domain(&self, catalog: &ItemCatalog) -> Result<ItemInstance, SaveError> {
        let instance_id =
            ItemInstanceId::new(self.instance_id).map_err(SaveError::InvalidInstanceId)?;
        let Some(def) = catalog.item(&self.definition_id) else {
            return Err(SaveError::UnknownItemDefinition(self.definition_id.clone()));
        };

        let mut rolled_modifiers = Vec::with_capacity(self.rolled_modifiers.len());
        for saved_mod in &self.rolled_modifiers {
            let Some(affix) = catalog.affix(&saved_mod.mod_id) else {
                return Err(SaveError::InvalidModifierReference(
                    saved_mod.mod_id.clone(),
                ));
            };
            if !affix.allowed_categories.contains(&def.category) {
                return Err(SaveError::InvalidModifierReference(
                    saved_mod.mod_id.clone(),
                ));
            }
            let mut modifier = affix.modifier;
            modifier.value = saved_mod.value;
            modifier.validate().map_err(SaveError::Item)?;
            rolled_modifiers.push(RolledModifier {
                mod_id: affix.id.clone(),
                display_name: affix.display_name.clone(),
                modifier,
            });
        }

        let instance = ItemInstance::new(
            instance_id,
            def,
            self.rarity,
            self.quantity,
            rolled_modifiers,
        )
        .map_err(SaveError::Item)?;
        catalog
            .validate_instance(&instance)
            .map_err(SaveError::Item)?;
        Ok(instance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::AttributeId;
    use crate::campaign::CampaignEvent;
    use crate::equipment::equip_from_inventory;

    #[test]
    fn save_v4_round_trip_preserves_campaign_objectives_checkpoint_and_rewards()
    -> Result<(), SaveError> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
        let campaign_catalog = CampaignCatalog::baseline_phase6();
        let mut id_gen = ItemInstanceIdGenerator::default();
        let mut inventory =
            Inventory::with_capacity(INVENTORY_CAPACITY).map_err(SaveError::Inventory)?;
        let mut equipment = EquipmentState::default();

        let cleaver_id =
            ItemDefinitionId::parse("item.iron_cleaver").map_err(|_| SaveError::InvalidPosition)?;
        let armor_id = ItemDefinitionId::parse("item.tattered_brigandine")
            .map_err(|_| SaveError::InvalidPosition)?;
        let mod_id = ModId::parse("mod.of_brutality").map_err(|_| SaveError::InvalidPosition)?;
        let affix = item_catalog
            .affix(&mod_id)
            .ok_or_else(|| SaveError::InvalidModifierReference(mod_id.clone()))?;

        let cleaver = ItemInstance::new(
            id_gen.allocate().map_err(SaveError::InvalidInstanceId)?,
            item_catalog
                .item(&cleaver_id)
                .ok_or(SaveError::UnknownItemDefinition(cleaver_id))?,
            ItemRarity::Magic,
            1,
            vec![RolledModifier {
                mod_id: affix.id.clone(),
                display_name: affix.display_name.clone(),
                modifier: affix.modifier,
            }],
        )
        .map_err(SaveError::Item)?;
        let armor = ItemInstance::new(
            id_gen.allocate().map_err(SaveError::InvalidInstanceId)?,
            item_catalog
                .item(&armor_id)
                .ok_or(SaveError::UnknownItemDefinition(armor_id))?,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(SaveError::Item)?;

        inventory
            .add_item(cleaver, &item_catalog)
            .map_err(SaveError::Inventory)?;
        inventory
            .add_item(armor, &item_catalog)
            .map_err(SaveError::Inventory)?;
        equip_from_inventory(&mut inventory, &mut equipment, &item_catalog, 1)
            .map_err(SaveError::Equipment)?;

        let mut progression = CharacterProgression::new();
        progression.award_xp(350).map_err(SaveError::Progression)?;
        progression
            .allocate_attribute(AttributeId::Might)
            .map_err(SaveError::Progression)?;
        progression
            .allocate_attribute(AttributeId::Vitality)
            .map_err(SaveError::Progression)?;
        let origin = PassiveNodeId::parse("passive.battle_origin")
            .map_err(|_| SaveError::InvalidPosition)?;
        progression
            .allocate_passive(&origin, &passive_catalog)
            .map_err(SaveError::Progression)?;

        let mut campaign = CampaignRuntimeState::new(&campaign_catalog);
        let enc_courtyard =
            EncounterId::parse("enc.courtyard_vanguard").map_err(|_| SaveError::InvalidPosition)?;
        let tr_to_ruins = crate::ids::TransitionId::parse("tr.courtyard_to_ruins")
            .map_err(|_| SaveError::InvalidPosition)?;
        let chk_ruins =
            CheckpointId::parse("chk.ruins_shrine").map_err(|_| SaveError::InvalidPosition)?;

        let _ = campaign.apply_event(
            &CampaignEvent::EncounterCleared(enc_courtyard.clone()),
            &campaign_catalog,
        );
        let _ = campaign
            .try_use_transition(
                &tr_to_ruins,
                PlanarPoint::new(0.0, -14.0),
                &campaign_catalog,
            )
            .map_err(SaveError::Campaign)?;
        let _ = campaign
            .activate_checkpoint(&chk_ruins, &campaign_catalog)
            .map_err(SaveError::Campaign)?;

        let health = Health::from_parts(132.5, 138.0).map_err(SaveError::InvalidHealth)?;
        let pos = PlanarPoint::new(-6.0, 11.5);
        let paid = BTreeSet::from([
            EnemySpawnId::parse("spawn.courtyard_ashen_stalker")
                .map_err(|_| SaveError::InvalidPosition)?,
            EnemySpawnId::parse("spawn.courtyard_ashen_mauler")
                .map_err(|_| SaveError::InvalidPosition)?,
        ]);
        let save = to_save_file_v4(
            id_gen,
            &inventory,
            &equipment,
            &progression,
            &paid,
            &campaign,
            &health,
            pos,
        );
        let encoded =
            ron::to_string(&save).map_err(|e| SaveError::MalformedFormat(e.to_string()))?;

        let restored = restore_from_save_ron(
            &encoded,
            &item_catalog,
            &passive_catalog,
            Some(&campaign_catalog),
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            None,
        )?;
        assert_eq!(restored.inventory, inventory);
        assert_eq!(restored.equipment, equipment);
        assert_eq!(restored.progression, progression);
        assert_eq!(restored.campaign, campaign);
        assert_eq!(
            restored.campaign.current_zone.as_str(),
            "zone.forgotten_ruins"
        );
        assert_eq!(restored.campaign.active_checkpoint, Some(chk_ruins));
        assert!(
            restored
                .campaign
                .cleared_encounters
                .contains(&enc_courtyard)
        );
        assert_eq!(restored.health.current(), 132.5);
        assert_eq!(restored.health.maximum(), 138.0);
        assert_eq!(restored.position, pos);
        assert_eq!(restored.id_generator.peek_next(), 3);
        assert_eq!(restored.paid_enemy_xp, paid);
        Ok(())
    }

    #[test]
    fn migrations_from_v1_v2_and_v3_upgrade_to_v4() -> Result<(), SaveError> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
        let campaign_catalog = CampaignCatalog::baseline_phase6();

        let health = Health::from_parts(95.0, 100.0).map_err(SaveError::InvalidHealth)?;
        let v1 = to_save_file_v1(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &health,
            PlanarPoint::new(0.0, 3.5),
        );
        let v1_ron = ron::to_string(&v1).map_err(|e| SaveError::MalformedFormat(e.to_string()))?;
        let restored_v1 = restore_from_save_ron(
            &v1_ron,
            &item_catalog,
            &passive_catalog,
            Some(&campaign_catalog),
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            None,
        )?;
        assert_eq!(
            restored_v1.campaign.current_zone.as_str(),
            "zone.phase0_test_ground"
        );
        assert!(restored_v1.paid_enemy_xp.is_empty());

        let v2 = to_save_file_v2(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &health,
            PlanarPoint::new(0.0, 3.5),
        );
        let v2_migrated = parse_and_migrate_save_ron(
            &ron::to_string(&v2).map_err(|e| SaveError::MalformedFormat(e.to_string()))?,
        )?;
        assert_eq!(v2_migrated.schema_version, 5);
        assert_eq!(v2_migrated.crafting_sequence, 1);
        assert_eq!(v2_migrated.replay, ReplayState::default());
        assert_eq!(
            v2_migrated.campaign.current_zone.as_str(),
            "zone.phase0_test_ground"
        );

        let paid = BTreeSet::from([
            EnemySpawnId::parse("spawn.courtyard_ashen_stalker")
                .map_err(|_| SaveError::InvalidPosition)?,
            EnemySpawnId::parse("spawn.courtyard_ashen_mauler")
                .map_err(|_| SaveError::InvalidPosition)?,
        ]);
        let v3 = to_save_file_v3(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &paid,
            &health,
            PlanarPoint::new(0.0, 3.5),
        );
        let v3_migrated = parse_and_migrate_save_ron(
            &ron::to_string(&v3).map_err(|e| SaveError::MalformedFormat(e.to_string()))?,
        )?;
        assert_eq!(v3_migrated.schema_version, 5);
        assert_eq!(v3_migrated.crafting_sequence, 1);
        assert_eq!(v3_migrated.replay, ReplayState::default());
        assert_eq!(v3_migrated.paid_enemy_xp, paid);
        assert!(
            v3_migrated.campaign.cleared_encounters.contains(
                &EncounterId::parse("enc.courtyard_vanguard")
                    .map_err(|_| SaveError::InvalidPosition)?
            )
        );
        let campaign = CampaignRuntimeState::new(&campaign_catalog);
        let v4 = to_save_file_v4(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &paid,
            &campaign,
            &health,
            PlanarPoint::new(0.0, 3.5),
        );
        let v4_migrated = parse_and_migrate_save_ron(
            &ron::to_string(&v4).map_err(|e| SaveError::MalformedFormat(e.to_string()))?,
        )?;
        assert_eq!(v4_migrated.schema_version, 5);
        assert_eq!(v4_migrated.paid_enemy_xp, paid);
        assert_eq!(v4_migrated.crafting_sequence, 1);

        let v5 = to_save_file_v5(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &paid,
            &campaign,
            &health,
            PlanarPoint::new(0.0, 3.5),
            17,
            &ReplayState::default(),
        );
        let v5_round_trip = parse_and_migrate_save_ron(
            &ron::to_string(&v5).map_err(|e| SaveError::MalformedFormat(e.to_string()))?,
        )?;
        assert_eq!(v5_round_trip, v5);
        Ok(())
    }

    #[test]
    fn rejects_bad_version_invalid_campaign_refs_and_blocked_zone_position() -> Result<(), SaveError>
    {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
        let campaign_catalog = CampaignCatalog::baseline_phase6();
        let campaign = CampaignRuntimeState::new(&campaign_catalog);
        let base_save = to_save_file_v4(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &BTreeSet::new(),
            &campaign,
            &Health::new(100.0).map_err(SaveError::InvalidHealth)?,
            PlanarPoint::new(0.0, 3.5),
        );

        let mut bad_ver = base_save.clone();
        bad_ver.schema_version = 99;
        assert!(matches!(
            restore_from_save_file(
                bad_ver,
                &item_catalog,
                &passive_catalog,
                Some(&campaign_catalog),
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::UnsupportedSchemaVersion {
                found: 99,
                supported: 5
            })
        ));

        let mut bad_zone = base_save.clone();
        bad_zone.campaign.current_zone =
            ZoneId::parse("zone.missing_realm").map_err(|_| SaveError::InvalidPosition)?;
        assert!(matches!(
            restore_from_save_file(
                bad_zone,
                &item_catalog,
                &passive_catalog,
                Some(&campaign_catalog),
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::Campaign(CampaignError::UnknownZone(_)))
        ));

        let mut bad_chk = base_save.clone();
        bad_chk.campaign.active_checkpoint =
            Some(CheckpointId::parse("chk.nonexistent").map_err(|_| SaveError::InvalidPosition)?);
        assert!(matches!(
            restore_from_save_file(
                bad_chk,
                &item_catalog,
                &passive_catalog,
                Some(&campaign_catalog),
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::Campaign(CampaignError::UnknownCheckpoint(_)))
        ));

        let mut blocked_pos = base_save.clone();
        // Central plinth at (0.0, 0.0) in courtyard is unwalkable.
        blocked_pos.player_position = [0.0, 0.0];
        assert!(matches!(
            restore_from_save_file(
                blocked_pos,
                &item_catalog,
                &passive_catalog,
                Some(&campaign_catalog),
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::InvalidPosition)
        ));

        let mut dup_id = base_save;
        let fake_item = SavedItemInstance {
            instance_id: 7,
            definition_id: ItemDefinitionId::parse("item.iron_cleaver")
                .map_err(|_| SaveError::InvalidPosition)?,
            rarity: ItemRarity::Normal,
            quantity: 1,
            rolled_modifiers: Vec::new(),
        };
        dup_id.inventory_slots.push(SavedInventorySlot {
            slot: 0,
            item: fake_item.clone(),
        });
        dup_id.equipment.weapon = Some(fake_item);
        assert!(matches!(
            restore_from_save_file(
                dup_id,
                &item_catalog,
                &passive_catalog,
                Some(&campaign_catalog),
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::DuplicateInstanceId(_))
        ));
        Ok(())
    }
}
