//! Pure Rust deterministic loot tables, seeded PRNG, and item generation rules.
//!
//! Zero Bevy dependencies; avoids ECS entity-order nondeterminism via explicit seeded PRNG.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{ItemDefinitionId, ItemInstanceIdGenerator, LootTableId};
use crate::item::{
    AffixDefinition, ItemCatalog, ItemError, ItemInstance, ItemRarity, RolledModifier,
};

/// Pure-Rust SplitMix64 deterministic pseudorandom number generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicRng {
    state: u64,
}

impl DeterministicRng {
    /// Initializes deterministic generator from an explicit 64-bit seed.
    #[must_use]
    pub const fn from_seed(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Derives a deterministic encounter-enemy drop seed without using ECS entity indices.
    #[must_use]
    pub const fn encounter_drop_seed(encounter_seed: u64, spawn_index: u32) -> u64 {
        let mixed = encounter_seed ^ ((spawn_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if mixed == 0 {
            0xD1B5_4A32_D192_ED03
        } else {
            mixed
        }
    }

    /// Generates the next deterministic `u64` via SplitMix64.
    pub const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Generates a deterministic integer in `0..bound` (returns `0` if `bound == 0`).
    pub const fn next_u32_bounded(&mut self, bound: u32) -> u32 {
        if bound <= 1 {
            return 0;
        }
        let sample = self.next_u64() >> 32;
        ((sample * (bound as u64)) >> 32) as u32
    }
}

/// Relative rarity distribution weights on a [`LootEntry`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RarityWeights {
    /// Weight for [`ItemRarity::Normal`].
    pub normal: u32,
    /// Weight for [`ItemRarity::Magic`].
    pub magic: u32,
    /// Weight for [`ItemRarity::Rare`].
    pub rare: u32,
}

impl RarityWeights {
    /// Returns the total positive weight sum across rarities.
    #[must_use]
    pub const fn total(&self) -> u64 {
        self.normal as u64 + self.magic as u64 + self.rare as u64
    }

    /// Validates that at least one rarity has positive weight.
    pub const fn validate(&self) -> Result<(), LootError> {
        if self.total() == 0 {
            return Err(LootError::InvalidTable(
                "rarity_weights must have total weight > 0",
            ));
        }
        Ok(())
    }

    fn pick(&self, rng: &mut DeterministicRng) -> ItemRarity {
        let total = self.total();
        if total == 0 {
            return ItemRarity::Normal;
        }
        let roll = rng.next_u32_bounded(total.min(u32::MAX as u64) as u32) as u64;
        if roll < self.normal as u64 {
            ItemRarity::Normal
        } else if roll < self.normal as u64 + self.magic as u64 {
            ItemRarity::Magic
        } else {
            ItemRarity::Rare
        }
    }
}

/// Weighted entry inside a [`LootTable`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootEntry {
    /// Referenced item base definition (`item.<name>`).
    pub item_id: ItemDefinitionId,
    /// Positive selection weight (`> 0`).
    pub weight: u32,
    /// Inclusive minimum stack quantity (`>= 1`).
    pub min_quantity: u32,
    /// Inclusive maximum stack quantity (`>= min_quantity`).
    pub max_quantity: u32,
    /// Rarity draw distribution when this entry is selected.
    pub rarity_weights: RarityWeights,
}

impl LootEntry {
    /// Validates entry weight, quantity bounds, and item catalog compatibility.
    pub fn validate(&self, catalog: &ItemCatalog) -> Result<(), LootError> {
        if self.weight == 0 {
            return Err(LootError::InvalidTable("loot entry weight must be > 0"));
        }
        if self.min_quantity == 0 || self.max_quantity < self.min_quantity {
            return Err(LootError::InvalidTable(
                "loot entry quantity bounds must satisfy 1 <= min_quantity <= max_quantity",
            ));
        }
        self.rarity_weights.validate()?;

        let Some(def) = catalog.item(&self.item_id) else {
            return Err(LootError::UnknownItemDefinition(self.item_id.clone()));
        };
        if self.max_quantity > def.max_stack {
            return Err(LootError::InvalidTable(
                "loot entry max_quantity exceeds item definition max_stack",
            ));
        }
        if !def.category.is_equippable()
            && (self.rarity_weights.magic > 0 || self.rarity_weights.rare > 0)
        {
            return Err(LootError::InvalidTable(
                "non-equippable items cannot roll Magic or Rare rarities",
            ));
        }
        let available_affixes = catalog.affixes_for_category(def.category).len();
        if self.rarity_weights.magic > 0 && available_affixes < 1 {
            return Err(LootError::InvalidTable(
                "Magic rarity requires at least one eligible affix for the item category",
            ));
        }
        if self.rarity_weights.rare > 0 && available_affixes < 2 {
            return Err(LootError::InvalidTable(
                "Rare rarity requires at least two distinct eligible affixes for the item category",
            ));
        }
        Ok(())
    }
}

/// Data-driven deterministic loot table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootTable {
    /// Unique loot table identifier (`loot.<name>`).
    pub id: LootTableId,
    /// Explicit weight representing an empty / no-drop roll (`>= 0`).
    pub no_drop_weight: u32,
    /// Minimum rolls evaluated when triggered (`1..=max_rolls`).
    pub min_rolls: u8,
    /// Maximum rolls evaluated when triggered (`>= min_rolls`).
    pub max_rolls: u8,
    /// Candidate weighted item entries.
    pub entries: Vec<LootEntry>,
}

impl LootTable {
    /// Validates roll range, total weight > 0, and every entry against `catalog`.
    pub fn validate(&self, catalog: &ItemCatalog) -> Result<(), LootError> {
        if self.min_rolls == 0 || self.max_rolls < self.min_rolls {
            return Err(LootError::InvalidTable(
                "roll count must satisfy 1 <= min_rolls <= max_rolls",
            ));
        }
        let mut entry_weight_sum: u64 = 0;
        for entry in &self.entries {
            entry.validate(catalog)?;
            entry_weight_sum = entry_weight_sum.saturating_add(entry.weight as u64);
        }
        let total = entry_weight_sum.saturating_add(self.no_drop_weight as u64);
        if total == 0 || self.entries.is_empty() && self.no_drop_weight == 0 {
            return Err(LootError::InvalidTable(
                "loot table must have total weight > 0",
            ));
        }
        Ok(())
    }
}

/// Validated registry of [`LootTable`] definitions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LootTableCatalog {
    tables: BTreeMap<LootTableId, LootTable>,
}

impl LootTableCatalog {
    /// Builds a validated loot table catalog against `item_catalog`.
    pub fn new(
        tables: impl IntoIterator<Item = LootTable>,
        item_catalog: &ItemCatalog,
    ) -> Result<Self, LootError> {
        let mut out = Self::default();
        for table in tables {
            table.validate(item_catalog)?;
            if out.tables.insert(table.id.clone(), table).is_some() {
                return Err(LootError::DuplicateTableId);
            }
        }
        Ok(out)
    }

    /// Looks up a loot table by ID.
    #[must_use]
    pub fn table(&self, id: &LootTableId) -> Option<&LootTable> {
        self.tables.get(id)
    }

    /// Iterates over all registered loot tables.
    pub fn iter(&self) -> impl Iterator<Item = &LootTable> {
        self.tables.values()
    }

    /// Constructs built-in Phase 4 courtyard loot tables (`loot.ashen_stalker`, `loot.ashen_mauler`).
    #[must_use]
    pub fn baseline_phase4(item_catalog: &ItemCatalog) -> Self {
        let tables = vec![
            LootTable {
                id: parse_loot_id("loot.ashen_stalker"),
                no_drop_weight: 20,
                min_rolls: 1,
                max_rolls: 2,
                entries: vec![
                    LootEntry {
                        item_id: parse_item_id("item.iron_cleaver"),
                        weight: 35,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 30,
                            magic: 50,
                            rare: 20,
                        },
                    },
                    LootEntry {
                        item_id: parse_item_id("item.tattered_brigandine"),
                        weight: 30,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 35,
                            magic: 45,
                            rare: 20,
                        },
                    },
                    LootEntry {
                        item_id: parse_item_id("item.ashen_band"),
                        weight: 20,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 25,
                            magic: 55,
                            rare: 20,
                        },
                    },
                    LootEntry {
                        item_id: parse_item_id("item.ashen_shard"),
                        weight: 25,
                        min_quantity: 1,
                        max_quantity: 3,
                        rarity_weights: RarityWeights {
                            normal: 100,
                            magic: 0,
                            rare: 0,
                        },
                    },
                ],
            },
            LootTable {
                id: parse_loot_id("loot.ashen_mauler"),
                no_drop_weight: 10,
                min_rolls: 1,
                max_rolls: 2,
                entries: vec![
                    LootEntry {
                        item_id: parse_item_id("item.oak_maul"),
                        weight: 35,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 20,
                            magic: 50,
                            rare: 30,
                        },
                    },
                    LootEntry {
                        item_id: parse_item_id("item.warden_hauberk"),
                        weight: 35,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 20,
                            magic: 50,
                            rare: 30,
                        },
                    },
                    LootEntry {
                        item_id: parse_item_id("item.ashen_band"),
                        weight: 25,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 20,
                            magic: 50,
                            rare: 30,
                        },
                    },
                    LootEntry {
                        item_id: parse_item_id("item.ashen_shard"),
                        weight: 20,
                        min_quantity: 2,
                        max_quantity: 4,
                        rarity_weights: RarityWeights {
                            normal: 100,
                            magic: 0,
                            rare: 0,
                        },
                    },
                ],
            },
        ];

        match Self::new(tables, item_catalog) {
            Ok(catalog) => catalog,
            Err(err) => panic!("built-in Phase 4 loot catalog invalid: {err}"),
        }
    }
}

fn parse_loot_id(raw: &str) -> LootTableId {
    match LootTableId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in loot ID '{raw}': {err}"),
    }
}

fn parse_item_id(raw: &str) -> ItemDefinitionId {
    match ItemDefinitionId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in item ID '{raw}': {err}"),
    }
}

/// Errors produced when validating or evaluating deterministic loot tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LootError {
    /// Table or entry violated weight/quantity/rarity invariants.
    InvalidTable(&'static str),
    /// Referenced [`ItemDefinitionId`] did not exist in [`ItemCatalog`].
    UnknownItemDefinition(ItemDefinitionId),
    /// Duplicate [`LootTableId`] registered in catalog.
    DuplicateTableId,
    /// Item construction failed validation.
    ItemConstruction(ItemError),
    /// Runtime instance ID allocation overflowed.
    InstanceIdExhausted,
}

impl fmt::Display for LootError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTable(msg) => write!(f, "invalid loot table: {msg}"),
            Self::UnknownItemDefinition(id) => {
                write!(f, "loot table references unknown item '{id}'")
            }
            Self::DuplicateTableId => write!(f, "duplicate loot table ID"),
            Self::ItemConstruction(err) => write!(f, "loot item creation failed: {err}"),
            Self::InstanceIdExhausted => write!(f, "item instance ID generator exhausted"),
        }
    }
}

impl std::error::Error for LootError {}

/// Deterministically generates `0..=max_rolls` concrete [`ItemInstance`] values from `table`.
pub fn roll_loot_table(
    table: &LootTable,
    item_catalog: &ItemCatalog,
    id_gen: &mut ItemInstanceIdGenerator,
    rng: &mut DeterministicRng,
) -> Result<Vec<ItemInstance>, LootError> {
    table.validate(item_catalog)?;

    let roll_span = (table.max_rolls - table.min_rolls) as u32 + 1;
    let rolls = table.min_rolls as u32 + rng.next_u32_bounded(roll_span);
    let total_weight: u64 = (table.no_drop_weight as u64)
        + table
            .entries
            .iter()
            .map(|entry| entry.weight as u64)
            .sum::<u64>();

    let mut dropped = Vec::new();
    for _ in 0..rolls {
        if total_weight == 0 {
            continue;
        }
        let cursor = rng.next_u32_bounded(total_weight.min(u32::MAX as u64) as u32) as u64;
        if cursor < table.no_drop_weight as u64 {
            continue;
        }

        let mut acc = table.no_drop_weight as u64;
        let mut chosen: Option<&LootEntry> = None;
        for entry in &table.entries {
            acc += entry.weight as u64;
            if cursor < acc {
                chosen = Some(entry);
                break;
            }
        }

        let Some(entry) = chosen else {
            continue;
        };
        let Some(def) = item_catalog.item(&entry.item_id) else {
            return Err(LootError::UnknownItemDefinition(entry.item_id.clone()));
        };

        let qty_span = entry.max_quantity - entry.min_quantity + 1;
        let quantity = entry.min_quantity + rng.next_u32_bounded(qty_span);
        let rarity = if def.category.is_equippable() {
            entry.rarity_weights.pick(rng)
        } else {
            ItemRarity::Normal
        };

        let rolled_modifiers = roll_distinct_affixes(
            &item_catalog.affixes_for_category(def.category),
            rarity.rolled_mod_count(),
            rng,
        );
        let instance_id = id_gen
            .allocate()
            .map_err(|_| LootError::InstanceIdExhausted)?;
        let instance = ItemInstance::new(instance_id, def, rarity, quantity, rolled_modifiers)
            .map_err(LootError::ItemConstruction)?;
        dropped.push(instance);
    }

    Ok(dropped)
}

fn roll_distinct_affixes(
    pool: &[&AffixDefinition],
    desired_count: usize,
    rng: &mut DeterministicRng,
) -> Vec<RolledModifier> {
    if desired_count == 0 || pool.is_empty() {
        return Vec::new();
    }

    let mut remaining: Vec<&AffixDefinition> = pool.to_vec();
    let mut picked = Vec::with_capacity(desired_count.min(remaining.len()));

    for _ in 0..desired_count {
        if remaining.is_empty() {
            break;
        }
        let total_weight: u64 = remaining.iter().map(|a| a.weight as u64).sum();
        if total_weight == 0 {
            break;
        }
        let cursor = rng.next_u32_bounded(total_weight.min(u32::MAX as u64) as u32) as u64;
        let mut acc: u64 = 0;
        let mut selected_idx = 0usize;
        for (idx, affix) in remaining.iter().enumerate() {
            acc += affix.weight as u64;
            if cursor < acc {
                selected_idx = idx;
                break;
            }
        }
        let chosen = remaining.remove(selected_idx);
        picked.push(RolledModifier {
            mod_id: chosen.id.clone(),
            display_name: chosen.display_name.clone(),
            modifier: chosen.modifier,
        });
    }

    picked
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn seeded_loot_generation_is_deterministic_and_avoids_duplicate_mods() -> Result<(), LootError>
    {
        let item_catalog = ItemCatalog::baseline_phase4();
        let loot_catalog = LootTableCatalog::baseline_phase4(&item_catalog);
        let stalker = loot_catalog
            .table(&parse_loot_id("loot.ashen_stalker"))
            .ok_or(LootError::DuplicateTableId)?;

        let mut gen_a = ItemInstanceIdGenerator::default();
        let mut rng_a = DeterministicRng::from_seed(DeterministicRng::encounter_drop_seed(42, 0));
        let drops_a = roll_loot_table(stalker, &item_catalog, &mut gen_a, &mut rng_a)?;

        let mut gen_b = ItemInstanceIdGenerator::default();
        let mut rng_b = DeterministicRng::from_seed(DeterministicRng::encounter_drop_seed(42, 0));
        let drops_b = roll_loot_table(stalker, &item_catalog, &mut gen_b, &mut rng_b)?;

        assert_eq!(drops_a, drops_b);

        // Sweep multiple seeds to inspect Rare items for distinct ModIds and unique InstanceIds.
        let mut seen_ids = BTreeSet::new();
        let mut saw_rare = false;
        let mut gen_sweep = ItemInstanceIdGenerator::default();
        for seed in 1..60_u64 {
            let mut rng = DeterministicRng::from_seed(seed);
            for item in roll_loot_table(stalker, &item_catalog, &mut gen_sweep, &mut rng)? {
                assert!(seen_ids.insert(item.instance_id));
                if item.rarity == ItemRarity::Rare {
                    saw_rare = true;
                    let mod_ids: BTreeSet<_> = item
                        .rolled_modifiers
                        .iter()
                        .map(|m| m.mod_id.clone())
                        .collect();
                    assert_eq!(mod_ids.len(), item.rolled_modifiers.len());
                }
            }
        }
        assert!(saw_rare);
        Ok(())
    }

    #[test]
    fn rejects_rarity_weights_when_category_has_too_few_eligible_affixes() -> Result<(), LootError>
    {
        let baseline = ItemCatalog::baseline_phase4();
        let items = baseline.iter_items().cloned().collect::<Vec<_>>();
        let brutality_id = crate::ids::ModId::parse("mod.of_brutality")
            .map_err(|_| LootError::DuplicateTableId)?;
        let brutality = baseline
            .affix(&brutality_id)
            .cloned()
            .ok_or(LootError::DuplicateTableId)?;
        let catalog =
            ItemCatalog::new(items, vec![brutality]).map_err(|_| LootError::DuplicateTableId)?;
        let table = LootTable {
            id: parse_loot_id("loot.insufficient_weapon_affixes"),
            no_drop_weight: 0,
            min_rolls: 1,
            max_rolls: 1,
            entries: vec![LootEntry {
                item_id: parse_item_id("item.iron_cleaver"),
                weight: 1,
                min_quantity: 1,
                max_quantity: 1,
                rarity_weights: RarityWeights {
                    normal: 0,
                    magic: 0,
                    rare: 1,
                },
            }],
        };
        assert!(matches!(
            table.validate(&catalog),
            Err(LootError::InvalidTable(_))
        ));
        Ok(())
    }

    #[test]
    fn supports_pure_no_drop_and_rejects_broken_loot_tables() -> Result<(), LootError> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let empty_only = LootTable {
            id: parse_loot_id("loot.empty_box"),
            no_drop_weight: 100,
            min_rolls: 1,
            max_rolls: 1,
            entries: Vec::new(),
        };
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut rng = DeterministicRng::from_seed(99);
        let drops = roll_loot_table(&empty_only, &item_catalog, &mut id_generator, &mut rng)?;
        assert!(drops.is_empty());

        let zero_weight = LootTable {
            id: parse_loot_id("loot.broken"),
            no_drop_weight: 0,
            min_rolls: 1,
            max_rolls: 1,
            entries: Vec::new(),
        };
        assert!(zero_weight.validate(&item_catalog).is_err());

        let unknown_item = LootTable {
            id: parse_loot_id("loot.missing_item"),
            no_drop_weight: 0,
            min_rolls: 1,
            max_rolls: 1,
            entries: vec![LootEntry {
                item_id: parse_item_id("item.does_not_exist"),
                weight: 10,
                min_quantity: 1,
                max_quantity: 1,
                rarity_weights: RarityWeights {
                    normal: 100,
                    magic: 0,
                    rare: 0,
                },
            }],
        };
        assert!(matches!(
            unknown_item.validate(&item_catalog),
            Err(LootError::UnknownItemDefinition(_))
        ));
        Ok(())
    }
}
