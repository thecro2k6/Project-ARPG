//! Pure-domain deterministic equipment tempering with atomic inventory/equipment mutation.

use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::equipment::{EquipmentError, EquipmentState};
use crate::ids::{ItemDefinitionId, ItemInstanceId, RecipeId};
use crate::inventory::{Inventory, InventoryError};
use crate::item::{ItemCatalog, ItemCategory, ItemRarity, RolledModifier};
use crate::loot::DeterministicRng;

/// Authored bounded equipment-tempering recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftingRecipe {
    pub id: RecipeId,
    pub display_name: String,
    pub material_id: ItemDefinitionId,
    pub normal_to_magic_cost: u32,
    pub magic_to_rare_cost: u32,
    pub allowed_categories: Vec<ItemCategory>,
}

impl CraftingRecipe {
    pub fn validate(&self, catalog: &ItemCatalog) -> Result<(), CraftingError> {
        if self.display_name.trim().is_empty()
            || self.normal_to_magic_cost == 0
            || self.magic_to_rare_cost == 0
            || self.allowed_categories.is_empty()
        {
            return Err(CraftingError::InvalidRecipe);
        }
        let material = catalog
            .item(&self.material_id)
            .ok_or(CraftingError::UnknownMaterial)?;
        if material.category != ItemCategory::Supply {
            return Err(CraftingError::InvalidRecipe);
        }
        let mut categories = BTreeSet::new();
        if self
            .allowed_categories
            .iter()
            .any(|category| !category.is_equippable() || !categories.insert(*category))
        {
            return Err(CraftingError::InvalidRecipe);
        }
        for category in &self.allowed_categories {
            if catalog.affixes_for_category(*category).is_empty() {
                return Err(CraftingError::NoEligibleAffixes(*category));
            }
        }
        Ok(())
    }

    #[must_use]
    pub const fn cost_for(&self, rarity: ItemRarity) -> Option<u32> {
        match rarity {
            ItemRarity::Normal => Some(self.normal_to_magic_cost),
            ItemRarity::Magic => Some(self.magic_to_rare_cost),
            ItemRarity::Rare => None,
        }
    }
}

/// Stable location supplied by the UI when selecting the crafting target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CraftingTarget {
    InventorySlot(usize),
    EquipmentSlot(crate::item::EquipmentSlot),
}

/// Result of a successful tempering operation.
#[derive(Debug, Clone, PartialEq)]
pub struct CraftingOutcome {
    pub recipe_id: RecipeId,
    pub item_instance_id: ItemInstanceId,
    pub old_rarity: ItemRarity,
    pub new_rarity: ItemRarity,
    pub added_modifier: RolledModifier,
    pub material_cost: u32,
}

/// Errors are returned before any live inventory/equipment mutation is committed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CraftingError {
    InvalidRecipe,
    InvalidSequence,
    UnknownMaterial,
    NoEligibleAffixes(ItemCategory),
    InvalidTarget,
    TargetIdentityMismatch,
    UnsupportedTargetCategory,
    MaximumRarity,
    InsufficientMaterials,
    InvalidWeightedPool,
    Inventory(InventoryError),
    Equipment(EquipmentError),
    InvalidOutput,
}

impl fmt::Display for CraftingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRecipe => f.write_str("crafting recipe is invalid"),
            Self::InvalidSequence => f.write_str("crafting sequence must be non-zero"),
            Self::UnknownMaterial => {
                f.write_str("crafting material is missing from the item catalog")
            }
            Self::NoEligibleAffixes(category) => write!(f, "no eligible affixes for {category:?}"),
            Self::InvalidTarget => {
                f.write_str("crafting target does not exist at the selected location")
            }
            Self::TargetIdentityMismatch => {
                f.write_str("crafting target identity changed; reselect the item")
            }
            Self::UnsupportedTargetCategory => f.write_str("only equipment items can be tempered"),
            Self::MaximumRarity => f.write_str("Rare items cannot be tempered further"),
            Self::InsufficientMaterials => f.write_str("not enough crafting materials"),
            Self::InvalidWeightedPool => f.write_str("eligible affix weight pool is invalid"),
            Self::Inventory(error) => write!(f, "{error}"),
            Self::Equipment(error) => write!(f, "{error}"),
            Self::InvalidOutput => f.write_str("crafted item failed catalog validation"),
        }
    }
}
impl std::error::Error for CraftingError {}

/// Atomically tempers one item. The sequence and item ID define the deterministic affix roll.
///
/// The target keeps its ItemInstanceId. All mutations occur on cloned inventory/equipment
/// snapshots and are committed only after the output and material consumption validate.
pub fn temper_equipment(
    inventory: &mut Inventory,
    equipment: &mut EquipmentState,
    catalog: &ItemCatalog,
    recipe: &CraftingRecipe,
    target: CraftingTarget,
    expected_instance_id: ItemInstanceId,
    crafting_sequence: u64,
) -> Result<CraftingOutcome, CraftingError> {
    recipe.validate(catalog)?;
    if crafting_sequence == 0 {
        return Err(CraftingError::InvalidSequence);
    }
    let mut staged_inventory = inventory.clone();
    let mut staged_equipment = equipment.clone();

    let target_item = match target {
        CraftingTarget::InventorySlot(slot) => staged_inventory.get(slot).cloned(),
        CraftingTarget::EquipmentSlot(slot) => staged_equipment.get(slot).cloned(),
    }
    .ok_or(CraftingError::InvalidTarget)?;

    if target_item.instance_id != expected_instance_id {
        return Err(CraftingError::TargetIdentityMismatch);
    }
    let definition = catalog
        .item(&target_item.definition_id)
        .ok_or(CraftingError::InvalidOutput)?;
    if !definition.category.is_equippable()
        || !recipe.allowed_categories.contains(&definition.category)
    {
        return Err(CraftingError::UnsupportedTargetCategory);
    }
    let cost = recipe
        .cost_for(target_item.rarity)
        .ok_or(CraftingError::MaximumRarity)?;
    if staged_inventory.quantity_of(&recipe.material_id) < u64::from(cost) {
        return Err(CraftingError::InsufficientMaterials);
    }

    let new_rarity = match target_item.rarity {
        ItemRarity::Normal => ItemRarity::Magic,
        ItemRarity::Magic => ItemRarity::Rare,
        ItemRarity::Rare => return Err(CraftingError::MaximumRarity),
    };
    let existing: BTreeSet<_> = target_item
        .rolled_modifiers
        .iter()
        .map(|modifier| modifier.mod_id.clone())
        .collect();
    let eligible: Vec<_> = catalog
        .affixes_for_category(definition.category)
        .into_iter()
        .filter(|affix| !existing.contains(&affix.id))
        .collect();
    let total_weight = eligible
        .iter()
        .try_fold(0_u32, |total, affix| total.checked_add(affix.weight))
        .filter(|total| *total > 0)
        .ok_or(CraftingError::NoEligibleAffixes(definition.category))?;
    if eligible.is_empty() {
        return Err(CraftingError::NoEligibleAffixes(definition.category));
    }

    let seed =
        crafting_sequence ^ expected_instance_id.get().rotate_left(17) ^ 0xA076_1D64_78BD_642F;
    let mut rng = DeterministicRng::from_seed(seed);
    let mut draw = rng.next_u32_bounded(total_weight);
    let mut selected = None;
    for affix in eligible {
        if draw < affix.weight {
            selected = Some(affix);
            break;
        }
        draw -= affix.weight;
    }
    let affix = selected.ok_or(CraftingError::InvalidWeightedPool)?;
    let rolled = RolledModifier {
        mod_id: affix.id.clone(),
        display_name: affix.display_name.clone(),
        modifier: affix.modifier,
    };
    let mut output = target_item.clone();
    output.rarity = new_rarity;
    output.rolled_modifiers.push(rolled.clone());
    catalog
        .validate_instance(&output)
        .map_err(|_| CraftingError::InvalidOutput)?;

    staged_inventory
        .consume_definition_quantity(&recipe.material_id, cost)
        .map_err(|error| match error {
            InventoryError::InsufficientQuantity { .. } => CraftingError::InsufficientMaterials,
            other => CraftingError::Inventory(other),
        })?;
    match target {
        CraftingTarget::InventorySlot(_) => {
            staged_inventory
                .replace_instance(output, catalog)
                .map_err(CraftingError::Inventory)?;
        }
        CraftingTarget::EquipmentSlot(_) => {
            staged_equipment
                .replace_instance(output, catalog)
                .map_err(CraftingError::Equipment)?;
        }
    }

    *inventory = staged_inventory;
    *equipment = staged_equipment;
    Ok(CraftingOutcome {
        recipe_id: recipe.id.clone(),
        item_instance_id: expected_instance_id,
        old_rarity: target_item.rarity,
        new_rarity,
        added_modifier: rolled,
        material_cost: cost,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::{ItemInstanceId, ModId};
    use crate::item::{EquipmentSlot, ItemInstance, ItemRarity, RolledModifier};

    fn recipe() -> Result<CraftingRecipe, CraftingError> {
        Ok(CraftingRecipe {
            id: RecipeId::parse("recipe.temper_equipment")
                .map_err(|_| CraftingError::InvalidRecipe)?,
            display_name: "Temper Equipment".to_owned(),
            material_id: ItemDefinitionId::parse("item.ashen_shard")
                .map_err(|_| CraftingError::UnknownMaterial)?,
            normal_to_magic_cost: 2,
            magic_to_rare_cost: 3,
            allowed_categories: vec![
                ItemCategory::Weapon,
                ItemCategory::Armor,
                ItemCategory::Trinket,
            ],
        })
    }

    #[test]
    fn normal_item_is_tempered_atomically_and_deterministically() -> Result<(), CraftingError> {
        let catalog = ItemCatalog::baseline_phase4();
        let weapon = catalog
            .item(
                &ItemDefinitionId::parse("item.iron_cleaver")
                    .map_err(|_| CraftingError::InvalidOutput)?,
            )
            .ok_or(CraftingError::InvalidOutput)?;
        let shard = catalog
            .item(
                &ItemDefinitionId::parse("item.ashen_shard")
                    .map_err(|_| CraftingError::UnknownMaterial)?,
            )
            .ok_or(CraftingError::UnknownMaterial)?;
        let target = ItemInstance::new(
            ItemInstanceId::new(1).map_err(|_| CraftingError::InvalidOutput)?,
            weapon,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(|_| CraftingError::InvalidOutput)?;
        let material = ItemInstance::new(
            ItemInstanceId::new(2).map_err(|_| CraftingError::InvalidOutput)?,
            shard,
            ItemRarity::Normal,
            5,
            Vec::new(),
        )
        .map_err(|_| CraftingError::InvalidOutput)?;
        let mut inventory = Inventory::default();
        inventory
            .add_item(target, &catalog)
            .map_err(CraftingError::Inventory)?;
        inventory
            .add_item(material, &catalog)
            .map_err(CraftingError::Inventory)?;
        let target_id = ItemInstanceId::new(1).map_err(|_| CraftingError::InvalidOutput)?;
        let mut equipment = EquipmentState::default();
        let result = temper_equipment(
            &mut inventory,
            &mut equipment,
            &catalog,
            &recipe()?,
            CraftingTarget::InventorySlot(0),
            target_id,
            1,
        )?;
        assert_eq!(result.old_rarity, ItemRarity::Normal);
        assert_eq!(result.new_rarity, ItemRarity::Magic);
        assert_eq!(
            inventory.get(0).map(|item| item.instance_id),
            Some(target_id)
        );
        assert_eq!(
            inventory.get(0).map(|item| item.rolled_modifiers.len()),
            Some(1)
        );
        assert_eq!(
            inventory.quantity_of(
                &ItemDefinitionId::parse("item.ashen_shard")
                    .map_err(|_| CraftingError::UnknownMaterial)?
            ),
            3
        );
        Ok(())
    }

    #[test]
    fn magic_equipped_item_temper_preserves_identity_and_adds_second_affix()
    -> Result<(), CraftingError> {
        let catalog = ItemCatalog::baseline_phase4();
        let weapon = catalog
            .item(
                &ItemDefinitionId::parse("item.iron_cleaver")
                    .map_err(|_| CraftingError::InvalidOutput)?,
            )
            .ok_or(CraftingError::InvalidOutput)?;
        let shard = catalog
            .item(
                &ItemDefinitionId::parse("item.ashen_shard")
                    .map_err(|_| CraftingError::UnknownMaterial)?,
            )
            .ok_or(CraftingError::UnknownMaterial)?;
        let existing_affix = catalog
            .affix(&ModId::parse("mod.of_brutality").map_err(|_| CraftingError::InvalidOutput)?)
            .ok_or(CraftingError::InvalidOutput)?;
        let target_id = ItemInstanceId::new(21).map_err(|_| CraftingError::InvalidOutput)?;
        let target = ItemInstance::new(
            target_id,
            weapon,
            ItemRarity::Magic,
            1,
            vec![RolledModifier {
                mod_id: existing_affix.id.clone(),
                display_name: existing_affix.display_name.clone(),
                modifier: existing_affix.modifier,
            }],
        )
        .map_err(|_| CraftingError::InvalidOutput)?;
        let material = ItemInstance::new(
            ItemInstanceId::new(22).map_err(|_| CraftingError::InvalidOutput)?,
            shard,
            ItemRarity::Normal,
            3,
            Vec::new(),
        )
        .map_err(|_| CraftingError::InvalidOutput)?;
        let mut inventory = Inventory::default();
        inventory
            .add_item(material, &catalog)
            .map_err(CraftingError::Inventory)?;
        let mut equipment = EquipmentState::default();
        equipment
            .set_slot_validated(EquipmentSlot::Weapon, target, &catalog)
            .map_err(CraftingError::Equipment)?;

        let outcome = temper_equipment(
            &mut inventory,
            &mut equipment,
            &catalog,
            &recipe()?,
            CraftingTarget::EquipmentSlot(EquipmentSlot::Weapon),
            target_id,
            44,
        )?;
        let crafted = equipment
            .get(EquipmentSlot::Weapon)
            .ok_or(CraftingError::InvalidTarget)?;
        assert_eq!(outcome.new_rarity, ItemRarity::Rare);
        assert_eq!(crafted.instance_id, target_id);
        assert_eq!(crafted.rolled_modifiers.len(), 2);
        assert_ne!(
            crafted.rolled_modifiers[0].mod_id,
            crafted.rolled_modifiers[1].mod_id
        );
        assert_eq!(
            inventory.quantity_of(
                &ItemDefinitionId::parse("item.ashen_shard")
                    .map_err(|_| CraftingError::UnknownMaterial)?
            ),
            0
        );
        Ok(())
    }

    #[test]
    fn failed_craft_does_not_consume_materials_or_change_target() -> Result<(), CraftingError> {
        let catalog = ItemCatalog::baseline_phase4();
        let weapon = catalog
            .item(
                &ItemDefinitionId::parse("item.iron_cleaver")
                    .map_err(|_| CraftingError::InvalidOutput)?,
            )
            .ok_or(CraftingError::InvalidOutput)?;
        let target = ItemInstance::new(
            ItemInstanceId::new(11).map_err(|_| CraftingError::InvalidOutput)?,
            weapon,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(|_| CraftingError::InvalidOutput)?;
        let mut inventory = Inventory::default();
        inventory
            .add_item(target.clone(), &catalog)
            .map_err(CraftingError::Inventory)?;
        let before = inventory.clone();
        let mut equipment = EquipmentState::default();
        assert_eq!(
            temper_equipment(
                &mut inventory,
                &mut equipment,
                &catalog,
                &recipe()?,
                CraftingTarget::InventorySlot(0),
                target.instance_id,
                1
            ),
            Err(CraftingError::InsufficientMaterials)
        );
        assert_eq!(inventory, before);
        Ok(())
    }
}
