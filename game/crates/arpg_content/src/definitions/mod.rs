//! Strongly typed RON content definition schemas.

use arpg_domain::action::ActionSpec;
use arpg_domain::boss::{BossAttackDefinition, BossDefinition, BossPhase};
use arpg_domain::campaign::{
    CampaignDefinition, CheckpointDef, EncounterDef, LocationTriggerDef, ObjectiveDefinition,
    ObjectiveRequirement, ObjectiveReward, ZoneDefinition, ZoneTransitionDef,
};
use arpg_domain::combat::EnemyCombatConfig;
use arpg_domain::crafting::CraftingRecipe;
use arpg_domain::evade::EvadeSpec;
use arpg_domain::ids::{
    BossAttackId, BossId, CampaignId, CheckpointId, EnemyArchetypeId, ItemDefinitionId,
    LootTableId, ModId, ObjectiveId, PassiveNodeId, RecipeId, SkillId, ZoneId,
};
use arpg_domain::item::{AffixDefinition, ItemCategory, ItemDefinition, StatModifier};
use arpg_domain::loot::{LootEntry, LootTable};
use arpg_domain::navigation::{ObstacleFootprint, PlanarPoint};
use arpg_domain::passives::PassiveNodeDefinition;
use arpg_domain::skills::SkillDefinition;
use arpg_domain::targeting::{AreaShape, TargetingMode};
use serde::{Deserialize, Serialize};

/// Current supported RON schema version for content files.
pub const CURRENT_CONTENT_VERSION: u32 = 1;

/// Authored walkable geometry, navigation bounds, transitions, checkpoints, and encounters for a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneLayoutContent {
    /// Square ground plane half-extent in metres (`> 0.0`).
    pub half_extent: f32,
    /// Uniform grid cell size in metres (`> 0.0`).
    pub cell_size: f32,
    /// Agent collision radius in metres (`>= 0.0`).
    pub agent_radius: f32,
    /// Maximum obstacle click-clamp radius in metres (`>= 0.0`).
    pub max_click_clamp_radius: f32,
    /// Default walkable planar entry coordinate for this zone.
    pub default_entry: PlanarPoint,
    /// Static circular/AABB obstacle footprints inside this zone.
    #[serde(default)]
    pub obstacles: Vec<ObstacleFootprint>,
    /// Authored interactive transitions exiting this zone.
    #[serde(default)]
    pub transitions: Vec<ZoneTransitionDef>,
    /// Authored checkpoints inside this zone.
    #[serde(default)]
    pub checkpoints: Vec<CheckpointDef>,
    /// Authored landmark triggers inside this zone.
    #[serde(default)]
    pub location_triggers: Vec<LocationTriggerDef>,
    /// Authored named enemy encounters inside this zone.
    #[serde(default)]
    pub encounters: Vec<EncounterDef>,
}

/// Zone metadata and optional Phase 6 layout/encounter/transition geometry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneMetadata {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable zone identifier (must use `zone.<name>`).
    pub id: ZoneId,
    /// Human-readable display name.
    pub display_name: String,
    /// Authored Phase 6 navigation, obstacle, transition, checkpoint, and encounter layout.
    #[serde(default)]
    pub layout: Option<ZoneLayoutContent>,
}

impl ZoneMetadata {
    /// Converts this zone record into a pure-domain [`ZoneDefinition`] if `layout` is authored.
    #[must_use]
    pub fn to_zone_definition(&self) -> Option<ZoneDefinition> {
        let layout = self.layout.as_ref()?;
        Some(ZoneDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            half_extent: layout.half_extent,
            cell_size: layout.cell_size,
            agent_radius: layout.agent_radius,
            max_click_clamp_radius: layout.max_click_clamp_radius,
            default_entry: layout.default_entry,
            obstacles: layout.obstacles.clone(),
            transitions: layout.transitions.clone(),
            checkpoints: layout.checkpoints.clone(),
            location_triggers: layout.location_triggers.clone(),
            encounters: layout.encounters.clone(),
        })
    }
}

/// Versioned RON schema for Phase 6 campaign objective DAG nodes (`objectives/*.ron`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable objective identifier (`obj.<name>`).
    pub id: ObjectiveId,
    /// Human-readable objective title shown in Campaign HUD.
    pub display_name: String,
    /// Player-facing objective instructions.
    pub description: String,
    /// Prerequisite objectives that must complete before this objective activates.
    #[serde(default)]
    pub prerequisites: Vec<ObjectiveId>,
    /// Completion condition triggered by gameplay events.
    pub requirement: ObjectiveRequirement,
    /// Optional idempotent reward granted once on completion.
    #[serde(default)]
    pub reward: Option<ObjectiveReward>,
}

impl ObjectiveContentDefinition {
    /// Converts this RON record into a pure-domain [`ObjectiveDefinition`].
    #[must_use]
    pub fn to_domain(&self) -> ObjectiveDefinition {
        ObjectiveDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            description: self.description.clone(),
            prerequisites: self.prerequisites.clone(),
            requirement: self.requirement.clone(),
            reward: self.reward.clone(),
        }
    }
}

/// Versioned RON schema for Phase 6 campaign manifests (`campaigns/*.ron`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CampaignContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable campaign identifier (`campaign.<name>`).
    pub id: CampaignId,
    /// Human-readable campaign title.
    pub display_name: String,
    /// Starting zone identifier (`zone.<name>`).
    pub starting_zone: ZoneId,
    /// Optional initial active checkpoint in `starting_zone`.
    #[serde(default)]
    pub starting_checkpoint: Option<CheckpointId>,
    /// Authored ordered list of zone IDs participating in this campaign.
    pub zones: Vec<ZoneId>,
}

impl CampaignContentDefinition {
    /// Assembles a pure-domain [`CampaignDefinition`] from resolved zone and objective records.
    #[must_use]
    pub fn to_domain(
        &self,
        zones: Vec<ZoneDefinition>,
        objectives: Vec<ObjectiveDefinition>,
    ) -> CampaignDefinition {
        CampaignDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            starting_zone: self.starting_zone.clone(),
            starting_checkpoint: self.starting_checkpoint.clone(),
            zones,
            objectives,
        }
    }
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

/// Versioned RON schema for Phase 3/4 enemy combat, telegraph, and loot archetypes.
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
    /// Experience points awarded to the player strictly once on enemy death (`1..=100_000`).
    pub xp_reward: u32,
    /// Optional deterministic loot table dropped once upon defeat.
    #[serde(default)]
    pub loot_table_id: Option<LootTableId>,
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
            xp_reward: self.xp_reward,
            loot_table_id: self.loot_table_id.clone(),
        }
    }
}

/// Versioned RON schema for Phase 4 rolled item modifiers/affixes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModifierContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable modifier identifier (`mod.<name>`).
    pub id: ModId,
    /// Human-readable affix name.
    pub display_name: String,
    /// Equippable categories eligible to roll this modifier.
    pub allowed_categories: Vec<ItemCategory>,
    /// Stat bonus applied when present on an item.
    pub modifier: StatModifier,
    /// Relative roll weight (`> 0`).
    pub weight: u32,
}

impl ModifierContentDefinition {
    /// Converts this RON record into a pure-domain [`AffixDefinition`].
    #[must_use]
    pub fn to_domain(&self) -> AffixDefinition {
        AffixDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            allowed_categories: self.allowed_categories.clone(),
            modifier: self.modifier,
            weight: self.weight,
        }
    }
}

/// Versioned RON schema for Phase 4 base item definitions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable item identifier (`item.<name>`).
    pub id: ItemDefinitionId,
    /// Human-readable item name.
    pub display_name: String,
    /// Category governing equipment slot compatibility.
    pub category: ItemCategory,
    /// Maximum stack count (`1` for equipment, `>= 1` for stackables).
    pub max_stack: u32,
    /// Base implicit stat modifiers on every instance of this item.
    #[serde(default)]
    pub implicit_modifiers: Vec<StatModifier>,
}

impl ItemContentDefinition {
    /// Converts this RON record into a pure-domain [`ItemDefinition`].
    #[must_use]
    pub fn to_domain(&self) -> ItemDefinition {
        ItemDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            category: self.category,
            max_stack: self.max_stack,
            implicit_modifiers: self.implicit_modifiers.clone(),
        }
    }
}

/// Versioned RON schema for Phase 4 deterministic enemy loot tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootTableContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable loot table identifier (`loot.<name>`).
    pub id: LootTableId,
    /// Human-readable loot table label.
    pub display_name: String,
    /// Explicit empty-drop weight (`>= 0`).
    pub no_drop_weight: u32,
    /// Minimum rolls per trigger (`>= 1`).
    pub min_rolls: u8,
    /// Maximum rolls per trigger (`>= min_rolls`).
    pub max_rolls: u8,
    /// Weighted item drop entries.
    pub entries: Vec<LootEntry>,
}

impl LootTableContentDefinition {
    /// Converts this RON record into a pure-domain [`LootTable`].
    #[must_use]
    pub fn to_domain(&self) -> LootTable {
        LootTable {
            id: self.id.clone(),
            no_drop_weight: self.no_drop_weight,
            min_rolls: self.min_rolls,
            max_rolls: self.max_rolls,
            entries: self.entries.clone(),
        }
    }
}

/// Versioned RON schema for Phase 5 passive progression graph nodes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PassiveNodeContentDefinition {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable passive node identifier (`passive.<name>`).
    pub id: PassiveNodeId,
    /// Human-readable display title shown in the progression UI.
    pub display_name: String,
    /// Concise effect and build flavor description.
    pub description: String,
    /// Passive skill point cost to allocate (`1..=10`).
    pub point_cost: u32,
    /// Prerequisite passive nodes (`[]` for root nodes).
    #[serde(default)]
    pub prerequisites: Vec<PassiveNodeId>,
    /// Bounded stat modifiers granted while allocated.
    pub modifiers: Vec<StatModifier>,
}

impl PassiveNodeContentDefinition {
    /// Converts this RON record into a pure-domain [`PassiveNodeDefinition`].
    #[must_use]
    pub fn to_domain(&self) -> PassiveNodeDefinition {
        PassiveNodeDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            description: self.description.clone(),
            point_cost: self.point_cost,
            prerequisites: self.prerequisites.clone(),
            modifiers: self.modifiers.clone(),
        }
    }
}

/// Versioned RON schema for the Phase 7 multi-phase boss definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossContentDefinition {
    pub content_version: u32,
    pub id: BossId,
    pub display_name: String,
    pub max_health: f32,
    pub phase_two_threshold: f32,
    pub phase_three_threshold: f32,
    pub attacks: Vec<BossAttackContentDefinition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossAttackContentDefinition {
    pub id: BossAttackId,
    pub phases: Vec<BossPhase>,
    pub shape: AreaShape,
    pub damage: f32,
    pub windup_seconds: f32,
    pub active_seconds: f32,
    pub recovery_seconds: f32,
    pub cooldown_seconds: f32,
}

impl BossContentDefinition {
    #[must_use]
    pub fn to_domain(&self) -> BossDefinition {
        BossDefinition {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            max_health: self.max_health,
            phase_two_threshold: self.phase_two_threshold,
            phase_three_threshold: self.phase_three_threshold,
            attacks: self
                .attacks
                .iter()
                .map(|attack| BossAttackDefinition {
                    id: attack.id.clone(),
                    phases: attack.phases.clone(),
                    shape: attack.shape,
                    damage: attack.damage,
                    windup_seconds: attack.windup_seconds,
                    active_seconds: attack.active_seconds,
                    recovery_seconds: attack.recovery_seconds,
                    cooldown_seconds: attack.cooldown_seconds,
                })
                .collect(),
        }
    }
}

/// Versioned RON schema for a bounded deterministic crafting recipe.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CraftingRecipeContentDefinition {
    pub content_version: u32,
    pub id: RecipeId,
    pub display_name: String,
    pub material_id: ItemDefinitionId,
    pub normal_to_magic_cost: u32,
    pub magic_to_rare_cost: u32,
    pub allowed_categories: Vec<ItemCategory>,
}

impl CraftingRecipeContentDefinition {
    #[must_use]
    pub fn to_domain(&self) -> CraftingRecipe {
        CraftingRecipe {
            id: self.id.clone(),
            display_name: self.display_name.clone(),
            material_id: self.material_id.clone(),
            normal_to_magic_cost: self.normal_to_magic_cost,
            magic_to_rare_cost: self.magic_to_rare_cost,
            allowed_categories: self.allowed_categories.clone(),
        }
    }
}
