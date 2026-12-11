//! Pure Rust fixed-capacity slot inventory with atomic stack/move/split operations.
//!
//! Zero Bevy dependencies; enforces unique runtime [`ItemInstanceId`] ownership.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::ItemInstanceId;
use crate::item::{ItemCatalog, ItemError, ItemInstance};

/// Fixed inventory slot capacity for Phase 4 (`4 x 5` grid).
pub const INVENTORY_CAPACITY: usize = 20;

/// Errors returned by [`Inventory`] mutations without leaving partial state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryError {
    /// Requested slot index was outside `0..capacity`.
    SlotOutOfBounds {
        /// Provided slot index.
        slot: usize,
        /// Configured inventory capacity.
        capacity: usize,
    },
    /// Target slot was empty when an item was required.
    SlotEmpty(usize),
    /// Target slot was already occupied when an empty slot was required.
    SlotOccupied(usize),
    /// Inventory lacked space or stack room for the incoming item.
    Full,
    /// Item definition was missing from [`ItemCatalog`].
    MissingDefinition,
    /// Item violated instance invariants or mismatched catalog definition.
    InvalidItem(ItemError),
    /// Adding this item would duplicate an already-owned [`ItemInstanceId`].
    DuplicateInstanceId(ItemInstanceId),
    /// The requested material quantity is not present in inventory.
    InsufficientQuantity { requested: u32, available: u64 },
    /// No inventory slot contains the requested stable item identity.
    InstanceNotFound(ItemInstanceId),
    /// Stack split count was invalid (`0`, `>= source.quantity`, or non-stackable).
    InvalidSplitCount,
    /// Inventory capacity must be positive (`>= 1`).
    InvalidCapacity,
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SlotOutOfBounds { slot, capacity } => {
                write!(f, "inventory slot {slot} out of bounds (0..{capacity})")
            }
            Self::SlotEmpty(slot) => write!(f, "inventory slot {slot} is empty"),
            Self::SlotOccupied(slot) => write!(f, "inventory slot {slot} is already occupied"),
            Self::Full => write!(f, "inventory is full"),
            Self::MissingDefinition => write!(f, "item definition not found in catalog"),
            Self::InvalidItem(err) => write!(f, "invalid item for inventory: {err}"),
            Self::DuplicateInstanceId(id) => {
                write!(f, "duplicate item instance ID {id} in inventory")
            }
            Self::InsufficientQuantity {
                requested,
                available,
            } => write!(
                f,
                "insufficient item quantity (requested {requested}, available {available})"
            ),
            Self::InstanceNotFound(id) => {
                write!(f, "item instance {id} was not found in inventory")
            }
            Self::InvalidSplitCount => write!(f, "invalid stack split quantity"),
            Self::InvalidCapacity => write!(f, "inventory capacity must be >= 1"),
        }
    }
}

impl std::error::Error for InventoryError {}

/// Fixed-capacity slot inventory (`INVENTORY_CAPACITY = 20` default).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Inventory {
    slots: Vec<Option<ItemInstance>>,
}

impl Default for Inventory {
    fn default() -> Self {
        Self {
            slots: vec![None; INVENTORY_CAPACITY],
        }
    }
}

impl Inventory {
    /// Constructs an empty inventory with `capacity` slots (`>= 1`).
    pub fn with_capacity(capacity: usize) -> Result<Self, InventoryError> {
        if capacity == 0 {
            return Err(InventoryError::InvalidCapacity);
        }
        Ok(Self {
            slots: vec![None; capacity],
        })
    }

    /// Total number of slots in this inventory.
    #[must_use]
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Number of occupied slots.
    #[must_use]
    pub fn used_slots(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    /// Number of free slots.
    #[must_use]
    pub fn free_slots(&self) -> usize {
        self.capacity().saturating_sub(self.used_slots())
    }

    /// Index of the first unoccupied slot, if any.
    #[must_use]
    pub fn first_empty_slot(&self) -> Option<usize> {
        self.slots.iter().position(Option::is_none)
    }

    /// Returns the quantity of a supply definition across all matching stacks.
    #[must_use]
    pub fn quantity_of(&self, definition_id: &crate::ids::ItemDefinitionId) -> u64 {
        self.slots
            .iter()
            .flatten()
            .filter(|item| &item.definition_id == definition_id)
            .map(|item| u64::from(item.quantity))
            .sum()
    }

    /// Consumes an exact quantity across matching stacks. Failure never mutates inventory.
    pub fn consume_definition_quantity(
        &mut self,
        definition_id: &crate::ids::ItemDefinitionId,
        quantity: u32,
    ) -> Result<(), InventoryError> {
        let available = self.quantity_of(definition_id);
        if quantity == 0 || available < u64::from(quantity) {
            return Err(InventoryError::InsufficientQuantity {
                requested: quantity,
                available,
            });
        }
        let mut remaining = quantity;
        for slot in &mut self.slots {
            if let Some(item) = slot
                && &item.definition_id == definition_id
            {
                let consumed = item.quantity.min(remaining);
                item.quantity -= consumed;
                remaining -= consumed;
                if item.quantity == 0 {
                    *slot = None;
                }
                if remaining == 0 {
                    return Ok(());
                }
            }
        }
        Err(InventoryError::InsufficientQuantity {
            requested: quantity,
            available,
        })
    }

    /// Replaces an owned item while preserving its stable instance identity.
    pub fn replace_instance(
        &mut self,
        replacement: ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<(), InventoryError> {
        catalog
            .validate_instance(&replacement)
            .map_err(InventoryError::InvalidItem)?;
        let Some(slot) = self.slots.iter_mut().find(|entry| {
            entry
                .as_ref()
                .is_some_and(|item| item.instance_id == replacement.instance_id)
        }) else {
            return Err(InventoryError::InstanceNotFound(replacement.instance_id));
        };
        *slot = Some(replacement);
        Ok(())
    }

    /// Returns a reference to the item at `slot`, if valid and occupied.
    #[must_use]
    pub fn get(&self, slot: usize) -> Option<&ItemInstance> {
        self.slots.get(slot).and_then(Option::as_ref)
    }

    /// Iterates `(slot_index, Option<&ItemInstance>)` across all inventory slots.
    pub fn iter_slots(&self) -> impl Iterator<Item = (usize, Option<&ItemInstance>)> {
        self.slots
            .iter()
            .enumerate()
            .map(|(idx, item)| (idx, item.as_ref()))
    }

    /// Returns `true` if `instance_id` already exists in any inventory slot.
    #[must_use]
    pub fn contains_instance_id(&self, instance_id: ItemInstanceId) -> bool {
        self.slots
            .iter()
            .flatten()
            .any(|item| item.instance_id == instance_id)
    }

    /// Checks whether `item` can fit completely (stack merging + free slots) without mutating state.
    pub fn can_accept(
        &self,
        item: &ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<bool, InventoryError> {
        let Some(def) = catalog.item(&item.definition_id) else {
            return Err(InventoryError::MissingDefinition);
        };
        catalog
            .validate_instance(item)
            .map_err(InventoryError::InvalidItem)?;
        if self.contains_instance_id(item.instance_id) {
            return Err(InventoryError::DuplicateInstanceId(item.instance_id));
        }

        let mut remaining = item.quantity;
        if def.max_stack > 1 {
            for existing in self.slots.iter().flatten() {
                if existing.can_stack_with(item, def) {
                    let room = def.max_stack.saturating_sub(existing.quantity);
                    remaining = remaining.saturating_sub(room);
                    if remaining == 0 {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(self.first_empty_slot().is_some())
    }

    /// Atomically adds `item` (merging into compatible stacks first, then first free slot).
    ///
    /// Returns the primary destination slot index on success. On failure (including
    /// [`InventoryError::Full`]), state is guaranteed completely unchanged.
    pub fn add_item(
        &mut self,
        mut item: ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<usize, InventoryError> {
        if !self.can_accept(&item, catalog)? {
            return Err(InventoryError::Full);
        }
        let Some(def) = catalog.item(&item.definition_id) else {
            return Err(InventoryError::MissingDefinition);
        };

        let mut first_touched_slot: Option<usize> = None;
        if def.max_stack > 1 {
            for (idx, slot) in self.slots.iter_mut().enumerate() {
                if let Some(existing) = slot
                    && existing.can_stack_with(&item, def)
                    && existing.quantity < def.max_stack
                {
                    let transfer = (def.max_stack - existing.quantity).min(item.quantity);
                    existing.quantity += transfer;
                    item.quantity -= transfer;
                    first_touched_slot.get_or_insert(idx);
                    if item.quantity == 0 {
                        if let Some(slot_idx) = first_touched_slot {
                            return Ok(slot_idx);
                        }
                        return Err(InventoryError::Full);
                    }
                }
            }
        }

        let Some(empty_idx) = self.first_empty_slot() else {
            return Err(InventoryError::Full);
        };
        self.slots[empty_idx] = Some(item);
        Ok(first_touched_slot.unwrap_or(empty_idx))
    }

    /// Places `item` directly into an explicit empty `slot` (used by swaps and save restoration).
    pub fn insert_at_empty(
        &mut self,
        slot: usize,
        item: ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<(), InventoryError> {
        if slot >= self.slots.len() {
            return Err(InventoryError::SlotOutOfBounds {
                slot,
                capacity: self.slots.len(),
            });
        }
        if catalog.item(&item.definition_id).is_none() {
            return Err(InventoryError::MissingDefinition);
        }
        catalog
            .validate_instance(&item)
            .map_err(InventoryError::InvalidItem)?;
        if self.contains_instance_id(item.instance_id) {
            return Err(InventoryError::DuplicateInstanceId(item.instance_id));
        }
        if self.slots[slot].is_some() {
            return Err(InventoryError::SlotOccupied(slot));
        }
        self.slots[slot] = Some(item);
        Ok(())
    }

    /// Removes and returns the item stored at `slot`.
    pub fn remove_at(&mut self, slot: usize) -> Result<ItemInstance, InventoryError> {
        let Some(entry) = self.slots.get_mut(slot) else {
            return Err(InventoryError::SlotOutOfBounds {
                slot,
                capacity: self.slots.len(),
            });
        };
        entry.take().ok_or(InventoryError::SlotEmpty(slot))
    }

    /// Replaces the item in `slot` with `replacement`, returning the previous occupant.
    ///
    /// Used internally by atomic equipment replacement. Validates before mutating.
    pub fn replace_occupied(
        &mut self,
        slot: usize,
        replacement: ItemInstance,
        catalog: &ItemCatalog,
    ) -> Result<ItemInstance, InventoryError> {
        if slot >= self.slots.len() {
            return Err(InventoryError::SlotOutOfBounds {
                slot,
                capacity: self.slots.len(),
            });
        }
        if self.slots[slot].is_none() {
            return Err(InventoryError::SlotEmpty(slot));
        }
        if catalog.item(&replacement.definition_id).is_none() {
            return Err(InventoryError::MissingDefinition);
        }
        catalog
            .validate_instance(&replacement)
            .map_err(InventoryError::InvalidItem)?;
        if self.contains_instance_id(replacement.instance_id) {
            return Err(InventoryError::DuplicateInstanceId(replacement.instance_id));
        }
        match self.slots[slot].replace(replacement) {
            Some(old) => Ok(old),
            None => Err(InventoryError::SlotEmpty(slot)),
        }
    }

    /// Moves an item from `from_slot` to `to_slot`, merging compatible stacks or swapping.
    pub fn move_or_merge(
        &mut self,
        from_slot: usize,
        to_slot: usize,
        catalog: &ItemCatalog,
    ) -> Result<(), InventoryError> {
        if from_slot >= self.slots.len() {
            return Err(InventoryError::SlotOutOfBounds {
                slot: from_slot,
                capacity: self.slots.len(),
            });
        }
        if to_slot >= self.slots.len() {
            return Err(InventoryError::SlotOutOfBounds {
                slot: to_slot,
                capacity: self.slots.len(),
            });
        }
        if from_slot == to_slot {
            return if self.slots[from_slot].is_some() {
                Ok(())
            } else {
                Err(InventoryError::SlotEmpty(from_slot))
            };
        }

        let Some(source_ref) = self.slots[from_slot].as_ref() else {
            return Err(InventoryError::SlotEmpty(from_slot));
        };
        let Some(def) = catalog.item(&source_ref.definition_id) else {
            return Err(InventoryError::MissingDefinition);
        };

        if let Some(target_ref) = self.slots[to_slot].as_ref()
            && target_ref.can_stack_with(source_ref, def)
            && target_ref.quantity < def.max_stack
        {
            let room = def.max_stack - target_ref.quantity;
            let transfer = room.min(source_ref.quantity);
            if let Some(target_mut) = self.slots[to_slot].as_mut() {
                target_mut.quantity += transfer;
            }
            if let Some(source_mut) = self.slots[from_slot].as_mut() {
                source_mut.quantity -= transfer;
                if source_mut.quantity == 0 {
                    self.slots[from_slot] = None;
                }
            }
            return Ok(());
        }

        self.slots.swap(from_slot, to_slot);
        Ok(())
    }

    /// Splits `split_quantity` items from `from_slot` into an empty `to_slot`, issuing `new_instance_id`.
    pub fn split_stack(
        &mut self,
        from_slot: usize,
        to_slot: usize,
        split_quantity: u32,
        new_instance_id: ItemInstanceId,
        catalog: &ItemCatalog,
    ) -> Result<(), InventoryError> {
        if from_slot >= self.slots.len() {
            return Err(InventoryError::SlotOutOfBounds {
                slot: from_slot,
                capacity: self.slots.len(),
            });
        }
        if to_slot >= self.slots.len() {
            return Err(InventoryError::SlotOutOfBounds {
                slot: to_slot,
                capacity: self.slots.len(),
            });
        }
        if self.slots[to_slot].is_some() {
            return Err(InventoryError::SlotOccupied(to_slot));
        }
        if self.contains_instance_id(new_instance_id) {
            return Err(InventoryError::DuplicateInstanceId(new_instance_id));
        }
        let Some(source) = self.slots[from_slot].as_ref() else {
            return Err(InventoryError::SlotEmpty(from_slot));
        };
        let Some(def) = catalog.item(&source.definition_id) else {
            return Err(InventoryError::MissingDefinition);
        };
        if def.max_stack <= 1 || split_quantity == 0 || split_quantity >= source.quantity {
            return Err(InventoryError::InvalidSplitCount);
        }

        let mut split_item = source.clone();
        split_item.instance_id = new_instance_id;
        split_item.quantity = split_quantity;
        if let Some(source_mut) = self.slots[from_slot].as_mut() {
            source_mut.quantity -= split_quantity;
        }
        self.slots[to_slot] = Some(split_item);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ItemDefinitionId, ItemInstanceIdGenerator};
    use crate::item::ItemRarity;

    fn make_item(
        id_generator: &mut ItemInstanceIdGenerator,
        catalog: &ItemCatalog,
        def_id: &str,
        qty: u32,
    ) -> Result<ItemInstance, InventoryError> {
        let Ok(parsed) = ItemDefinitionId::parse(def_id) else {
            return Err(InventoryError::MissingDefinition);
        };
        let Some(def) = catalog.item(&parsed) else {
            return Err(InventoryError::MissingDefinition);
        };
        let Ok(id) = id_generator.allocate() else {
            return Err(InventoryError::InvalidCapacity);
        };
        ItemInstance::new(id, def, ItemRarity::Normal, qty, Vec::new())
            .map_err(InventoryError::InvalidItem)
    }

    #[test]
    fn add_rejects_when_full_without_mutating_and_blocks_duplicate_ids()
    -> Result<(), InventoryError> {
        let catalog = ItemCatalog::baseline_phase4();
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut inv = Inventory::with_capacity(2)?;

        let first = make_item(&mut id_generator, &catalog, "item.iron_cleaver", 1)?;
        let dup = first.clone();
        inv.add_item(first, &catalog)?;
        assert_eq!(
            inv.add_item(dup, &catalog),
            Err(InventoryError::DuplicateInstanceId(
                ItemInstanceId::new(1).map_err(|_| InventoryError::InvalidCapacity)?
            ))
        );

        let second = make_item(&mut id_generator, &catalog, "item.oak_maul", 1)?;
        inv.add_item(second, &catalog)?;
        assert_eq!(inv.free_slots(), 0);

        let third = make_item(&mut id_generator, &catalog, "item.ashen_band", 1)?;
        assert_eq!(inv.add_item(third, &catalog), Err(InventoryError::Full));
        assert_eq!(inv.used_slots(), 2);
        Ok(())
    }

    #[test]
    fn stackable_items_merge_and_split_cleanly() -> Result<(), InventoryError> {
        let catalog = ItemCatalog::baseline_phase4();
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut inv = Inventory::with_capacity(4)?;

        let s1 = make_item(&mut id_generator, &catalog, "item.ashen_shard", 6)?;
        let s2 = make_item(&mut id_generator, &catalog, "item.ashen_shard", 7)?;
        inv.add_item(s1, &catalog)?;
        inv.add_item(s2, &catalog)?;

        assert_eq!(inv.used_slots(), 2);
        assert_eq!(inv.get(0).map(|i| i.quantity), Some(10));
        assert_eq!(inv.get(1).map(|i| i.quantity), Some(3));

        let split_id = id_generator
            .allocate()
            .map_err(|_| InventoryError::InvalidCapacity)?;
        inv.split_stack(0, 2, 4, split_id, &catalog)?;
        assert_eq!(inv.get(0).map(|i| i.quantity), Some(6));
        assert_eq!(inv.get(2).map(|i| i.quantity), Some(4));

        inv.move_or_merge(2, 0, &catalog)?;
        assert_eq!(inv.get(0).map(|i| i.quantity), Some(10));
        assert!(inv.get(2).is_none());
        Ok(())
    }
}
