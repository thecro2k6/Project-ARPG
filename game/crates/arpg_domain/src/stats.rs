//! Pure Rust character stat aggregation connecting equipment modifiers to combat & movement.
//!
//! Zero Bevy dependencies; preserves Phase 1–3 defaults when no gear is equipped.

use serde::{Deserialize, Serialize};

use crate::attributes::ProgressionStatModifiers;
use crate::combat::{MAX_ACTION_SPEED_MULTIPLIER, PLAYER_MAX_HEALTH};
use crate::equipment::EquipmentState;
use crate::item::{ItemCatalog, StatId};

/// Baseline character stats before equipment or progression/external modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BaseCharacterStats {
    /// Baseline maximum health (`100.0`).
    pub max_health: f32,
    /// Baseline flat strike damage bonus (`0.0`).
    pub flat_strike_damage: f32,
    /// Baseline additive strike damage percentage (`0.0`).
    pub percent_strike_damage: f32,
    /// Baseline planar movement speed multiplier (`1.0`).
    pub movement_speed_multiplier: f32,
    /// Baseline action speed multiplier (`1.0`).
    pub action_speed_multiplier: f32,
}

impl Default for BaseCharacterStats {
    fn default() -> Self {
        Self {
            max_health: PLAYER_MAX_HEALTH,
            flat_strike_damage: 0.0,
            percent_strike_damage: 0.0,
            movement_speed_multiplier: 1.0,
            action_speed_multiplier: 1.0,
        }
    }
}

/// Optional progression-independent external modifiers (temporary buffs, debuffs, shrine states).
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct ExternalStatModifiers {
    /// Additional flat strike damage.
    pub flat_strike_damage: f32,
    /// Additional fractional strike damage bonus.
    pub percent_strike_damage: f32,
    /// Additional flat maximum health.
    pub max_health_bonus: f32,
    /// Additional fractional movement speed bonus.
    pub movement_speed_percent: f32,
    /// Additional fractional action speed bonus.
    pub action_speed_percent: f32,
}

/// Aggregated effective character stats derived from base + progression + external + equipped gear.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CharacterStatsBreakdown {
    /// Effective maximum health (`>= 1.0`).
    pub max_health: f32,
    /// Effective flat damage added to offensive skills (`>= 0.0`).
    pub flat_strike_damage: f32,
    /// Effective damage multiplier applied to offensive skills (`0.1..=10.0`).
    pub damage_multiplier: f32,
    /// Effective planar movement speed multiplier (`0.1..=5.0`).
    pub movement_speed_multiplier: f32,
    /// Effective action speed multiplier (`0.1..=MAX_ACTION_SPEED_MULTIPLIER`).
    pub action_speed_multiplier: f32,
}

impl Default for CharacterStatsBreakdown {
    fn default() -> Self {
        Self {
            max_health: PLAYER_MAX_HEALTH,
            flat_strike_damage: 0.0,
            damage_multiplier: 1.0,
            movement_speed_multiplier: 1.0,
            action_speed_multiplier: 1.0,
        }
    }
}

/// Single authoritative stat aggregation combining `base + progression + external + equipment`.
///
/// Guarantees finite clamping, zero negative/overflow multipliers, and strict Level 1 preservation.
#[must_use]
pub fn aggregate_character_stats_with_progression(
    base: &BaseCharacterStats,
    progression: &ProgressionStatModifiers,
    external: &ExternalStatModifiers,
    equipment: &EquipmentState,
    catalog: &ItemCatalog,
) -> CharacterStatsBreakdown {
    let mut flat_damage = sanitize_finite(base.flat_strike_damage, 0.0)
        + sanitize_finite(progression.flat_strike_damage, 0.0)
        + sanitize_finite(external.flat_strike_damage, 0.0);
    let mut pct_damage = sanitize_finite(base.percent_strike_damage, 0.0)
        + sanitize_finite(progression.percent_strike_damage, 0.0)
        + sanitize_finite(external.percent_strike_damage, 0.0);
    let mut max_hp_bonus = sanitize_finite(progression.max_health_bonus, 0.0)
        + sanitize_finite(external.max_health_bonus, 0.0);
    let mut move_speed_pct = sanitize_finite(progression.movement_speed_percent, 0.0)
        + sanitize_finite(external.movement_speed_percent, 0.0);
    let mut action_speed_pct = sanitize_finite(progression.action_speed_percent, 0.0)
        + sanitize_finite(external.action_speed_percent, 0.0);

    for (_slot, maybe_item) in equipment.iter_slots() {
        let Some(item) = maybe_item else {
            continue;
        };
        let Some(def) = catalog.item(&item.definition_id) else {
            continue;
        };
        for modifier in item.combined_modifiers(def) {
            let val = sanitize_finite(modifier.value, 0.0);
            match modifier.stat {
                StatId::FlatStrikeDamage => flat_damage += val,
                StatId::PercentStrikeDamage => pct_damage += val,
                StatId::MaxHealthBonus => max_hp_bonus += val,
                StatId::MovementSpeedPercent => move_speed_pct += val,
                StatId::ActionSpeedPercent => action_speed_pct += val,
            }
        }
    }

    let base_hp = sanitize_finite(base.max_health, PLAYER_MAX_HEALTH).max(1.0);
    let base_move = sanitize_finite(base.movement_speed_multiplier, 1.0);
    let base_action = sanitize_finite(base.action_speed_multiplier, 1.0);

    CharacterStatsBreakdown {
        max_health: (base_hp + max_hp_bonus).clamp(1.0, 100_000.0),
        flat_strike_damage: flat_damage.max(0.0),
        damage_multiplier: (1.0 + pct_damage).clamp(0.1, 10.0),
        movement_speed_multiplier: (base_move + move_speed_pct).clamp(0.1, 5.0),
        action_speed_multiplier: (base_action + action_speed_pct)
            .clamp(0.1, MAX_ACTION_SPEED_MULTIPLIER),
    }
}

/// Aggregates `base + external + equipment` cleanly when progression modifiers are zero.
#[must_use]
pub fn aggregate_character_stats(
    base: &BaseCharacterStats,
    external: &ExternalStatModifiers,
    equipment: &EquipmentState,
    catalog: &ItemCatalog,
) -> CharacterStatsBreakdown {
    aggregate_character_stats_with_progression(
        base,
        &ProgressionStatModifiers::default(),
        external,
        equipment,
        catalog,
    )
}

/// Computes effective skill damage from base `skill.damage` and [`CharacterStatsBreakdown`].
///
/// Zero-damage utility skills (for example `skill.evade`) always return `0.0`.
#[must_use]
pub fn compute_effective_skill_damage(
    base_skill_damage: f32,
    stats: &CharacterStatsBreakdown,
) -> f32 {
    if !base_skill_damage.is_finite() || base_skill_damage <= 0.0 {
        return 0.0;
    }
    let flat = sanitize_finite(stats.flat_strike_damage, 0.0).max(0.0);
    let mult = sanitize_finite(stats.damage_multiplier, 1.0).clamp(0.1, 10.0);
    ((base_skill_damage + flat) * mult).max(0.0)
}

fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::AttributeId;
    use crate::combat::Health;
    use crate::equipment::EquipmentState;
    use crate::ids::{ItemDefinitionId, ItemInstanceIdGenerator, ModId, PassiveNodeId};
    use crate::item::{EquipmentSlot, ItemRarity, RolledModifier, StatModifier};
    use crate::passives::PassiveCatalog;
    use crate::progression::CharacterProgression;

    #[test]
    fn empty_equipment_preserves_phase3_combat_and_movement_baseline() {
        let catalog = ItemCatalog::baseline_phase4();
        let stats = aggregate_character_stats(
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            &EquipmentState::default(),
            &catalog,
        );
        assert_eq!(stats.max_health, 100.0);
        assert_eq!(stats.flat_strike_damage, 0.0);
        assert_eq!(stats.damage_multiplier, 1.0);
        assert_eq!(stats.movement_speed_multiplier, 1.0);
        assert_eq!(stats.action_speed_multiplier, 1.0);
        assert_eq!(compute_effective_skill_damage(12.0, &stats), 12.0);
        assert_eq!(compute_effective_skill_damage(0.0, &stats), 0.0);
    }

    #[test]
    fn equipped_weapon_armor_and_trinket_aggregate_across_all_stats() -> Result<(), String> {
        let catalog = ItemCatalog::baseline_phase4();
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut eq = EquipmentState::default();

        let cleaver_def = catalog
            .item(&ItemDefinitionId::parse("item.iron_cleaver").map_err(|e| e.to_string())?)
            .ok_or_else(|| "missing cleaver".to_owned())?;
        let cleaver = crate::item::ItemInstance::new(
            id_generator.allocate().map_err(|e| e.to_string())?,
            cleaver_def,
            ItemRarity::Magic,
            1,
            vec![RolledModifier {
                mod_id: ModId::parse("mod.of_precision").map_err(|e| e.to_string())?,
                display_name: "of Precision".to_owned(),
                modifier: StatModifier {
                    stat: StatId::PercentStrikeDamage,
                    value: 0.15,
                },
            }],
        )
        .map_err(|e| e.to_string())?;
        eq.set_slot_validated(EquipmentSlot::Weapon, cleaver, &catalog)
            .map_err(|e| e.to_string())?;

        let armor_def = catalog
            .item(&ItemDefinitionId::parse("item.warden_hauberk").map_err(|e| e.to_string())?)
            .ok_or_else(|| "missing armor".to_owned())?;
        let armor = crate::item::ItemInstance::new(
            id_generator.allocate().map_err(|e| e.to_string())?,
            armor_def,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(|e| e.to_string())?;
        eq.set_slot_validated(EquipmentSlot::Armor, armor, &catalog)
            .map_err(|e| e.to_string())?;

        let band_def = catalog
            .item(&ItemDefinitionId::parse("item.ashen_band").map_err(|e| e.to_string())?)
            .ok_or_else(|| "missing trinket".to_owned())?;
        let band = crate::item::ItemInstance::new(
            id_generator.allocate().map_err(|e| e.to_string())?,
            band_def,
            ItemRarity::Magic,
            1,
            vec![RolledModifier {
                mod_id: ModId::parse("mod.of_haste").map_err(|e| e.to_string())?,
                display_name: "of Haste".to_owned(),
                modifier: StatModifier {
                    stat: StatId::ActionSpeedPercent,
                    value: 0.12,
                },
            }],
        )
        .map_err(|e| e.to_string())?;
        eq.set_slot_validated(EquipmentSlot::Trinket, band, &catalog)
            .map_err(|e| e.to_string())?;

        let stats = aggregate_character_stats(
            &BaseCharacterStats::default(),
            &ExternalStatModifiers::default(),
            &eq,
            &catalog,
        );
        assert!((stats.max_health - 135.0).abs() < 1e-4);
        assert!((stats.flat_strike_damage - 4.0).abs() < 1e-4);
        assert!((stats.damage_multiplier - 1.15).abs() < 1e-4);
        assert!((stats.movement_speed_multiplier - 1.08).abs() < 1e-4);
        assert!((stats.action_speed_multiplier - 1.12).abs() < 1e-4);

        // (12 + 4) * 1.15 = 18.4
        assert!((compute_effective_skill_damage(12.0, &stats) - 18.4).abs() < 1e-4);
        // Utility evade remains 0 damage.
        assert_eq!(compute_effective_skill_damage(0.0, &stats), 0.0);
        Ok(())
    }

    #[test]
    fn progression_attributes_and_passives_combine_with_equipment_without_free_heal()
    -> Result<(), String> {
        let item_catalog = ItemCatalog::baseline_phase4();
        let passive_catalog = PassiveCatalog::baseline_phase5();
        let mut id_generator = ItemInstanceIdGenerator::default();
        let mut eq = EquipmentState::default();

        let cleaver_def = item_catalog
            .item(&ItemDefinitionId::parse("item.iron_cleaver").map_err(|e| e.to_string())?)
            .ok_or_else(|| "missing cleaver".to_owned())?;
        let cleaver = crate::item::ItemInstance::new(
            id_generator.allocate().map_err(|e| e.to_string())?,
            cleaver_def,
            ItemRarity::Normal,
            1,
            Vec::new(),
        )
        .map_err(|e| e.to_string())?;
        eq.set_slot_validated(EquipmentSlot::Weapon, cleaver, &item_catalog)
            .map_err(|e| e.to_string())?;

        let mut prog = CharacterProgression::new();
        // Level 3 -> 4 attribute points, 2 passive points.
        prog.award_xp(300).map_err(|e| e.to_string())?;
        prog.allocate_attribute(AttributeId::Might)
            .map_err(|e| e.to_string())?;
        prog.allocate_attribute(AttributeId::Vitality)
            .map_err(|e| e.to_string())?;
        prog.allocate_attribute(AttributeId::Agility)
            .map_err(|e| e.to_string())?;
        prog.allocate_passive(
            &PassiveNodeId::parse("passive.battle_origin").map_err(|e| e.to_string())?,
            &passive_catalog,
        )
        .map_err(|e| e.to_string())?;
        prog.allocate_passive(
            &PassiveNodeId::parse("passive.heavy_impact").map_err(|e| e.to_string())?,
            &passive_catalog,
        )
        .map_err(|e| e.to_string())?;

        let prog_mods = prog.stat_modifiers(&passive_catalog);
        let stats = aggregate_character_stats_with_progression(
            &BaseCharacterStats::default(),
            &prog_mods,
            &ExternalStatModifiers::default(),
            &eq,
            &item_catalog,
        );

        // Max HP: 100 base + 8 (1 Vitality) + 10 (Battle Origin) = 118.0
        assert!((stats.max_health - 118.0).abs() < 1e-4);
        // Flat Dmg: 4.0 (Iron Cleaver) + 1.5 (1 Might) + 1.0 (Battle Origin) + 2.5 (Heavy Impact) = 9.0
        assert!((stats.flat_strike_damage - 9.0).abs() < 1e-4);
        // Mult: 1.0 + 0.03 (Might) + 0.10 (Heavy Impact) = 1.13
        assert!((stats.damage_multiplier - 1.13).abs() < 1e-4);
        // Move: 1.0 + 0.015 (Agility) = 1.015
        assert!((stats.movement_speed_multiplier - 1.015).abs() < 1e-4);
        // Action: 1.0 + 0.02 (Agility) = 1.02
        assert!((stats.action_speed_multiplier - 1.02).abs() < 1e-4);
        // Evade still 0 damage.
        assert_eq!(compute_effective_skill_damage(0.0, &stats), 0.0);

        // Increasing max HP reconciles without refilling missing HP.
        let mut health = Health::from_parts(72.0, 100.0).map_err(|e| e.to_string())?;
        health
            .reconcile_max_health(stats.max_health)
            .map_err(|e| e.to_string())?;
        assert_eq!(health.current(), 72.0);
        assert_eq!(health.maximum(), 118.0);
        Ok(())
    }
}
