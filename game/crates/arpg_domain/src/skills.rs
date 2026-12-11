//! Pure Rust Phase 3 skill definitions, catalog, and baseline skill constructors.
//!
//! Defines four distinct PoE2-inspired player actions:
//! - `skill.basic_strike`: snappy directional melee arc
//! - `skill.heavy_strike`: high-commitment directional cleave
//! - `skill.area_burst`: ground-targeted radial AoE burst
//! - `skill.evade`: grid-validated active defensive dash (no automatic i-frames)

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::action::{ActionSpec, MovementPolicy, PhaseCancellationPolicy};
use crate::combat::CombatError;
use crate::evade::EvadeSpec;
use crate::ids::SkillId;
use crate::targeting::{AreaShape, TargetingMode};

/// Complete validated pure-domain definition of a player combat or defensive skill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillDefinition {
    /// Stable identifier (must use `skill.<name>`).
    pub id: SkillId,
    /// Human-readable display name.
    pub display_name: String,
    /// Targeting rule (`Directional`, `GroundTargeted`, `AreaRadius`, `OptionalEntityTargeted`).
    pub targeting: TargetingMode,
    /// Spatial strike geometry resolved during `Active`.
    pub shape: AreaShape,
    /// Flat damage dealt on valid hit (`0.0` allowed for utility/evade skills; `< 0.0` rejected).
    pub damage: f32,
    /// Maximum ground-target placement distance from caster in metres (`>= 0.0`).
    pub max_cast_range: f32,
    /// Composable future resource cost (`>= 0.0`; `0.0` in Phase 3).
    pub resource_cost: f32,
    /// Lifecycle timing, movement constraints, cooldown, and cancellation rules.
    pub lifecycle: ActionSpec,
    /// Optional Evade displacement configuration (required when `MovementProducing`).
    pub evade: Option<EvadeSpec>,
}

impl SkillDefinition {
    /// Validates all fields for finiteness, non-negative/positive bounds, and semantic consistency.
    pub fn validate(&self) -> Result<(), CombatError> {
        if self.display_name.trim().is_empty() {
            return Err(CombatError::InvalidSkillConfig(
                "display_name must not be empty",
            ));
        }
        if self.lifecycle.skill_id != self.id {
            return Err(CombatError::InvalidSkillConfig(
                "lifecycle.skill_id must match SkillDefinition.id",
            ));
        }
        if !self.damage.is_finite() || self.damage < 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "damage must be finite and non-negative",
            ));
        }
        if !self.max_cast_range.is_finite() || self.max_cast_range < 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "max_cast_range must be finite and non-negative",
            ));
        }
        if !self.resource_cost.is_finite() || self.resource_cost < 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "resource_cost must be finite and non-negative",
            ));
        }
        if matches!(self.targeting, TargetingMode::GroundTargeted) && self.max_cast_range <= 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "GroundTargeted skills must have max_cast_range > 0.0",
            ));
        }
        self.shape.validate()?;
        self.lifecycle.validate()?;

        let produces_evade_move = matches!(
            self.lifecycle.active_movement,
            MovementPolicy::MovementProducing
        );
        match (produces_evade_move, self.evade) {
            (true, Some(evade_spec)) => evade_spec.validate()?,
            (true, None) => {
                return Err(CombatError::InvalidSkillConfig(
                    "MovementProducing skill must provide EvadeSpec",
                ));
            }
            (false, Some(evade_spec)) => evade_spec.validate()?,
            (false, None) => {}
        }

        if !produces_evade_move && self.damage <= 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "offensive non-evade skills must have damage > 0.0",
            ));
        }

        Ok(())
    }
}

/// Deterministic skill catalog mapping stable [`SkillId`]s to validated [`SkillDefinition`]s.
#[derive(Debug, Clone, Default)]
pub struct SkillCatalog {
    skills: BTreeMap<SkillId, SkillDefinition>,
}

impl SkillCatalog {
    /// Builds a validated [`SkillCatalog`], rejecting duplicates or invalid skills.
    pub fn from_definitions(defs: Vec<SkillDefinition>) -> Result<Self, CombatError> {
        let mut skills = BTreeMap::new();
        for def in defs {
            def.validate()?;
            if skills.contains_key(&def.id) {
                return Err(CombatError::InvalidSkillConfig(
                    "duplicate SkillId in SkillCatalog",
                ));
            }
            skills.insert(def.id.clone(), def);
        }
        Ok(Self { skills })
    }

    /// Creates the provisional Phase 3 baseline skill catalog (`basic_strike`, `heavy_strike`, `area_burst`, `evade`).
    #[must_use]
    pub fn phase3_default() -> Self {
        let mut skills = BTreeMap::new();
        for def in [basic_strike(), heavy_strike(), area_burst(), evade()] {
            skills.insert(def.id.clone(), def);
        }
        Self { skills }
    }

    /// Looks up a skill definition by ID.
    #[must_use]
    pub fn get(&self, id: &SkillId) -> Option<&SkillDefinition> {
        self.skills.get(id)
    }

    /// Iterates over all skills in deterministic ID order.
    pub fn iter(&self) -> impl Iterator<Item = (&SkillId, &SkillDefinition)> {
        self.skills.iter()
    }
}

/// Parses a compile-time validated static skill identifier literal (`skill.<name>`).
#[must_use]
fn static_skill_id(raw: &str) -> SkillId {
    match SkillId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in skill ID '{raw}': {err}"),
    }
}

/// Provisional Phase 3 **Basic Strike** (`skill.basic_strike`): snappy directional melee arc.
#[must_use]
pub fn basic_strike() -> SkillDefinition {
    let id = static_skill_id("skill.basic_strike");
    SkillDefinition {
        id: id.clone(),
        display_name: "Basic Strike".to_owned(),
        targeting: TargetingMode::Directional,
        shape: AreaShape::MeleeSector {
            range: 2.1,
            half_angle_radians: 55.0_f32.to_radians(),
        },
        damage: 12.0,
        max_cast_range: 2.1,
        resource_cost: 0.0,
        lifecycle: ActionSpec {
            skill_id: id,
            windup_seconds: 0.16,
            active_seconds: 0.08,
            recovery_seconds: 0.22,
            cooldown_seconds: 0.0,
            windup_movement: MovementPolicy::StationaryCommitted,
            active_movement: MovementPolicy::StationaryCommitted,
            recovery_movement: MovementPolicy::MovementReduced {
                speed_multiplier: 0.55,
            },
            cancellation: PhaseCancellationPolicy {
                move_cancels_windup: false,
                move_cancels_active: false,
                move_cancels_recovery: true,
                evade_cancels_windup: true,
                evade_cancels_active: false,
                evade_cancels_recovery: true,
                skill_cancels_windup: false,
                skill_cancels_active: false,
                skill_cancels_recovery: true,
                damage_cancels_windup: false,
            },
            scales_with_action_speed: true,
            cooldown_starts_on_begin: false,
        },
        evade: None,
    }
}

/// Provisional Phase 3 **Heavy Strike** (`skill.heavy_strike`): committed high-damage forward cleave.
#[must_use]
pub fn heavy_strike() -> SkillDefinition {
    let id = static_skill_id("skill.heavy_strike");
    SkillDefinition {
        id: id.clone(),
        display_name: "Heavy Strike".to_owned(),
        targeting: TargetingMode::Directional,
        shape: AreaShape::MeleeCapsule {
            range: 2.7,
            half_width: 0.75,
        },
        damage: 28.0,
        max_cast_range: 2.7,
        resource_cost: 0.0,
        lifecycle: ActionSpec {
            skill_id: id,
            windup_seconds: 0.42,
            active_seconds: 0.10,
            recovery_seconds: 0.38,
            cooldown_seconds: 1.40,
            windup_movement: MovementPolicy::StationaryCommitted,
            active_movement: MovementPolicy::StationaryCommitted,
            recovery_movement: MovementPolicy::StationaryCommitted,
            cancellation: PhaseCancellationPolicy {
                move_cancels_windup: false,
                move_cancels_active: false,
                move_cancels_recovery: false,
                evade_cancels_windup: true,
                evade_cancels_active: false,
                evade_cancels_recovery: true,
                skill_cancels_windup: false,
                skill_cancels_active: false,
                skill_cancels_recovery: false,
                damage_cancels_windup: false,
            },
            scales_with_action_speed: true,
            cooldown_starts_on_begin: false,
        },
        evade: None,
    }
}

/// Provisional Phase 3 **Area Burst** (`skill.area_burst`): ground-targeted radial AoE burst.
#[must_use]
pub fn area_burst() -> SkillDefinition {
    let id = static_skill_id("skill.area_burst");
    SkillDefinition {
        id: id.clone(),
        display_name: "Area Burst".to_owned(),
        targeting: TargetingMode::GroundTargeted,
        shape: AreaShape::Circle { radius: 2.2 },
        damage: 22.0,
        max_cast_range: 7.5,
        resource_cost: 0.0,
        lifecycle: ActionSpec {
            skill_id: id,
            windup_seconds: 0.28,
            active_seconds: 0.10,
            recovery_seconds: 0.28,
            cooldown_seconds: 2.60,
            windup_movement: MovementPolicy::StationaryCommitted,
            active_movement: MovementPolicy::StationaryCommitted,
            recovery_movement: MovementPolicy::MovementReduced {
                speed_multiplier: 0.45,
            },
            cancellation: PhaseCancellationPolicy {
                move_cancels_windup: false,
                move_cancels_active: false,
                move_cancels_recovery: true,
                evade_cancels_windup: true,
                evade_cancels_active: false,
                evade_cancels_recovery: true,
                skill_cancels_windup: false,
                skill_cancels_active: false,
                skill_cancels_recovery: true,
                damage_cancels_windup: false,
            },
            scales_with_action_speed: true,
            cooldown_starts_on_begin: false,
        },
        evade: None,
    }
}

/// Provisional Phase 3 **Defensive Evade** (`skill.evade`): grid-validated dash with `grants_invulnerability: false`.
#[must_use]
pub fn evade() -> SkillDefinition {
    let id = static_skill_id("skill.evade");
    SkillDefinition {
        id: id.clone(),
        display_name: "Evade".to_owned(),
        targeting: TargetingMode::Directional,
        shape: AreaShape::Circle { radius: 0.05 },
        damage: 0.0,
        max_cast_range: 4.2,
        resource_cost: 0.0,
        lifecycle: ActionSpec {
            skill_id: id,
            windup_seconds: 0.02,
            active_seconds: 0.22,
            recovery_seconds: 0.14,
            cooldown_seconds: 1.10,
            windup_movement: MovementPolicy::StationaryCommitted,
            active_movement: MovementPolicy::MovementProducing,
            recovery_movement: MovementPolicy::StationaryCommitted,
            cancellation: PhaseCancellationPolicy {
                move_cancels_windup: false,
                move_cancels_active: false,
                move_cancels_recovery: false,
                evade_cancels_windup: false,
                evade_cancels_active: false,
                evade_cancels_recovery: false,
                skill_cancels_windup: false,
                skill_cancels_active: false,
                skill_cancels_recovery: false,
                damage_cancels_windup: false,
            },
            scales_with_action_speed: false,
            cooldown_starts_on_begin: true,
        },
        evade: Some(EvadeSpec {
            distance: 4.2,
            grants_invulnerability: false,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_phase3_skills_pass_validation() -> Result<(), CombatError> {
        let catalog = SkillCatalog::phase3_default();
        for (_, def) in catalog.iter() {
            def.validate()?;
        }
        assert!(
            catalog
                .get(&static_skill_id("skill.basic_strike"))
                .is_some()
        );
        assert!(
            catalog
                .get(&static_skill_id("skill.heavy_strike"))
                .is_some()
        );
        assert!(catalog.get(&static_skill_id("skill.area_burst")).is_some());
        assert!(catalog.get(&static_skill_id("skill.evade")).is_some());
        Ok(())
    }

    #[test]
    fn invalid_skill_definitions_are_rejected() {
        let mut neg_damage = basic_strike();
        neg_damage.damage = -1.0;
        assert!(neg_damage.validate().is_err());

        let mut nan_cooldown = heavy_strike();
        nan_cooldown.lifecycle.cooldown_seconds = f32::NAN;
        assert!(nan_cooldown.validate().is_err());

        let mut zero_radius = area_burst();
        zero_radius.shape = AreaShape::Circle { radius: 0.0 };
        assert!(zero_radius.validate().is_err());

        let mut bad_evade = evade();
        bad_evade.evade = Some(EvadeSpec {
            distance: -3.0,
            grants_invulnerability: false,
        });
        assert!(bad_evade.validate().is_err());

        let mut missing_evade_spec = evade();
        missing_evade_spec.evade = None;
        assert!(missing_evade_spec.validate().is_err());
    }
}
