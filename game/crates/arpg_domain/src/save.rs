//! Explicit versioned save/load DTOs, schema migration (`SaveFileV1 -> SaveFileV3`),
//! and atomic state restoration validation.
//!
//! Per ADR-010, ADR-P022, and ADR-P027, persistence uses explicit versioned pure-domain DTOs
//! rather than direct ECS-world serialization. Uncollected courtyard world drops are transient
//! and are excluded from save files.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::attributes::Attributes;
use crate::combat::{CombatError, Health};
use crate::equipment::{EquipmentError, EquipmentState};
use crate::ids::{
    EnemySpawnId, InstanceIdError, ItemDefinitionId, ItemInstanceId, ItemInstanceIdGenerator,
    ModId, PassiveNodeId,
};
use crate::inventory::{INVENTORY_CAPACITY, Inventory, InventoryError};
use crate::item::{EquipmentSlot, ItemCatalog, ItemError, ItemInstance, ItemRarity, RolledModifier};
use crate::navigation::{NavGrid2d, PlanarPoint};
use crate::passives::PassiveCatalog;
use crate::progression::{CharacterProgression, ProgressionError};
use crate::stats::{
    BaseCharacterStats, ExternalStatModifiers, aggregate_character_stats_with_progression,
};

/// Current explicit save schema version.
pub const SAVE_SCHEMA_VERSION: u32 = 3;

#[derive(Deserialize)]
struct SaveVersionHeader {
    schema_version: u32,
}

/// Phase 4 explicit versioned save DTO (`schema_version = 1`), retained for migration to [`SaveFileV2`].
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
    /// Schema version (2).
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
    /// Player planar world coordinates (x, z).
    pub player_position: [f32; 2],
}

/// Current schema-3 save DTO including the persistent enemy XP reward ledger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV3 {
    /// Schema version (3).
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
    /// Player planar world coordinates (x, z).
    pub player_position: [f32; 2],
}

impl From<SaveFileV2> for SaveFileV3 {
    fn from(v2: SaveFileV2) -> Self {
        Self {
            schema_version: SAVE_SCHEMA_VERSION,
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

/// Serialized character progression snapshot inside [`SaveFileV2`].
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
            allocated_passive_nodes: progression
                .allocated_passives()
                .iter()
                .cloned()
                .collect(),
            available_passive_points: progression.available_passive_points(),
        }
    }

    /// Validates and reconstructs live [`CharacterProgression`] against `passive_catalog`.
    pub fn to_domain(&self, passive_catalog: &PassiveCatalog) -> Result<CharacterProgression, SaveError> {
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

/// Serialized `(slot, item)` pair inside [`SaveFileV1`] / [`SaveFileV2`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedInventorySlot {
    /// Zero-based slot index inside `0..INVENTORY_CAPACITY`.
    pub slot: usize,
    /// Saved item instance.
    pub item: SavedItemInstance,
}

/// Serialized equipment slots inside [`SaveFileV1`] / [`SaveFileV2`].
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

/// Validated runtime snapshot extracted from [`SaveFileV3`] (migrated from [`SaveFileV1`] or [`SaveFileV2`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredGameState {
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
    /// Reconstructed player health clamped against effective equipped + progression max health.
    pub health: Health,
    /// Validated walkable planar player position.
    pub position: PlanarPoint,
}

/// Errors produced when parsing, migrating, or restoring save files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// RON save file failed syntax or field deserialization.
    MalformedFormat(String),
    /// Save schema version is unsupported (not one of the supported versions 1, 2, or 3).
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
    /// Saved player health failed finite/bounds validation.
    InvalidHealth(CombatError),
    /// Saved player position was non-finite or unwalkable on [`NavGrid2d`].
    InvalidPosition,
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
            Self::InvalidHealth(err) => write!(f, "invalid saved player health: {err}"),
            Self::InvalidPosition => write!(f, "saved player position is non-finite or blocked"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Explicitly migrates a Phase 4 [`SaveFileV1`] snapshot into a Phase 5 [`SaveFileV2`] snapshot.
///
/// Preserves `next_item_instance_id`, inventory, equipment, health, and position while
/// initializing progression to Level `1` (`0` XP, baseline `5/5/5` attributes, empty passives).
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

/// Migrates schema 2 to schema 3 with an empty historical reward ledger.
pub fn migrate_v2_to_v3(v2: SaveFileV2) -> Result<SaveFileV3, SaveError> {
    if v2.schema_version != 2 {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: v2.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(v2.into())
}

/// Parses raw RON save text (V1, V2, or V3) and migrates cleanly to [`SaveFileV3`].
pub fn parse_and_migrate_save_ron(raw: &str) -> Result<SaveFileV3, SaveError> {
    let header: SaveVersionHeader =
        ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
    match header.schema_version {
        SAVE_SCHEMA_VERSION => {
            ron::from_str::<SaveFileV3>(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))
        }
        2 => {
            let v2: SaveFileV2 =
                ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
            migrate_v2_to_v3(v2)
        }
        1 => {
            let v1: SaveFileV1 =
                ron::from_str(raw).map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
            migrate_v2_to_v3(migrate_v1_to_v2(v1)?)
        }
        other => Err(SaveError::UnsupportedSchemaVersion {
            found: other,
            supported: SAVE_SCHEMA_VERSION,
        }),
    }
}

/// Explicitly validates a [`SaveFileV3`] envelope against `SAVE_SCHEMA_VERSION`.
pub fn migrate_save_to_current(save: SaveFileV3) -> Result<SaveFileV3, SaveError> {
    if save.schema_version != SAVE_SCHEMA_VERSION {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: save.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(save)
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

/// Captures live runtime domain state including progression into an explicit [`SaveFileV2`] DTO.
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

/// Captures runtime state and the persistent enemy XP reward ledger in a schema-3 DTO.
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
        schema_version: SAVE_SCHEMA_VERSION,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        progression: SavedProgression::from_domain(progression),
        paid_enemy_xp: paid_enemy_xp.clone(),
        player_current_health: health.current(),
        player_position: [position.x, position.z],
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

/// Validates and converts a [`SaveFileV3`] DTO into atomic domain state without partial updates.
pub fn restore_from_save_file(
    raw_save: SaveFileV3,
    item_catalog: &ItemCatalog,
    passive_catalog: &PassiveCatalog,
    base_stats: &BaseCharacterStats,
    external_mods: &ExternalStatModifiers,
    nav_grid: Option<&NavGrid2d>,
) -> Result<RestoredGameState, SaveError> {
    let save = migrate_save_to_current(raw_save)?;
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

    let pos = PlanarPoint::new(save.player_position[0], save.player_position[1]);
    if !pos.is_finite() {
        return Err(SaveError::InvalidPosition);
    }
    if let Some(grid) = nav_grid
        && !grid.is_world_walkable(pos)
    {
        return Err(SaveError::InvalidPosition);
    }

    Ok(RestoredGameState {
        id_generator,
        inventory,
        equipment,
        progression,
        paid_enemy_xp: save.paid_enemy_xp,
        health,
        position: pos,
    })
}

/// Parses raw RON save text (`V1`, `V2`, or `V3`), migrates to current version, and restores atomically.
pub fn restore_from_save_ron(
    raw_ron: &str,
    item_catalog: &ItemCatalog,
    passive_catalog: &PassiveCatalog,
    base_stats: &BaseCharacterStats,
    external_mods: &ExternalStatModifiers,
    nav_grid: Option<&NavGrid2d>,
) -> Result<RestoredGameState, SaveError> {
    let save_v3 = parse_and_migrate_save_ron(raw_ron)?;
    restore_from_save_file(
        save_v3,
        item_catalog,
        passive_catalog,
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
    use crate::equipment::equip_from_inventory;
    use crate::navigation::NavGridConfig;

    #[test]
    fn save_v3_round_trip_preserves_progression_inventory_equipment_health_and_reward_ledger()
    -> Result<(), SaveError> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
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
                .ok_or_else(|| SaveError::UnknownItemDefinition(cleaver_id.clone()))?,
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
                .ok_or_else(|| SaveError::UnknownItemDefinition(armor_id.clone()))?,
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
        progression
            .award_xp(350)
            .map_err(SaveError::Progression)?; // Level 3 with 50/300 XP, 4 attr pts, 2 passive pts.
        progression
            .allocate_attribute(AttributeId::Might)
            .map_err(SaveError::Progression)?;
        progression
            .allocate_attribute(AttributeId::Vitality)
            .map_err(SaveError::Progression)?; // +8 max HP
        let origin = PassiveNodeId::parse("passive.battle_origin")
            .map_err(|_| SaveError::InvalidPosition)?;
        progression
            .allocate_passive(&origin, &passive_catalog)
            .map_err(SaveError::Progression)?; // +10 max HP

        // Base 100 + Brigandine 20 + Vitality 8 + Battle Origin 10 = 138.0 max HP.
        let health = Health::from_parts(132.5, 138.0).map_err(SaveError::InvalidHealth)?;
        let pos = PlanarPoint::new(1.5, -2.5);
        let paid = BTreeSet::from([
            EnemySpawnId::parse("spawn.courtyard_ashen_stalker")
                .map_err(|_| SaveError::InvalidPosition)?,
        ]);
        let save = to_save_file_v3(
            id_gen, &inventory, &equipment, &progression, &paid, &health, pos,
        );
        let encoded =
            ron::to_string(&save).map_err(|e| SaveError::MalformedFormat(e.to_string()))?;

        let Ok(cfg) = NavGridConfig::square_centered(32.0, 0.5, 0.45, 4.0) else {
            return Err(SaveError::InvalidPosition);
        };
        let Ok(grid) = NavGrid2d::new(cfg, Vec::new()) else {
            return Err(SaveError::InvalidPosition);
        };

        let restored = restore_from_save_ron(
            &encoded,
            &item_catalog,
            &passive_catalog,
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            Some(&grid),
        )?;
        assert_eq!(restored.inventory, inventory);
        assert_eq!(restored.equipment, equipment);
        assert_eq!(restored.progression, progression);
        assert_eq!(restored.health.current(), 132.5);
        assert_eq!(restored.health.maximum(), 138.0);
        assert_eq!(restored.position, pos);
        assert_eq!(restored.id_generator.peek_next(), 3);
        assert_eq!(restored.paid_enemy_xp, paid);
        Ok(())
    }

    #[test]
    fn phase4_save_v1_migrates_cleanly_to_save_v2_level1_baseline() -> Result<(), SaveError> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
        let mut id_gen = ItemInstanceIdGenerator::default();
        let mut inventory =
            Inventory::with_capacity(INVENTORY_CAPACITY).map_err(SaveError::Inventory)?;
        let mut equipment = EquipmentState::default();

        let armor_id = ItemDefinitionId::parse("item.tattered_brigandine")
            .map_err(|_| SaveError::InvalidPosition)?;
        let armor = ItemInstance::new(
            id_gen.allocate().map_err(SaveError::InvalidInstanceId)?,
            item_catalog
                .item(&armor_id)
                .ok_or_else(|| SaveError::UnknownItemDefinition(armor_id))?,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(SaveError::Item)?;
        inventory
            .add_item(armor, &item_catalog)
            .map_err(SaveError::Inventory)?;
        equip_from_inventory(&mut inventory, &mut equipment, &item_catalog, 0)
            .map_err(SaveError::Equipment)?;

        let health = Health::from_parts(95.0, 120.0).map_err(SaveError::InvalidHealth)?;
        let v1 = to_save_file_v1(id_gen, &inventory, &equipment, &health, PlanarPoint::new(0.0, 3.5));
        let v1_ron = ron::to_string(&v1).map_err(|e| SaveError::MalformedFormat(e.to_string()))?;

        let restored = restore_from_save_ron(
            &v1_ron,
            &item_catalog,
            &passive_catalog,
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            None,
        )?;
        assert_eq!(restored.progression, CharacterProgression::new());
        assert_eq!(restored.equipment, equipment);
        assert_eq!(restored.health.current(), 95.0);
        assert_eq!(restored.health.maximum(), 120.0);
        assert_eq!(restored.id_generator.peek_next(), 2);
        assert!(restored.paid_enemy_xp.is_empty());
        Ok(())
    }

    #[test]
    fn schema_v2_migrates_to_v3_with_empty_reward_history() -> Result<(), SaveError> {
        let v2 = to_save_file_v2(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &Health::new(100.0).map_err(SaveError::InvalidHealth)?,
            PlanarPoint::ZERO,
        );
        let encoded = ron::to_string(&v2)
            .map_err(|err| SaveError::MalformedFormat(err.to_string()))?;
        let migrated = parse_and_migrate_save_ron(&encoded)?;
        assert_eq!(migrated.schema_version, 3);
        assert!(migrated.paid_enemy_xp.is_empty());
        Ok(())
    }

    #[test]
    fn rejects_bad_version_corrupt_ron_and_invalid_progression_fields() -> Result<(), SaveError> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
        let base_save = to_save_file_v3(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &CharacterProgression::new(),
            &BTreeSet::new(),
            &Health::new(100.0).map_err(SaveError::InvalidHealth)?,
            PlanarPoint::ZERO,
        );

        let mut bad_ver = base_save.clone();
        bad_ver.schema_version = 99;
        assert!(matches!(
            restore_from_save_file(
                bad_ver,
                &item_catalog,
                &passive_catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::UnsupportedSchemaVersion {
                found: 99,
                supported: 3
            })
        ));

        assert!(matches!(
            parse_and_migrate_save_ron("not valid ron syntax"),
            Err(SaveError::MalformedFormat(_))
        ));

        let mut bad_health = base_save.clone();
        bad_health.player_current_health = 250.0;
        assert!(matches!(
            restore_from_save_file(
                bad_health,
                &item_catalog,
                &passive_catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::InvalidHealth(_))
        ));

        let mut bad_points = base_save.clone();
        bad_points.progression.level = 2;
        bad_points.progression.available_attribute_points = 99;
        assert!(matches!(
            restore_from_save_file(
                bad_points,
                &item_catalog,
                &passive_catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::Progression(
                ProgressionError::AttributePointMismatch { .. }
            ))
        ));

        let mut bad_prereq = base_save.clone();
        bad_prereq.progression.level = 2;
        bad_prereq.progression.available_attribute_points = 2;
        bad_prereq.progression.allocated_passive_nodes = vec![
            PassiveNodeId::parse("passive.heavy_impact").map_err(|_| SaveError::InvalidPosition)?,
        ];
        assert!(matches!(
            restore_from_save_file(
                bad_prereq,
                &item_catalog,
                &passive_catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::Progression(ProgressionError::PrerequisiteNotMet { .. }))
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
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::DuplicateInstanceId(_))
        ));
        Ok(())
    }
}
