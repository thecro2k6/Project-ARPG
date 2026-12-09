//! Strongly typed RON content definition schemas.

use arpg_domain::action::ActionSpec;
use arpg_domain::combat::EnemyCombatConfig;
use arpg_domain::evade::EvadeSpec;
use arpg_domain::ids::{EnemyArchetypeId, SkillId, ZoneId};
use arpg_domain::skills::SkillDefinition;
use arpg_domain::targeting::{AreaShape, TargetingMode};
use serde::{Deserialize, Serialize};

/// Current supported RON schema version for content files.
pub const CURRENT_CONTENT_VERSION: u32 = 1;

/// Minimal zone metadata definition used in content validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneMetadata {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable zone identifier (must use `zone.<name>`).
    pub id: ZoneId,
    /// Human-readable display name.
    pub display_name: String,
}

/// Versioned RON schema for Phase 3 player combat and defensive skills.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable skill identifier (`skill.<name>`).
    pub id: SkillId,
    /// Human-readable display name.
    pub display_name: String,
    /// Spatial targeting rule (`Directional`, `GroundTargeted`, `AreaRadius`, `OptionalEntityTargeted`).
    pub targeting: TargetingMode,
    /// Spatial strike geometry resolved during the active window.
    pub shape: AreaShape,
    /// Flat damage dealt on hit (`0.0` permitted for pure utility/evade skills).
    pub damage: f32,
    /// Maximum ground-target placement distance in metres (`>= 0.0`).
    pub max_cast_range: f32,
    /// Future composable resource cost (`>= 0.0`).
    pub resource_cost: f32,
    /// Action lifecycle timing, movement policies, cooldown, and cancellation rules.
    pub lifecycle: ActionSpec,
    /// Optional Evade displacement settings.
    pub evade: Option<EvadeSpec>,
}

impl SkillContentDefinition {
    /// Converts this RON record into a pure-domain [`SkillDefinition`].
    #[must_use]
    pub fn to_domain(&self) -> SkillDefinition {
        SkillDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            targeting: self.targeting,
            shape: self.shape,
            damage: self.damage,
            max_cast_range: self.max_cast_range,
            resource_cost: self.resource_cost,
            lifecycle: self.lifecycle.clone(),
            evade: self.evade,
        }
    }
}

/// Versioned RON schema for Phase 3 enemy combat and telegraph archetypes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnemyContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable enemy archetype identifier (`enemy.<name>`).
    pub id: EnemyArchetypeId,
    /// Human-readable display name.
    pub display_name: String,
    /// Maximum health (`> 0.0`).
    pub max_health: f32,
    /// Planar movement speed in metres per second (`> 0.0`).
    pub move_speed: f32,
    /// Aggro acquisition radius in metres (`> 0.0`).
    pub aggro_radius: f32,
    /// Chase leash radius from home position (`>= aggro_radius`).
    pub leash_radius: f32,
    /// Approach replan distance threshold (`>= 0.0`).
    pub retarget_threshold: f32,
    /// Distance within which the enemy enters `Telegraphing` (`> 0.0`).
    pub trigger_range: f32,
    /// Flat damage dealt on hit (`> 0.0`).
    pub damage: f32,
    /// Pre-commit telegraph duration in seconds (`> 0.0`).
    pub telegraph_seconds: f32,
    /// Active strike window duration in seconds (`> 0.0`).
    pub active_seconds: f32,
    /// Post-strike recovery window in seconds (`>= 0.0`).
    pub recovery_seconds: f32,
    /// Cooldown between attacks in seconds (`>= 0.0`).
    pub cooldown_seconds: f32,
    /// Spatial attack geometry locked on entering `Telegraphing`.
    pub attack_shape: AreaShape,
}

impl EnemyContentDefinition {
    /// Converts this RON record into a pure-domain [`EnemyCombatConfig`].
    #[must_use]
    pub fn to_domain(&self) -> EnemyCombatConfig {
        EnemyCombatConfig {
            archetype_id: self.id.clone(),
            display_name: self.display_name.clone(),
            max_health: self.max_health,
            move_speed: self.move_speed,
            aggro_radius: self.aggro_radius,
            leash_radius: self.leash_radius,
            retarget_threshold: self.retarget_threshold,
            trigger_range: self.trigger_range,
            damage: self.damage,
            telegraph_seconds: self.telegraph_seconds,
            active_seconds: self.active_seconds,
            recovery_seconds: self.recovery_seconds,
            cooldown_seconds: self.cooldown_seconds,
            attack_shape: self.attack_shape,
        }
    }
}
