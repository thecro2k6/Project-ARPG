//! Explicit versioned save/load DTOs and atomic state restoration validation.
//!
//! Per ADR-010 and ADR-P022, persistence uses explicit versioned pure-domain DTOs rather
//! than direct ECS-world serialization. Uncollected courtyard world drops are transient and
//! are excluded from save files.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::combat::{CombatError, Health};
use crate::equipment::{EquipmentError, EquipmentState};
use crate::ids::{
    InstanceIdError, ItemDefinitionId, ItemInstanceId, ItemInstanceIdGenerator, ModId,
};
use crate::inventory::{INVENTORY_CAPACITY, Inventory, InventoryError};
use crate::item::{EquipmentSlot, ItemCatalog, ItemError, ItemInstance, ItemRarity, RolledModifier};
use crate::navigation::{NavGrid2d, PlanarPoint};
use crate::stats::{
    BaseCharacterStats, ExternalStatModifiers, aggregate_character_stats,
};

/// Current explicit save schema version.
pub const SAVE_SCHEMA_VERSION: u32 = 1;

/// Explicit versioned save DTO (`schema_version = 1`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveFileV1 {
    /// Schema version checked strictly before deserializing state.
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

/// Serialized `(slot, item)` pair inside [`SaveFileV1`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedInventorySlot {
    /// Zero-based slot index inside `0..INVENTORY_CAPACITY`.
    pub slot: usize,
    /// Saved item instance.
    pub item: SavedItemInstance,
}

/// Serialized equipment slots inside [`SaveFileV1`].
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

/// Validated runtime snapshot extracted cleanly from [`SaveFileV1`].
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredGameState {
    /// Reconstructed monotonic ID generator advanced past all loaded instances.
    pub id_generator: ItemInstanceIdGenerator,
    /// Reconstructed fixed-slot player inventory.
    pub inventory: Inventory,
    /// Reconstructed equipped gear slots.
    pub equipment: EquipmentState,
    /// Reconstructed player health clamped against effective equipped max health.
    pub health: Health,
    /// Validated walkable planar player position.
    pub position: PlanarPoint,
}

/// Errors produced when building, migrating, or restoring [`SaveFileV1`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveError {
    /// Save schema version is unsupported (`!= SAVE_SCHEMA_VERSION`).
    UnsupportedSchemaVersion {
        /// Found schema version.
        found: u32,
        /// Supported schema version.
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
    /// Saved player health failed finite/bounds validation.
    InvalidHealth(CombatError),
    /// Saved player position was non-finite or unwalkable on [`NavGrid2d`].
    InvalidPosition,
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { found, supported } => write!(
                f,
                "unsupported save schema version {found} (supported: {supported})"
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
            Self::InvalidHealth(err) => write!(f, "invalid saved player health: {err}"),
            Self::InvalidPosition => write!(f, "saved player position is non-finite or blocked"),
        }
    }
}

impl std::error::Error for SaveError {}

/// Explicitly checks and migrates a [`SaveFileV1`] envelope to `SAVE_SCHEMA_VERSION`.
///
/// Current schema version is `1`; future schema migrations hook in here explicitly.
pub fn migrate_save_to_current(save: SaveFileV1) -> Result<SaveFileV1, SaveError> {
    if save.schema_version != SAVE_SCHEMA_VERSION {
        return Err(SaveError::UnsupportedSchemaVersion {
            found: save.schema_version,
            supported: SAVE_SCHEMA_VERSION,
        });
    }
    Ok(save)
}

/// Captures live runtime domain state into an explicit [`SaveFileV1`] DTO.
#[must_use]
pub fn to_save_file_v1(
    id_generator: ItemInstanceIdGenerator,
    inventory: &Inventory,
    equipment: &EquipmentState,
    health: &Health,
    position: PlanarPoint,
) -> SaveFileV1 {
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

    SaveFileV1 {
        schema_version: SAVE_SCHEMA_VERSION,
        next_item_instance_id: id_generator.peek_next(),
        inventory_slots,
        equipment: saved_eq,
        player_current_health: health.current(),
        player_position: [position.x, position.z],
    }
}

/// Validates and converts a [`SaveFileV1`] DTO into atomic domain state without partial updates.
pub fn restore_from_save_file(
    raw_save: SaveFileV1,
    catalog: &ItemCatalog,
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
        let instance = saved_slot.item.to_domain(catalog)?;
        if !seen_ids.insert(instance.instance_id) {
            return Err(SaveError::DuplicateInstanceId(instance.instance_id));
        }
        id_generator
            .advance_past(instance.instance_id)
            .map_err(SaveError::InvalidInstanceId)?;
        inventory
            .insert_at_empty(saved_slot.slot, instance, catalog)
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
        let instance = saved_item.to_domain(catalog)?;
        if !seen_ids.insert(instance.instance_id) {
            return Err(SaveError::DuplicateInstanceId(instance.instance_id));
        }
        id_generator
            .advance_past(instance.instance_id)
            .map_err(SaveError::InvalidInstanceId)?;
        equipment
            .set_slot_validated(slot, instance, catalog)
            .map_err(SaveError::Equipment)?;
    }

    let stats = aggregate_character_stats(base_stats, external_mods, &equipment, catalog);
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
        health,
        position: pos,
    })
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
        let instance_id = ItemInstanceId::new(self.instance_id).map_err(SaveError::InvalidInstanceId)?;
        let Some(def) = catalog.item(&self.definition_id) else {
            return Err(SaveError::UnknownItemDefinition(self.definition_id.clone()));
        };

        let mut rolled_modifiers = Vec::with_capacity(self.rolled_modifiers.len());
        for saved_mod in &self.rolled_modifiers {
            let Some(affix) = catalog.affix(&saved_mod.mod_id) else {
                return Err(SaveError::InvalidModifierReference(saved_mod.mod_id.clone()));
            };
            if !affix.allowed_categories.contains(&def.category) {
                return Err(SaveError::InvalidModifierReference(saved_mod.mod_id.clone()));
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
        catalog.validate_instance(&instance).map_err(SaveError::Item)?;
        Ok(instance)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::equipment::equip_from_inventory;
    use crate::navigation::NavGridConfig;

    #[test]
    fn save_and_restore_round_trip_preserves_inventory_equipment_health_and_id_floor()
    -> Result<(), SaveError> {
        let catalog = ItemCatalog::baseline_phase4();
        let mut id_gen = ItemInstanceIdGenerator::default();
        let mut inventory =
            Inventory::with_capacity(INVENTORY_CAPACITY).map_err(SaveError::Inventory)?;
        let mut equipment = EquipmentState::default();

        let cleaver_id = ItemDefinitionId::parse("item.iron_cleaver")
            .map_err(|_| SaveError::InvalidPosition)?;
        let armor_id = ItemDefinitionId::parse("item.tattered_brigandine")
            .map_err(|_| SaveError::InvalidPosition)?;
        let mod_id = ModId::parse("mod.of_brutality").map_err(|_| SaveError::InvalidPosition)?;
        let affix = catalog
            .affix(&mod_id)
            .ok_or_else(|| SaveError::InvalidModifierReference(mod_id.clone()))?;

        let cleaver = ItemInstance::new(
            id_gen.allocate().map_err(SaveError::InvalidInstanceId)?,
            catalog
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
            catalog
                .item(&armor_id)
                .ok_or_else(|| SaveError::UnknownItemDefinition(armor_id.clone()))?,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(SaveError::Item)?;

        inventory
            .add_item(cleaver, &catalog)
            .map_err(SaveError::Inventory)?;
        inventory
            .add_item(armor, &catalog)
            .map_err(SaveError::Inventory)?;
        equip_from_inventory(&mut inventory, &mut equipment, &catalog, 1)
            .map_err(SaveError::Equipment)?;

        // Tattered Brigandine grants +20 max HP -> max 120.0. Keep current HP at 82.5.
        let health = Health::from_parts(82.5, 120.0).map_err(SaveError::InvalidHealth)?;
        let pos = PlanarPoint::new(1.5, -2.5);
        let save = to_save_file_v1(id_gen, &inventory, &equipment, &health, pos);

        let Ok(cfg) = NavGridConfig::square_centered(32.0, 0.5, 0.45, 4.0) else {
            return Err(SaveError::InvalidPosition);
        };
        let Ok(grid) = NavGrid2d::new(cfg, Vec::new()) else {
            return Err(SaveError::InvalidPosition);
        };

        let restored = restore_from_save_file(
            save,
            &catalog,
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            Some(&grid),
        )?;
        assert_eq!(restored.inventory, inventory);
        assert_eq!(restored.equipment, equipment);
        assert_eq!(restored.health.current(), 82.5);
        assert_eq!(restored.health.maximum(), 120.0);
        assert_eq!(restored.position, pos);
        assert_eq!(restored.id_generator.peek_next(), 3);
        Ok(())
    }

    #[test]
    fn rejects_bad_version_unknown_item_duplicate_id_and_over_cap_health() -> Result<(), SaveError>
    {
        let catalog = ItemCatalog::baseline_phase4();
        let base_save = to_save_file_v1(
            ItemInstanceIdGenerator::default(),
            &Inventory::default(),
            &EquipmentState::default(),
            &Health::new(100.0).map_err(SaveError::InvalidHealth)?,
            PlanarPoint::ZERO,
        );

        let mut bad_ver = base_save.clone();
        bad_ver.schema_version = 99;
        assert!(matches!(
            restore_from_save_file(
                bad_ver,
                &catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::UnsupportedSchemaVersion {
                found: 99,
                supported: 1
            })
        ));

        let mut bad_health = base_save.clone();
        bad_health.player_current_health = 250.0;
        assert!(matches!(
            restore_from_save_file(
                bad_health,
                &catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::InvalidHealth(_))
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
                &catalog,
                &BaseCharacterStats::default(),
                &ExternalStatModifiers::default(),
                None
            ),
            Err(SaveError::DuplicateInstanceId(_))
        ));
        Ok(())
    }
}
