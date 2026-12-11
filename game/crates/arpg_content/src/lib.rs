//! Data-driven RON content loading and validation for Project ARPG.

pub mod definitions;
pub mod loader;
pub mod validation;

pub use definitions::{
    BossAttackContentDefinition, BossContentDefinition, CURRENT_CONTENT_VERSION,
    CampaignContentDefinition, CraftingRecipeContentDefinition, EnemyContentDefinition,
    ItemContentDefinition, LootTableContentDefinition, ModifierContentDefinition,
    ObjectiveContentDefinition, PassiveNodeContentDefinition, SkillContentDefinition,
    ZoneLayoutContent, ZoneMetadata,
};
pub use loader::{ContentBundle, ContentError, LoadedRecord, load_content_directory};
pub use validation::{ValidationIssue, validate_bundle};
