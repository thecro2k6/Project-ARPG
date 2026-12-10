//! Pure Rust Phase 5 core character attributes and derived stat modifier rules.
//!
//! Zero Bevy dependencies; preserves Level 1 Phase 1–4 baselines when attributes
//! remain at their starting base values.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::item::{StatId, StatModifier};

/// Starting base score for every core attribute at Level 1 (produces `0` bonus).
pub const BASE_ATTRIBUTE_VALUE: u32 = 5;

/// Upper cap per individual core attribute to bound progression scaling.
pub const MAX_ATTRIBUTE_VALUE: u32 = 50;

/// Bonus flat strike damage per point of [`AttributeId::Might`] above [`BASE_ATTRIBUTE_VALUE`].
pub const MIGHT_FLAT_DAMAGE_PER_POINT: f32 = 1.5;

/// Bonus strike damage percentage per point of [`AttributeId::Might`] above [`BASE_ATTRIBUTE_VALUE`].
pub const MIGHT_PERCENT_DAMAGE_PER_POINT: f32 = 0.03;

/// Bonus maximum health per point of [`AttributeId::Vitality`] above [`BASE_ATTRIBUTE_VALUE`].
pub const VITALITY_MAX_HEALTH_PER_POINT: f32 = 8.0;

/// Bonus action speed percentage per point of [`AttributeId::Agility`] above [`BASE_ATTRIBUTE_VALUE`].
pub const AGILITY_ACTION_SPEED_PER_POINT: f32 = 0.02;

/// Bonus movement speed percentage per point of [`AttributeId::Agility`] above [`BASE_ATTRIBUTE_VALUE`].
pub const AGILITY_MOVE_SPEED_PER_POINT: f32 = 0.015;

/// Character progression modifiers aggregated from allocated attributes and passive nodes.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct ProgressionStatModifiers {
    /// Additive flat strike damage (`>= 0.0`).
    pub flat_strike_damage: f32,
    /// Additive strike damage multiplier percentage (`0.10` = `+10%`).
    pub percent_strike_damage: f32,
    /// Additive flat maximum health (`>= 0.0`).
    pub max_health_bonus: f32,
    /// Additive planar movement speed percentage (`0.10` = `+10%`).
    pub movement_speed_percent: f32,
    /// Additive action speed percentage (`0.10` = `+10%`).
    pub action_speed_percent: f32,
}

impl ProgressionStatModifiers {
    /// Accumulates one [`StatModifier`] contribution cleanly.
    pub fn apply_modifier(&mut self, modifier: StatModifier) {
        if !modifier.value.is_finite() {
            return;
        }
        match modifier.stat {
            StatId::FlatStrikeDamage => self.flat_strike_damage += modifier.value,
            StatId::PercentStrikeDamage => self.percent_strike_damage += modifier.value,
            StatId::MaxHealthBonus => self.max_health_bonus += modifier.value,
            StatId::MovementSpeedPercent => self.movement_speed_percent += modifier.value,
            StatId::ActionSpeedPercent => self.action_speed_percent += modifier.value,
        }
    }

    /// Combines two [`ProgressionStatModifiers`] structs component-wise.
    #[must_use]
    pub fn combine(self, other: Self) -> Self {
        Self {
            flat_strike_damage: self.flat_strike_damage + other.flat_strike_damage,
            percent_strike_damage: self.percent_strike_damage + other.percent_strike_damage,
            max_health_bonus: self.max_health_bonus + other.max_health_bonus,
            movement_speed_percent: self.movement_speed_percent + other.movement_speed_percent,
            action_speed_percent: self.action_speed_percent + other.action_speed_percent,
        }
    }
}

/// Core character attribute identifiers supported in Phase 5.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AttributeId {
    /// Physical striking force (`+1.5 Flat Dmg`, `+3% Strike Dmg` per allocated point).
    Might,
    /// Physical resilience (`+8.0 Max HP` per allocated point).
    Vitality,
    /// Combat tempo and footwork (`+2% Action Speed`, `+1.5% Move Speed` per allocated point).
    Agility,
}

impl AttributeId {
    /// Returns all core attributes in stable UI/save iteration order.
    #[must_use]
    pub const fn all() -> [Self; 3] {
        [Self::Might, Self::Vitality, Self::Agility]
    }

    /// Human-readable display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Might => "Might",
            Self::Vitality => "Vitality",
            Self::Agility => "Agility",
        }
    }

    /// Concise summary of the per-point effect granted above [`BASE_ATTRIBUTE_VALUE`].
    #[must_use]
    pub const fn effect_summary(self) -> &'static str {
        match self {
            Self::Might => "+1.5 Flat Dmg, +3% Strike Dmg / pt",
            Self::Vitality => "+8.0 Max Health / pt",
            Self::Agility => "+2% Action Speed, +1.5% Move Speed / pt",
        }
    }
}

/// Errors produced when validating or adjusting core character attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttributeError {
    /// Attribute value was below [`BASE_ATTRIBUTE_VALUE`] or above [`MAX_ATTRIBUTE_VALUE`].
    OutOfBounds {
        /// Attribute that violated bounds.
        attribute: AttributeId,
        /// Invalid value encountered.
        value: u32,
    },
    /// Attempted to allocate past [`MAX_ATTRIBUTE_VALUE`].
    AtMaximumCap(AttributeId),
    /// Attempted to refund below [`BASE_ATTRIBUTE_VALUE`].
    AtBaseMinimum(AttributeId),
}

impl fmt::Display for AttributeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfBounds { attribute, value } => write!(
                f,
                "{} score {value} is outside allowed bounds {BASE_ATTRIBUTE_VALUE}..={MAX_ATTRIBUTE_VALUE}",
                attribute.label()
            ),
            Self::AtMaximumCap(attribute) => write!(
                f,
                "{} is already at maximum cap ({MAX_ATTRIBUTE_VALUE})",
                attribute.label()
            ),
            Self::AtBaseMinimum(attribute) => write!(
                f,
                "{} is already at starting base value ({BASE_ATTRIBUTE_VALUE})",
                attribute.label()
            ),
        }
    }
}

impl std::error::Error for AttributeError {}

/// Character core attribute totals (`base + allocated`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attributes {
    /// Current Might total (`BASE_ATTRIBUTE_VALUE..=MAX_ATTRIBUTE_VALUE`).
    pub might: u32,
    /// Current Vitality total (`BASE_ATTRIBUTE_VALUE..=MAX_ATTRIBUTE_VALUE`).
    pub vitality: u32,
    /// Current Agility total (`BASE_ATTRIBUTE_VALUE..=MAX_ATTRIBUTE_VALUE`).
    pub agility: u32,
}

impl Default for Attributes {
    fn default() -> Self {
        Self::baseline()
    }
}

impl Attributes {
    /// Starting Level-1 attribute values (`5 / 5 / 5`), contributing `0.0` bonuses.
    #[must_use]
    pub const fn baseline() -> Self {
        Self {
            might: BASE_ATTRIBUTE_VALUE,
            vitality: BASE_ATTRIBUTE_VALUE,
            agility: BASE_ATTRIBUTE_VALUE,
        }
    }

    /// Reads the score of `attribute`.
    #[must_use]
    pub const fn get(self, attribute: AttributeId) -> u32 {
        match attribute {
            AttributeId::Might => self.might,
            AttributeId::Vitality => self.vitality,
            AttributeId::Agility => self.agility,
        }
    }

    /// Returns allocated points above [`BASE_ATTRIBUTE_VALUE`] for `attribute`.
    #[must_use]
    pub const fn allocated_above_base(self, attribute: AttributeId) -> u32 {
        self.get(attribute).saturating_sub(BASE_ATTRIBUTE_VALUE)
    }

    /// Validates that every attribute lies within `BASE_ATTRIBUTE_VALUE..=MAX_ATTRIBUTE_VALUE`.
    pub fn validate(self) -> Result<(), AttributeError> {
        for attr in AttributeId::all() {
            let value = self.get(attr);
            if !(BASE_ATTRIBUTE_VALUE..=MAX_ATTRIBUTE_VALUE).contains(&value) {
                return Err(AttributeError::OutOfBounds {
                    attribute: attr,
                    value,
                });
            }
        }
        Ok(())
    }

    /// Total number of attribute points spent above starting baseline across all 3 attributes.
    pub fn total_spent_points(self) -> Result<u32, AttributeError> {
        self.validate()?;
        Ok(AttributeId::all()
            .into_iter()
            .map(|attr| self.allocated_above_base(attr))
            .sum())
    }

    /// Increments `attribute` by `1` if below [`MAX_ATTRIBUTE_VALUE`].
    pub fn increment(&mut self, attribute: AttributeId) -> Result<(), AttributeError> {
        let current = self.get(attribute);
        if current >= MAX_ATTRIBUTE_VALUE {
            return Err(AttributeError::AtMaximumCap(attribute));
        }
        *self.get_mut(attribute) = current + 1;
        Ok(())
    }

    /// Decrements `attribute` by `1` if above [`BASE_ATTRIBUTE_VALUE`].
    pub fn decrement(&mut self, attribute: AttributeId) -> Result<(), AttributeError> {
        let current = self.get(attribute);
        if current <= BASE_ATTRIBUTE_VALUE {
            return Err(AttributeError::AtBaseMinimum(attribute));
        }
        *self.get_mut(attribute) = current - 1;
        Ok(())
    }

    /// Converts all attribute investments above [`BASE_ATTRIBUTE_VALUE`] into stat modifiers.
    #[must_use]
    pub fn to_progression_modifiers(self) -> ProgressionStatModifiers {
        let might_pts = self.allocated_above_base(AttributeId::Might) as f32;
        let vit_pts = self.allocated_above_base(AttributeId::Vitality) as f32;
        let agi_pts = self.allocated_above_base(AttributeId::Agility) as f32;

        ProgressionStatModifiers {
            flat_strike_damage: might_pts * MIGHT_FLAT_DAMAGE_PER_POINT,
            percent_strike_damage: might_pts * MIGHT_PERCENT_DAMAGE_PER_POINT,
            max_health_bonus: vit_pts * VITALITY_MAX_HEALTH_PER_POINT,
            movement_speed_percent: agi_pts * AGILITY_MOVE_SPEED_PER_POINT,
            action_speed_percent: agi_pts * AGILITY_ACTION_SPEED_PER_POINT,
        }
    }

    const fn get_mut(&mut self, attribute: AttributeId) -> &mut u32 {
        match attribute {
            AttributeId::Might => &mut self.might,
            AttributeId::Vitality => &mut self.vitality,
            AttributeId::Agility => &mut self.agility,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_attributes_contribute_zero_stat_bonuses() -> Result<(), AttributeError> {
        let attrs = Attributes::baseline();
        assert_eq!(attrs.total_spent_points()?, 0);
        let mods = attrs.to_progression_modifiers();
        assert_eq!(mods, ProgressionStatModifiers::default());
        Ok(())
    }

    #[test]
    fn attribute_modifiers_scale_distinctly_across_might_vitality_and_agility()
    -> Result<(), AttributeError> {
        let mut attrs = Attributes::baseline();
        attrs.increment(AttributeId::Might)?;
        attrs.increment(AttributeId::Might)?;
        attrs.increment(AttributeId::Vitality)?;
        attrs.increment(AttributeId::Agility)?;
        attrs.increment(AttributeId::Agility)?;
        attrs.increment(AttributeId::Agility)?;

        assert_eq!(attrs.total_spent_points()?, 6);
        let mods = attrs.to_progression_modifiers();
        assert!((mods.flat_strike_damage - 3.0).abs() < 1e-6);
        assert!((mods.percent_strike_damage - 0.06).abs() < 1e-6);
        assert!((mods.max_health_bonus - 8.0).abs() < 1e-6);
        assert!((mods.action_speed_percent - 0.06).abs() < 1e-6);
        assert!((mods.movement_speed_percent - 0.045).abs() < 1e-6);
        Ok(())
    }

    #[test]
    fn attributes_enforce_base_floor_and_upper_cap() -> Result<(), AttributeError> {
        let mut attrs = Attributes::baseline();
        assert_eq!(
            attrs.decrement(AttributeId::Vitality),
            Err(AttributeError::AtBaseMinimum(AttributeId::Vitality))
        );

        let out_of_range = Attributes {
            might: 4,
            vitality: 5,
            agility: 5,
        };
        assert_eq!(
            out_of_range.validate(),
            Err(AttributeError::OutOfBounds {
                attribute: AttributeId::Might,
                value: 4,
            })
        );

        attrs.might = MAX_ATTRIBUTE_VALUE;
        assert_eq!(
            attrs.increment(AttributeId::Might),
            Err(AttributeError::AtMaximumCap(AttributeId::Might))
        );
        attrs.decrement(AttributeId::Might)?;
        assert_eq!(attrs.get(AttributeId::Might), MAX_ATTRIBUTE_VALUE - 1);
        Ok(())
    }
}
