//! Pure Rust equipment slots, atomic equip/swap/unequip rules, and item comparison.
//!
//! Zero Bevy dependencies; preserves ownership invariants across [`Inventory`] and [`EquipmentState`].

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::ItemInstanceId;
use crate::inventory::{Inventory, InventoryError};
use crate::item::{EquipmentSlot, ItemCatalog, ItemError, ItemInstance, StatId};

/// Equipped items across the 3 Phase 4 character slots.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EquipmentState {
    weapon: Option<ItemInstance>,
    armor: Option<ItemInstance>,
    trinket: Option<ItemInstance>,
}

impl EquipmentState {
    /// Returns the currently equipped item in `slot`, if any.
    #[must_use]
    pub const fn get(&self, slot: EquipmentSlot) -> Option<&ItemInstance> {
        match slot {
            EquipmentSlot::Weapon => self.weapon.as_ref(),
            EquipmentSlot::Armor => self.armor.as_ref(),
            EquipmentSlot::Trinket => self.trinket.as_ref(),
        }
    }

    /// Iterates `(EquipmentSlot, Option<&ItemInstance>)` in deterministic slot order.
    pub fn iter_slots(&self) -> impl Iterator<Item = (EquipmentSlot, Option<&ItemInstance>)> {
        EquipmentSlot::all()
            .into_iter()
            .map(|slot| (slot, self.get(slot)))
    }

    /// Returns `true` if `instance_id` is currently equipped in any slot.
    #[must_use]
    pub fn contains_instance_id(&self, instance_id: ItemInstanceId) -> bool {
        EquipmentSlot::all()
            .into_iter()
            .filter_map(|slot| self.get(slot))
            .any(|item| item.instance_id == instance_id)
    }

    /// Places `item` directly into `slot` after validating compatibility (for save restoration/tests).
    pub fn set_slot_validated(
        &mut self,
        slot: EquipmentSlot,
        item: ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<(), EquipmentError> {
        let Some(def) = catalog.item(&item.definition_id) else {
            return Err(EquipmentError::MissingDefinition);
        };
        catalog
            .validate_instance(&item)
            .map_err(EquipmentError::InvalidItem)?;
        if item.quantity != 1 {
            return Err(EquipmentError::StackSizeMustBeOne);
        }
        let Some(expected_slot) = def.equipment_slot() else {
            return Err(EquipmentError::NotEquippable);
        };
        if expected_slot != slot {
            return Err(EquipmentError::IncompatibleSlot {
                expected: expected_slot,
                attempted: slot,
            });
        }
        if self.contains_instance_id(item.instance_id) {
            return Err(EquipmentError::DuplicateInstanceId(item.instance_id));
        }

        let target = self.slot_mut(slot);
        if target.is_some() {
            return Err(EquipmentError::SlotAlreadyOccupied(slot));
        }
        *target = Some(item);
        Ok(())
    }

    /// Replaces an equipped item while preserving its instance identity and slot compatibility.
    pub fn replace_instance(
        &mut self,
        replacement: ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<EquipmentSlot, EquipmentError> {
        let definition = catalog
            .item(&replacement.definition_id)
            .ok_or(EquipmentError::MissingDefinition)?;
        catalog
            .validate_instance(&replacement)
            .map_err(EquipmentError::InvalidItem)?;
        if replacement.quantity != 1 {
            return Err(EquipmentError::StackSizeMustBeOne);
        }
        let slot = definition
            .equipment_slot()
            .ok_or(EquipmentError::NotEquippable)?;
        let current = self.get(slot).ok_or(EquipmentError::SlotEmpty(slot))?;
        if current.instance_id != replacement.instance_id {
            return Err(EquipmentError::DuplicateInstanceId(replacement.instance_id));
        }
        *self.slot_mut(slot) = Some(replacement);
        Ok(slot)
    }

    const fn slot_mut(&mut self, slot: EquipmentSlot) -> &mut Option<ItemInstance> {
        match slot {
            EquipmentSlot::Weapon => &mut self.weapon,
            EquipmentSlot::Armor => &mut self.armor,
            EquipmentSlot::Trinket => &mut self.trinket,
        }
    }
}

/// Result returned on successful [`equip_from_inventory`].
#[derive(Debug, Clone, PartialEq)]
pub struct EquipOutcome {
    /// Equipment slot that received the item.
    pub slot: EquipmentSlot,
    /// Instance ID of the newly equipped item.
    pub equipped_id: ItemInstanceId,
    /// Previously equipped item placed back into the vacated inventory slot, if any.
    pub displaced_item: Option<ItemInstance>,
}

/// Errors produced when equipping or unequipping items. Failed calls never mutate state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipmentError {
    /// Inventory interaction failed validation.
    Inventory(InventoryError),
    /// Item definition was missing from [`ItemCatalog`].
    MissingDefinition,
    /// Item violated instance invariants.
    InvalidItem(ItemError),
    /// Non-equippable item category (for example `Supply`) cannot be equipped.
    NotEquippable,
    /// Only single-unit items (`quantity == 1`) may occupy equipment slots.
    StackSizeMustBeOne,
    /// Item category does not match target slot.
    IncompatibleSlot {
        /// Slot required by item category.
        expected: EquipmentSlot,
        /// Slot requested.
        attempted: EquipmentSlot,
    },
    /// Target equipment slot already contained an item during direct insertion.
    SlotAlreadyOccupied(EquipmentSlot),
    /// Target equipment slot was empty when attempting unequip.
    SlotEmpty(EquipmentSlot),
    /// Inventory had no free slot available for unequipping.
    InventoryFull,
    /// Duplicate runtime [`ItemInstanceId`] detected across inventory and equipment.
    DuplicateInstanceId(ItemInstanceId),
}

impl fmt::Display for EquipmentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Inventory(err) => write!(f, "{err}"),
            Self::MissingDefinition => write!(f, "item definition missing from catalog"),
            Self::InvalidItem(err) => write!(f, "{err}"),
            Self::NotEquippable => write!(f, "item cannot be equipped"),
            Self::StackSizeMustBeOne => write!(f, "equipped item quantity must equal 1"),
            Self::IncompatibleSlot {
                expected,
                attempted,
            } => write!(
                f,
                "item requires {} slot (cannot equip in {})",
                expected.label(),
                attempted.label()
            ),
            Self::SlotAlreadyOccupied(slot) => {
                write!(f, "{} slot is already occupied", slot.label())
            }
            Self::SlotEmpty(slot) => write!(f, "{} slot is empty", slot.label()),
            Self::InventoryFull => write!(f, "inventory is full — cannot unequip"),
            Self::DuplicateInstanceId(id) => {
                write!(f, "duplicate item instance ID {id} across equipment")
            }
        }
    }
}

impl std::error::Error for EquipmentError {}

/// Atomically equips the item in `inventory_slot` into its compatible [`EquipmentSlot`].
///
/// If that equipment slot already holds an item, the previously equipped item is
/// swapped into `inventory_slot` so replacement succeeds even when `inventory` is full.
pub fn equip_from_inventory(
    inventory: &mut Inventory,
    equipment: &mut EquipmentState,
    catalog: &ItemCatalog,
    inventory_slot: usize,
) -> Result<EquipOutcome, EquipmentError> {
    let Some(candidate) = inventory.get(inventory_slot).cloned() else {
        if inventory_slot >= inventory.capacity() {
            return Err(EquipmentError::Inventory(InventoryError::SlotOutOfBounds {
                slot: inventory_slot,
                capacity: inventory.capacity(),
            }));
        }
        return Err(EquipmentError::Inventory(InventoryError::SlotEmpty(
            inventory_slot,
        )));
    };

    let Some(def) = catalog.item(&candidate.definition_id) else {
        return Err(EquipmentError::MissingDefinition);
    };
    catalog
        .validate_instance(&candidate)
        .map_err(EquipmentError::InvalidItem)?;
    if candidate.quantity != 1 {
        return Err(EquipmentError::StackSizeMustBeOne);
    }
    let Some(target_slot) = def.equipment_slot() else {
        return Err(EquipmentError::NotEquippable);
    };
    if equipment.contains_instance_id(candidate.instance_id) {
        return Err(EquipmentError::DuplicateInstanceId(candidate.instance_id));
    }

    let displaced = equipment.get(target_slot).cloned();
    if let Some(old_equipped) = displaced.clone()
        && inventory.contains_instance_id(old_equipped.instance_id)
    {
        return Err(EquipmentError::DuplicateInstanceId(
            old_equipped.instance_id,
        ));
    }

    // Perform atomic swap/move now that all preconditions succeeded.
    let item_to_equip = inventory
        .remove_at(inventory_slot)
        .map_err(EquipmentError::Inventory)?;
    let equipped_id = item_to_equip.instance_id;
    let old_in_slot = equipment.slot_mut(target_slot).replace(item_to_equip);
    if let Some(old_item) = old_in_slot {
        // Place displaced item back into the just-vacated inventory slot.
        if let Err(err) = inventory.insert_at_empty(inventory_slot, old_item.clone(), catalog) {
            // Rollback cleanly if invariant somehow broke.
            *equipment.slot_mut(target_slot) = Some(old_item);
            return Err(EquipmentError::Inventory(err));
        }
        return Ok(EquipOutcome {
            slot: target_slot,
            equipped_id,
            displaced_item: Some(old_item),
        });
    }

    Ok(EquipOutcome {
        slot: target_slot,
        equipped_id,
        displaced_item: None,
    })
}

/// Atomically unequips `slot` into the first free inventory slot.
///
/// Fails with [`EquipmentError::InventoryFull`] without modifying `equipment` if no slot is free.
pub fn unequip_to_inventory(
    inventory: &mut Inventory,
    equipment: &mut EquipmentState,
    catalog: &ItemCatalog,
    slot: EquipmentSlot,
) -> Result<ItemInstance, EquipmentError> {
    let Some(equipped) = equipment.get(slot).cloned() else {
        return Err(EquipmentError::SlotEmpty(slot));
    };
    if inventory.contains_instance_id(equipped.instance_id) {
        return Err(EquipmentError::DuplicateInstanceId(equipped.instance_id));
    }
    let Some(free_slot) = inventory.first_empty_slot() else {
        return Err(EquipmentError::InventoryFull);
    };

    inventory
        .insert_at_empty(free_slot, equipped.clone(), catalog)
        .map_err(EquipmentError::Inventory)?;
    *equipment.slot_mut(slot) = None;
    Ok(equipped)
}

/// Stat delta between a candidate item and the currently equipped item in its compatible slot.
#[derive(Debug, Clone, PartialEq)]
pub struct StatDelta {
    /// Stat being compared.
    pub stat: StatId,
    /// Value on the candidate item (`0.0` if absent).
    pub candidate_value: f32,
    /// Value on the currently equipped item (`0.0` if slot empty or absent).
    pub equipped_value: f32,
    /// `candidate_value - equipped_value`.
    pub delta: f32,
}

/// Comparison summary used by evaluation UI to inspect equippable items.
#[derive(Debug, Clone, PartialEq)]
pub struct ItemComparison {
    /// Target equipment slot (`None` if non-equippable).
    pub target_slot: Option<EquipmentSlot>,
    /// Name of currently equipped item in that slot, if any.
    pub currently_equipped_name: Option<String>,
    /// Non-zero stat deltas sorted deterministically by [`StatId`].
    pub deltas: Vec<StatDelta>,
}

/// Computes deterministic stat differences between `candidate` and the currently equipped item.
#[must_use]
pub fn compare_item_with_equipped(
    candidate: &ItemInstance,
    equipment: &EquipmentState,
    catalog: &ItemCatalog,
) -> ItemComparison {
    let Some(candidate_def) = catalog.item(&candidate.definition_id) else {
        return ItemComparison {
            target_slot: None,
            currently_equipped_name: None,
            deltas: Vec::new(),
        };
    };
    let target_slot = candidate_def.equipment_slot();
    let equipped_item = target_slot.and_then(|slot| equipment.get(slot));
    let equipped_name = equipped_item.and_then(|item| {
        catalog
            .item(&item.definition_id)
            .map(|def| item.display_name(def))
    });

    let mut candidate_totals: BTreeMap<StatId, f32> = BTreeMap::new();
    for m in candidate.combined_modifiers(candidate_def) {
        *candidate_totals.entry(m.stat).or_insert(0.0) += m.value;
    }

    let mut equipped_totals: BTreeMap<StatId, f32> = BTreeMap::new();
    if let Some(eq_item) = equipped_item
        && let Some(eq_def) = catalog.item(&eq_item.definition_id)
    {
        for m in eq_item.combined_modifiers(eq_def) {
            *equipped_totals.entry(m.stat).or_insert(0.0) += m.value;
        }
    }

    let mut deltas = Vec::new();
    for stat in StatId::all() {
        let c = candidate_totals.get(&stat).copied().unwrap_or(0.0);
        let e = equipped_totals.get(&stat).copied().unwrap_or(0.0);
        let diff = c - e;
        if c.abs() > 1e-5 || e.abs() > 1e-5 {
            deltas.push(StatDelta {
                stat,
                candidate_value: c,
                equipped_value: e,
                delta: diff,
            });
        }
    }

    ItemComparison {
        target_slot,
        currently_equipped_name: equipped_name,
        deltas,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ItemDefinitionId, ItemInstanceIdGenerator};
    use crate::item::ItemRarity;

    fn spawn_item(
        id_generator: &mut ItemInstanceIdGenerator,
        catalog: &ItemCatalog,
        def_id: &str,
    ) -> Result<ItemInstance, EquipmentError> {
        let Ok(parsed) = ItemDefinitionId::parse(def_id) else {
            return Err(EquipmentError::MissingDefinition);
        };
        let Some(def) = catalog.item(&parsed) else {
            return Err(EquipmentError::MissingDefinition);
        };
        let Ok(id) = id_generator.allocate() else {
            return Err(EquipmentError::NotEquippable);
        };
        ItemInstance::new(id, def, ItemRarity::Normal, 1, Vec::new())
            .map_err(EquipmentError::InvalidItem)
    }

    #[test]
    fn equip_swap_works_on_full_inventory_and_unequip_refuses_when_full()
    -> Result<(), EquipmentError> {
        let catalog = ItemCatalog::baseline_phase4();
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut inv = Inventory::with_capacity(2).map_err(EquipmentError::Inventory)?;
        let mut eq = EquipmentState::default();

        let cleaver = spawn_item(&mut id_generator, &catalog, "item.iron_cleaver")?;
        let maul = spawn_item(&mut id_generator, &catalog, "item.oak_maul")?;
        let band = spawn_item(&mut id_generator, &catalog, "item.ashen_band")?;
        let cleaver_id = cleaver.instance_id;
        let maul_id = maul.instance_id;

        inv.add_item(cleaver, &catalog)
            .map_err(EquipmentError::Inventory)?;
        let first_outcome = equip_from_inventory(&mut inv, &mut eq, &catalog, 0)?;
        assert_eq!(first_outcome.slot, EquipmentSlot::Weapon);
        assert_eq!(first_outcome.equipped_id, cleaver_id);
        assert!(first_outcome.displaced_item.is_none());

        // Fill inventory completely (both slots occupied).
        inv.add_item(maul, &catalog)
            .map_err(EquipmentError::Inventory)?;
        inv.add_item(band, &catalog)
            .map_err(EquipmentError::Inventory)?;
        assert_eq!(inv.free_slots(), 0);

        // Replacement swap succeeds cleanly even with 0 free inventory slots.
        let swap_outcome = equip_from_inventory(&mut inv, &mut eq, &catalog, 0)?;
        assert_eq!(swap_outcome.equipped_id, maul_id);
        assert_eq!(
            swap_outcome.displaced_item.as_ref().map(|i| i.instance_id),
            Some(cleaver_id)
        );
        assert_eq!(
            eq.get(EquipmentSlot::Weapon).map(|i| i.instance_id),
            Some(maul_id)
        );
        assert_eq!(inv.get(0).map(|i| i.instance_id), Some(cleaver_id));

        // Unequip while full must fail atomically without removing equipped maul.
        assert_eq!(
            unequip_to_inventory(&mut inv, &mut eq, &catalog, EquipmentSlot::Weapon),
            Err(EquipmentError::InventoryFull)
        );
        assert_eq!(
            eq.get(EquipmentSlot::Weapon).map(|i| i.instance_id),
            Some(maul_id)
        );
        Ok(())
    }

    #[test]
    fn non_equippable_supply_item_is_rejected_without_mutation() -> Result<(), EquipmentError> {
        let catalog = ItemCatalog::baseline_phase4();
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut inv = Inventory::with_capacity(2).map_err(EquipmentError::Inventory)?;
        let mut eq = EquipmentState::default();

        let shard = spawn_item(&mut id_generator, &catalog, "item.ashen_shard")?;
        let shard_id = shard.instance_id;
        inv.add_item(shard, &catalog)
            .map_err(EquipmentError::Inventory)?;

        assert_eq!(
            equip_from_inventory(&mut inv, &mut eq, &catalog, 0),
            Err(EquipmentError::NotEquippable)
        );
        assert_eq!(inv.get(0).map(|i| i.instance_id), Some(shard_id));
        assert!(eq.get(EquipmentSlot::Weapon).is_none());
        Ok(())
    }
}
