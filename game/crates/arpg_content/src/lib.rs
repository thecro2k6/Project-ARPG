//! Data-driven RON content loading and validation for Project ARPG.

pub mod definitions;
pub mod loader;
pub mod validation;

pub use definitions::{
    CURRENT_CONTENT_VERSION, EnemyContentDefinition, ItemContentDefinition,
    LootTableContentDefinition, ModifierContentDefinition, PassiveNodeContentDefinition,
    SkillContentDefinition, ZoneMetadata,
};
pub use loader::{ContentBundle, ContentError, LoadedRecord, load_content_directory};
pub use validation::{ValidationIssue, validate_bundle};
