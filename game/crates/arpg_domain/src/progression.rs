//! Pure Rust Phase 5 character progression aggregate: XP, leveling, attributes, and passives.
//!
//! Zero Bevy dependencies; enforces point-conservation invariants, monotonic multi-level
//! advancement, level cap clamping, prerequisite-checked passive allocation, and safe respec.

use std::collections::BTreeSet;
use std::fmt;

use crate::attributes::{AttributeError, AttributeId, Attributes, ProgressionStatModifiers};
use crate::ids::PassiveNodeId;
use crate::passives::PassiveCatalog;

/// Maximum achievable character level in Phase 5.
pub const MAX_CHARACTER_LEVEL: u32 = 10;

/// Attribute skill points awarded per gained character level.
pub const ATTRIBUTE_POINTS_PER_LEVEL: u32 = 2;

/// Passive graph skill points awarded per gained character level.
pub const PASSIVE_POINTS_PER_LEVEL: u32 = 1;

/// Maximum safe single-award XP ceiling to guard against corrupt huge awards.
pub const MAX_XP_AWARD_PER_EVENT: u64 = 1_000_000;

/// Returns XP required to advance from `level` to `level + 1`, or `None` at or above [`MAX_CHARACTER_LEVEL`].
#[must_use]
pub const fn xp_required_for_next_level(level: u32) -> Option<u64> {
    if level >= 1 && level < MAX_CHARACTER_LEVEL {
        Some(100 * (level as u64))
    } else {
        None
    }
}

/// Returns total cumulative attribute points earned by reaching `level` (`(level - 1) * 2`).
#[must_use]
pub const fn expected_attribute_points_for_level(level: u32) -> u32 {
    level
        .saturating_sub(1)
        .saturating_mul(ATTRIBUTE_POINTS_PER_LEVEL)
}

/// Returns total cumulative passive points earned by reaching `level` (`level - 1`).
#[must_use]
pub const fn expected_passive_points_for_level(level: u32) -> u32 {
    level.saturating_sub(1) * PASSIVE_POINTS_PER_LEVEL
}

/// Structured outcome emitted when awarding experience points to [`CharacterProgression`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XpAwardOutcome {
    /// Positive XP awarded in this event.
    pub awarded_xp: u64,
    /// Character level before awarding XP.
    pub previous_level: u32,
    /// Character level after awarding XP.
    pub new_level: u32,
    /// Number of levels gained (`0` if same level or already at max).
    pub levels_gained: u32,
    /// Remaining XP toward the next level (`0` when clamped at [`MAX_CHARACTER_LEVEL`]).
    pub current_xp: u64,
    /// Threshold required for the next level (`None` when at [`MAX_CHARACTER_LEVEL`]).
    pub next_level_xp: Option<u64>,
    /// `true` when XP overflow was clamped at [`MAX_CHARACTER_LEVEL`].
    pub clamped_at_max: bool,
}

/// Errors produced by XP awards, attribute adjustments, passive allocation/refund, or save restoration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressionError {
    /// Attempted to award `0` or out-of-range XP.
    InvalidXpAward(u64),
    /// Saved or constructed level is outside `1..=MAX_CHARACTER_LEVEL`.
    InvalidLevel(u32),
    /// Saved XP is inconsistent with current `level` threshold or cap clamp.
    InvalidXpForLevel {
        /// Character level.
        level: u32,
        /// Invalid XP value encountered.
        xp: u64,
    },
    /// Core attribute allocation or validation failed.
    Attribute(AttributeError),
    /// Insufficient unspent attribute points for requested allocation.
    NoAttributePointsAvailable,
    /// Attribute point accounting did not match character level earnings.
    AttributePointMismatch {
        /// Total spent + available points found.
        found: u32,
        /// Exact total points expected for level.
        expected: u32,
    },
    /// Referenced passive node is missing from [`PassiveCatalog`].
    UnknownPassiveNode(PassiveNodeId),
    /// Passive node was listed more than once in persisted data.
    DuplicatePassiveNode(PassiveNodeId),
    /// Passive node is already allocated.
    PassiveAlreadyAllocated(PassiveNodeId),
    /// Passive node is not currently allocated.
    PassiveNotAllocated(PassiveNodeId),
    /// Passive node requires an unallocated prerequisite node.
    PrerequisiteNotMet {
        /// Target passive node.
        node: PassiveNodeId,
        /// Missing prerequisite passive node.
        prerequisite: PassiveNodeId,
    },
    /// Insufficient unspent passive skill points for requested node cost.
    InsufficientPassivePoints {
        /// Points required by node.
        needed: u32,
        /// Currently available passive points.
        available: u32,
    },
    /// Refunding a passive node would orphan an allocated dependent node.
    DependentPassiveAllocated {
        /// Node requested for refund.
        node: PassiveNodeId,
        /// Allocated dependent node that relies on `node`.
        dependent: PassiveNodeId,
    },
    /// Passive point accounting did not match character level earnings.
    PassivePointMismatch {
        /// Total spent passive cost + available points found.
        found: u32,
        /// Exact total points expected for level.
        expected: u32,
    },
}

impl fmt::Display for ProgressionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidXpAward(amount) => {
                write!(
                    f,
                    "XP award must be within 1..={MAX_XP_AWARD_PER_EVENT}, got {amount}"
                )
            }
            Self::InvalidLevel(level) => {
                write!(
                    f,
                    "character level {level} is outside 1..={MAX_CHARACTER_LEVEL}"
                )
            }
            Self::InvalidXpForLevel { level, xp } => {
                write!(f, "saved XP {xp} is invalid for level {level}")
            }
            Self::Attribute(err) => err.fmt(f),
            Self::NoAttributePointsAvailable => {
                write!(f, "no unspent attribute points available")
            }
            Self::AttributePointMismatch { found, expected } => write!(
                f,
                "attribute point total {found} does not match expected level total {expected}"
            ),
            Self::UnknownPassiveNode(id) => {
                write!(f, "unknown passive node '{id}'")
            }
            Self::DuplicatePassiveNode(id) => {
                write!(f, "duplicate passive node '{id}' in saved progression")
            }
            Self::PassiveAlreadyAllocated(id) => {
                write!(f, "passive node '{id}' is already allocated")
            }
            Self::PassiveNotAllocated(id) => {
                write!(f, "passive node '{id}' is not allocated")
            }
            Self::PrerequisiteNotMet { node, prerequisite } => write!(
                f,
                "passive node '{node}' requires prerequisite '{prerequisite}'"
            ),
            Self::InsufficientPassivePoints { needed, available } => write!(
                f,
                "passive node requires {needed} point(s), only {available} available"
            ),
            Self::DependentPassiveAllocated { node, dependent } => write!(
                f,
                "cannot refund passive '{node}' while dependent node '{dependent}' is allocated"
            ),
            Self::PassivePointMismatch { found, expected } => write!(
                f,
                "passive point total {found} does not match expected level total {expected}"
            ),
        }
    }
}

impl std::error::Error for ProgressionError {}

/// Complete, invariant-enforcing pure-domain character progression state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CharacterProgression {
    level: u32,
    xp: u64,
    attributes: Attributes,
    available_attribute_points: u32,
    allocated_passives: BTreeSet<PassiveNodeId>,
    available_passive_points: u32,
}

impl Default for CharacterProgression {
    fn default() -> Self {
        Self::new()
    }
}

impl CharacterProgression {
    /// Creates a fresh Level-1 progression baseline with `0` XP and `5 / 5 / 5` attributes.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            level: 1,
            xp: 0,
            attributes: Attributes::baseline(),
            available_attribute_points: 0,
            allocated_passives: BTreeSet::new(),
            available_passive_points: 0,
        }
    }

    /// Reconstructs and strictly validates persisted progression state against `catalog`.
    pub fn from_parts_validated(
        level: u32,
        xp: u64,
        attributes: Attributes,
        available_attribute_points: u32,
        allocated_passive_nodes: &[PassiveNodeId],
        available_passive_points: u32,
        catalog: &PassiveCatalog,
    ) -> Result<Self, ProgressionError> {
        if !(1..=MAX_CHARACTER_LEVEL).contains(&level) {
            return Err(ProgressionError::InvalidLevel(level));
        }

        match xp_required_for_next_level(level) {
            Some(threshold) => {
                if xp >= threshold {
                    return Err(ProgressionError::InvalidXpForLevel { level, xp });
                }
            }
            None => {
                if xp != 0 {
                    return Err(ProgressionError::InvalidXpForLevel { level, xp });
                }
            }
        }

        let spent_attributes = attributes
            .total_spent_points()
            .map_err(ProgressionError::Attribute)?;
        let expected_attributes = expected_attribute_points_for_level(level);
        let found_attributes = spent_attributes.saturating_add(available_attribute_points);
        if found_attributes != expected_attributes {
            return Err(ProgressionError::AttributePointMismatch {
                found: found_attributes,
                expected: expected_attributes,
            });
        }

        let mut allocated_passives = BTreeSet::new();
        let mut spent_passive_points: u32 = 0;
        for id in allocated_passive_nodes {
            if !allocated_passives.insert(id.clone()) {
                return Err(ProgressionError::DuplicatePassiveNode(id.clone()));
            }
            let Some(def) = catalog.get(id) else {
                return Err(ProgressionError::UnknownPassiveNode(id.clone()));
            };
            spent_passive_points = spent_passive_points.saturating_add(def.point_cost);
        }

        // Validate every allocated node has all prerequisites allocated within the set.
        for id in &allocated_passives {
            let Some(def) = catalog.get(id) else {
                return Err(ProgressionError::UnknownPassiveNode(id.clone()));
            };
            for prereq in &def.prerequisites {
                if !allocated_passives.contains(prereq) {
                    return Err(ProgressionError::PrerequisiteNotMet {
                        node: id.clone(),
                        prerequisite: prereq.clone(),
                    });
                }
            }
        }

        let expected_passives = expected_passive_points_for_level(level);
        let found_passives = spent_passive_points.saturating_add(available_passive_points);
        if found_passives != expected_passives {
            return Err(ProgressionError::PassivePointMismatch {
                found: found_passives,
                expected: expected_passives,
            });
        }

        Ok(Self {
            level,
            xp,
            attributes,
            available_attribute_points,
            allocated_passives,
            available_passive_points,
        })
    }

    /// Current character level (`1..=MAX_CHARACTER_LEVEL`).
    #[must_use]
    pub const fn level(&self) -> u32 {
        self.level
    }

    /// Current XP accumulated toward the next level (`0` when at [`MAX_CHARACTER_LEVEL`]).
    #[must_use]
    pub const fn xp(&self) -> u64 {
        self.xp
    }

    /// XP required to advance from current level to next level (`None` at [`MAX_CHARACTER_LEVEL`]).
    #[must_use]
    pub const fn next_level_xp(&self) -> Option<u64> {
        xp_required_for_next_level(self.level)
    }

    /// Returns progress fraction in `[0.0, 1.0]` (`1.0` when at [`MAX_CHARACTER_LEVEL`]).
    #[must_use]
    pub fn xp_fraction(&self) -> f32 {
        match self.next_level_xp() {
            Some(threshold) if threshold > 0 => (self.xp as f32 / threshold as f32).clamp(0.0, 1.0),
            _ => 1.0,
        }
    }

    /// Current core attribute scores.
    #[must_use]
    pub const fn attributes(&self) -> Attributes {
        self.attributes
    }

    /// Number of unspent core attribute points available.
    #[must_use]
    pub const fn available_attribute_points(&self) -> u32 {
        self.available_attribute_points
    }

    /// Currently allocated passive node identifiers.
    #[must_use]
    pub const fn allocated_passives(&self) -> &BTreeSet<PassiveNodeId> {
        &self.allocated_passives
    }

    /// Number of unspent passive skill points available.
    #[must_use]
    pub const fn available_passive_points(&self) -> u32 {
        self.available_passive_points
    }

    /// Awards `amount` experience points cleanly, carrying excess across multiple level thresholds.
    ///
    /// At [`MAX_CHARACTER_LEVEL`], XP is clamped cleanly to `0`.
    pub fn award_xp(&mut self, amount: u64) -> Result<XpAwardOutcome, ProgressionError> {
        if amount == 0 || amount > MAX_XP_AWARD_PER_EVENT {
            return Err(ProgressionError::InvalidXpAward(amount));
        }

        let previous_level = self.level;
        if self.level >= MAX_CHARACTER_LEVEL {
            self.level = MAX_CHARACTER_LEVEL;
            self.xp = 0;
            return Ok(XpAwardOutcome {
                awarded_xp: amount,
                previous_level,
                new_level: self.level,
                levels_gained: 0,
                current_xp: 0,
                next_level_xp: None,
                clamped_at_max: true,
            });
        }

        self.xp = self.xp.saturating_add(amount);
        let mut levels_gained = 0_u32;
        let mut clamped_at_max = false;

        while let Some(threshold) = xp_required_for_next_level(self.level) {
            if self.xp < threshold {
                break;
            }
            self.xp -= threshold;
            self.level += 1;
            levels_gained += 1;
            self.available_attribute_points = self
                .available_attribute_points
                .saturating_add(ATTRIBUTE_POINTS_PER_LEVEL);
            self.available_passive_points = self
                .available_passive_points
                .saturating_add(PASSIVE_POINTS_PER_LEVEL);

            if self.level >= MAX_CHARACTER_LEVEL {
                self.level = MAX_CHARACTER_LEVEL;
                self.xp = 0;
                clamped_at_max = true;
                break;
            }
        }

        Ok(XpAwardOutcome {
            awarded_xp: amount,
            previous_level,
            new_level: self.level,
            levels_gained,
            current_xp: self.xp,
            next_level_xp: self.next_level_xp(),
            clamped_at_max,
        })
    }

    /// Allocates 1 available point into `attribute` without partial state mutation on failure.
    pub fn allocate_attribute(&mut self, attribute: AttributeId) -> Result<(), ProgressionError> {
        if self.available_attribute_points == 0 {
            return Err(ProgressionError::NoAttributePointsAvailable);
        }
        self.attributes
            .increment(attribute)
            .map_err(ProgressionError::Attribute)?;
        self.available_attribute_points -= 1;
        Ok(())
    }

    /// Refunds 1 point from `attribute` back into unspent points if above starting base.
    pub fn refund_attribute(&mut self, attribute: AttributeId) -> Result<(), ProgressionError> {
        self.attributes
            .decrement(attribute)
            .map_err(ProgressionError::Attribute)?;
        self.available_attribute_points = self.available_attribute_points.saturating_add(1);
        Ok(())
    }

    /// Validates whether `id` can currently be allocated against `catalog`.
    pub fn can_allocate_passive(
        &self,
        id: &PassiveNodeId,
        catalog: &PassiveCatalog,
    ) -> Result<(), ProgressionError> {
        let Some(def) = catalog.get(id) else {
            return Err(ProgressionError::UnknownPassiveNode(id.clone()));
        };
        if self.allocated_passives.contains(id) {
            return Err(ProgressionError::PassiveAlreadyAllocated(id.clone()));
        }
        for prereq in &def.prerequisites {
            if !self.allocated_passives.contains(prereq) {
                return Err(ProgressionError::PrerequisiteNotMet {
                    node: id.clone(),
                    prerequisite: prereq.clone(),
                });
            }
        }
        if self.available_passive_points < def.point_cost {
            return Err(ProgressionError::InsufficientPassivePoints {
                needed: def.point_cost,
                available: self.available_passive_points,
            });
        }
        Ok(())
    }

    /// Allocates passive node `id` if prerequisites are satisfied and points are sufficient.
    pub fn allocate_passive(
        &mut self,
        id: &PassiveNodeId,
        catalog: &PassiveCatalog,
    ) -> Result<(), ProgressionError> {
        self.can_allocate_passive(id, catalog)?;
        let Some(def) = catalog.get(id) else {
            return Err(ProgressionError::UnknownPassiveNode(id.clone()));
        };
        self.available_passive_points -= def.point_cost;
        self.allocated_passives.insert(id.clone());
        Ok(())
    }

    /// Validates whether `id` can currently be refunded without breaking prerequisite invariants.
    pub fn can_refund_passive(
        &self,
        id: &PassiveNodeId,
        catalog: &PassiveCatalog,
    ) -> Result<(), ProgressionError> {
        if catalog.get(id).is_none() {
            return Err(ProgressionError::UnknownPassiveNode(id.clone()));
        }
        if !self.allocated_passives.contains(id) {
            return Err(ProgressionError::PassiveNotAllocated(id.clone()));
        }
        for dependent in catalog.dependents_of(id) {
            if self.allocated_passives.contains(dependent) {
                return Err(ProgressionError::DependentPassiveAllocated {
                    node: id.clone(),
                    dependent: dependent.clone(),
                });
            }
        }
        Ok(())
    }

    /// Refunds passive node `id` when no allocated dependent node relies on it.
    pub fn refund_passive(
        &mut self,
        id: &PassiveNodeId,
        catalog: &PassiveCatalog,
    ) -> Result<(), ProgressionError> {
        self.can_refund_passive(id, catalog)?;
        let Some(def) = catalog.get(id) else {
            return Err(ProgressionError::UnknownPassiveNode(id.clone()));
        };
        self.allocated_passives.remove(id);
        self.available_passive_points =
            self.available_passive_points.saturating_add(def.point_cost);
        Ok(())
    }

    /// Resets all allocated attributes and passives back to Level-1 baselines at zero Phase 5 cost,
    /// restoring the exact cumulative attribute & passive points earned for the current level.
    pub fn respec_all(&mut self, _catalog: &PassiveCatalog) {
        self.attributes = Attributes::baseline();
        self.allocated_passives.clear();
        self.available_attribute_points = expected_attribute_points_for_level(self.level);
        self.available_passive_points = expected_passive_points_for_level(self.level);
    }

    /// Aggregates total stat modifiers contributed by core attributes and allocated passives.
    #[must_use]
    pub fn stat_modifiers(&self, catalog: &PassiveCatalog) -> ProgressionStatModifiers {
        let attr_mods = self.attributes.to_progression_modifiers();
        let passive_mods = catalog.aggregate_modifiers(&self.allocated_passives);
        attr_mods.combine(passive_mods)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Result<PassiveNodeId, crate::ids::IdError> {
        PassiveNodeId::parse(raw)
    }

    #[test]
    fn xp_award_handles_partial_progress_multi_level_carryover_and_max_cap()
    -> Result<(), ProgressionError> {
        let mut prog = CharacterProgression::new();
        assert_eq!(prog.level(), 1);
        assert_eq!(prog.xp(), 0);
        assert_eq!(prog.next_level_xp(), Some(100));

        // 0 XP is explicitly rejected.
        assert_eq!(prog.award_xp(0), Err(ProgressionError::InvalidXpAward(0)));

        // Ashen Stalker (60 XP) -> 60/100 Level 1.
        let out1 = prog.award_xp(60)?;
        assert_eq!(out1.levels_gained, 0);
        assert_eq!(prog.level(), 1);
        assert_eq!(prog.xp(), 60);

        // Ashen Mauler (110 XP) -> 170 total -> Level 2 with 70/200 XP!
        let out2 = prog.award_xp(110)?;
        assert_eq!(out2.previous_level, 1);
        assert_eq!(out2.new_level, 2);
        assert_eq!(out2.levels_gained, 1);
        assert_eq!(prog.xp(), 70);
        assert_eq!(prog.next_level_xp(), Some(200));
        assert_eq!(prog.available_attribute_points(), 2);
        assert_eq!(prog.available_passive_points(), 1);

        // 830 XP carries from Level 2 (70/200) through Levels 3 and 4 to Level 5.
        let out3 = prog.award_xp(830)?;
        assert_eq!(out3.levels_gained, 3);
        assert_eq!(prog.level(), 5);
        assert_eq!(prog.xp(), 0);
        assert_eq!(prog.available_attribute_points(), 8);
        assert_eq!(prog.available_passive_points(), 4);

        // Awarding massive XP reaches MAX_CHARACTER_LEVEL (10) and clamps XP cleanly to 0.
        let out4 = prog.award_xp(50_000)?;
        assert_eq!(prog.level(), MAX_CHARACTER_LEVEL);
        assert_eq!(prog.xp(), 0);
        assert_eq!(prog.next_level_xp(), None);
        assert!(out4.clamped_at_max);
        assert_eq!(prog.available_attribute_points(), 18);
        assert_eq!(prog.available_passive_points(), 9);

        // Further XP at max level preserves cap invariants without overflowing.
        let out5 = prog.award_xp(250)?;
        assert_eq!(out5.levels_gained, 0);
        assert!(out5.clamped_at_max);
        assert_eq!(prog.level(), MAX_CHARACTER_LEVEL);
        assert_eq!(prog.xp(), 0);
        Ok(())
    }

    #[test]
    fn passive_allocation_refund_dependencies_and_full_respec_enforce_graph_invariants()
    -> Result<(), Box<dyn std::error::Error>> {
        let catalog = PassiveCatalog::baseline_phase5();
        let mut prog = CharacterProgression::new();
        prog.award_xp(600)?; // L1->2(100) + L2->3(200) + L3->4(300) = Level 4 -> 3 passive pts, 6 attr pts.
        assert_eq!(prog.level(), 4);
        assert_eq!(prog.available_passive_points(), 3);
        assert_eq!(prog.available_attribute_points(), 6);

        let origin = id("passive.battle_origin")?;
        let impact = id("passive.heavy_impact")?;
        let keen = id("passive.keen_edge")?;
        let unknown = id("passive.does_not_exist")?;

        // Cannot allocate non-root without prerequisite.
        assert!(matches!(
            prog.allocate_passive(&impact, &catalog),
            Err(ProgressionError::PrerequisiteNotMet { .. })
        ));
        assert!(matches!(
            prog.allocate_passive(&unknown, &catalog),
            Err(ProgressionError::UnknownPassiveNode(_))
        ));

        prog.allocate_passive(&origin, &catalog)?;
        prog.allocate_passive(&impact, &catalog)?;
        prog.allocate_passive(&keen, &catalog)?;
        assert_eq!(prog.available_passive_points(), 0);

        // Cannot refund root or middle node while leaf depends on it.
        assert!(matches!(
            prog.refund_passive(&origin, &catalog),
            Err(ProgressionError::DependentPassiveAllocated { .. })
        ));
        assert!(matches!(
            prog.refund_passive(&impact, &catalog),
            Err(ProgressionError::DependentPassiveAllocated { .. })
        ));

        // Can refund leaf first, then parent.
        prog.refund_passive(&keen, &catalog)?;
        assert_eq!(prog.available_passive_points(), 1);
        prog.refund_passive(&impact, &catalog)?;
        assert_eq!(prog.available_passive_points(), 2);

        // Allocate attributes, then verify respec restores exact earned points.
        prog.allocate_attribute(AttributeId::Might)?;
        prog.allocate_attribute(AttributeId::Vitality)?;
        assert_eq!(prog.available_attribute_points(), 4);

        prog.respec_all(&catalog);
        assert!(prog.allocated_passives().is_empty());
        assert_eq!(prog.attributes(), Attributes::baseline());
        assert_eq!(prog.available_attribute_points(), 6);
        assert_eq!(prog.available_passive_points(), 3);
        Ok(())
    }

    #[test]
    fn from_parts_validated_rejects_corrupt_or_inconsistent_progression()
    -> Result<(), crate::ids::IdError> {
        let catalog = PassiveCatalog::baseline_phase5();
        let impact = id("passive.heavy_impact")?;
        let origin = id("passive.battle_origin")?;

        // Level out of bounds.
        assert!(matches!(
            CharacterProgression::from_parts_validated(
                0,
                0,
                Attributes::baseline(),
                0,
                &[],
                0,
                &catalog
            ),
            Err(ProgressionError::InvalidLevel(0))
        ));

        // XP exceeds level threshold (level 1 threshold is 100).
        assert!(matches!(
            CharacterProgression::from_parts_validated(
                1,
                100,
                Attributes::baseline(),
                0,
                &[],
                0,
                &catalog
            ),
            Err(ProgressionError::InvalidXpForLevel { level: 1, xp: 100 })
        ));

        // Mismatched attribute points.
        assert!(matches!(
            CharacterProgression::from_parts_validated(
                2,
                0,
                Attributes::baseline(),
                5,
                &[],
                1,
                &catalog
            ),
            Err(ProgressionError::AttributePointMismatch {
                found: 5,
                expected: 2
            })
        ));

        // Passive node missing prerequisite in save.
        assert!(matches!(
            CharacterProgression::from_parts_validated(
                2,
                0,
                Attributes::baseline(),
                2,
                &[impact],
                0,
                &catalog
            ),
            Err(ProgressionError::PrerequisiteNotMet { .. })
        ));

        // Duplicate passive node.
        assert!(matches!(
            CharacterProgression::from_parts_validated(
                3,
                0,
                Attributes::baseline(),
                4,
                &[origin.clone(), origin],
                0,
                &catalog
            ),
            Err(ProgressionError::DuplicatePassiveNode(_))
        ));
        Ok(())
    }
}
