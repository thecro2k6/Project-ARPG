//! Filesystem RON loader for content definitions.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::definitions::{
    BossContentDefinition, CampaignContentDefinition, CraftingRecipeContentDefinition,
    EnemyContentDefinition, ItemContentDefinition, LootTableContentDefinition,
    ModifierContentDefinition, ObjectiveContentDefinition, PassiveNodeContentDefinition,
    SkillContentDefinition, ZoneMetadata,
};

/// A deserialized content record paired with its source path.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedRecord<T> {
    /// Path to the RON file on disk.
    pub source_path: PathBuf,
    /// Parsed definition payload.
    pub data: T,
}

/// Collection of all content definitions loaded from a content root.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct ContentBundle {
    /// Loaded zone metadata and optional Phase 6 layout definitions.
    pub zones: Vec<LoadedRecord<ZoneMetadata>>,
    /// Loaded player skill and Evade definitions.
    pub skills: Vec<LoadedRecord<SkillContentDefinition>>,
    /// Loaded enemy combat/telegraph archetype definitions.
    pub enemies: Vec<LoadedRecord<EnemyContentDefinition>>,
    /// Loaded rolled item modifier definitions.
    pub modifiers: Vec<LoadedRecord<ModifierContentDefinition>>,
    /// Loaded base item definitions.
    pub items: Vec<LoadedRecord<ItemContentDefinition>>,
    /// Loaded deterministic enemy loot tables.
    pub loot_tables: Vec<LoadedRecord<LootTableContentDefinition>>,
    /// Loaded Phase 5 passive progression nodes.
    pub passives: Vec<LoadedRecord<PassiveNodeContentDefinition>>,
    /// Loaded Phase 6 campaign objective DAG nodes.
    pub objectives: Vec<LoadedRecord<ObjectiveContentDefinition>>,
    /// Loaded Phase 6 campaign manifests.
    pub campaigns: Vec<LoadedRecord<CampaignContentDefinition>>,
    /// Loaded Phase 7 boss definitions.
    pub bosses: Vec<LoadedRecord<BossContentDefinition>>,
    /// Loaded Phase 7 crafting recipes.
    pub recipes: Vec<LoadedRecord<CraftingRecipeContentDefinition>>,
}

/// Errors encountered while reading or deserializing content definitions.
#[derive(Debug)]
pub enum ContentError {
    /// The provided root path does not exist or is not a directory.
    InvalidRoot(PathBuf),
    /// The content root does not contain the required zones directory.
    MissingZonesDirectory(PathBuf),
    /// The zones directory contains no RON files to validate.
    NoZoneFiles(PathBuf),
    /// An existing skills directory contains no RON files.
    NoSkillFiles(PathBuf),
    /// An existing enemies directory contains no RON files.
    NoEnemyFiles(PathBuf),
    /// An existing modifiers directory contains no RON files.
    NoModifierFiles(PathBuf),
    /// An existing items directory contains no RON files.
    NoItemFiles(PathBuf),
    /// An existing loot_tables directory contains no RON files.
    NoLootTableFiles(PathBuf),
    /// An existing passives directory contains no RON files.
    NoPassiveFiles(PathBuf),
    /// An existing objectives directory contains no RON files.
    NoObjectiveFiles(PathBuf),
    /// An existing campaigns directory contains no RON files.
    NoCampaignFiles(PathBuf),
    /// An existing bosses directory contains no RON files.
    NoBossFiles(PathBuf),
    /// An existing recipes directory contains no RON files.
    NoRecipeFiles(PathBuf),
    /// An I/O error occurred while accessing a path.
    Io {
        /// Path that failed.
        path: PathBuf,
        /// Underlying I/O error.
        source: std::io::Error,
    },
    /// RON deserialization failed for a content file.
    RonParse {
        /// Path that failed to parse.
        path: PathBuf,
        /// Underlying RON parser error.
        source: Box<ron::error::SpannedError>,
    },
}

impl fmt::Display for ContentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoot(path) => {
                write!(
                    f,
                    "content root '{}' does not exist or is not a directory",
                    path.display()
                )
            }
            Self::MissingZonesDirectory(path) => write!(
                f,
                "content root '{}' is missing the required 'zones' directory",
                path.display()
            ),
            Self::NoZoneFiles(path) => write!(
                f,
                "zones directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoSkillFiles(path) => write!(
                f,
                "skills directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoEnemyFiles(path) => write!(
                f,
                "enemies directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoModifierFiles(path) => write!(
                f,
                "modifiers directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoItemFiles(path) => write!(
                f,
                "items directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoLootTableFiles(path) => write!(
                f,
                "loot_tables directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoPassiveFiles(path) => write!(
                f,
                "passives directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoObjectiveFiles(path) => write!(
                f,
                "objectives directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoCampaignFiles(path) => write!(
                f,
                "campaigns directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoBossFiles(path) => write!(
                f,
                "bosses directory '{}' contains no RON files",
                path.display()
            ),
            Self::NoRecipeFiles(path) => write!(
                f,
                "recipes directory '{}' contains no RON files",
                path.display()
            ),
            Self::Io { path, source } => {
                write!(f, "failed to read '{}': {source}", path.display())
            }
            Self::RonParse { path, source } => {
                write!(f, "failed to parse RON in '{}': {source}", path.display())
            }
        }
    }
}

impl std::error::Error for ContentError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InvalidRoot(_)
            | Self::MissingZonesDirectory(_)
            | Self::NoZoneFiles(_)
            | Self::NoSkillFiles(_)
            | Self::NoEnemyFiles(_)
            | Self::NoModifierFiles(_)
            | Self::NoItemFiles(_)
            | Self::NoLootTableFiles(_)
            | Self::NoPassiveFiles(_)
            | Self::NoObjectiveFiles(_)
            | Self::NoCampaignFiles(_)
            | Self::NoBossFiles(_)
            | Self::NoRecipeFiles(_) => None,
            Self::Io { source, .. } => Some(source),
            Self::RonParse { source, .. } => Some(source.as_ref()),
        }
    }
}

/// Loads all supported RON content definitions under `root`.
pub fn load_content_directory(root: &Path) -> Result<ContentBundle, ContentError> {
    if !root.is_dir() {
        return Err(ContentError::InvalidRoot(root.to_path_buf()));
    }

    let mut bundle = ContentBundle::default();

    let zones_dir = root.join("zones");
    if !zones_dir.is_dir() {
        return Err(ContentError::MissingZonesDirectory(zones_dir));
    }

    let zone_files = collect_ron_files(&zones_dir)?;
    if zone_files.is_empty() {
        return Err(ContentError::NoZoneFiles(zones_dir));
    }
    bundle.zones = parse_ron_records(&zone_files)?;

    let skills_dir = root.join("skills");
    if skills_dir.is_dir() {
        let skill_files = collect_ron_files(&skills_dir)?;
        if skill_files.is_empty() {
            return Err(ContentError::NoSkillFiles(skills_dir));
        }
        bundle.skills = parse_ron_records(&skill_files)?;
    }

    let enemies_dir = root.join("enemies");
    if enemies_dir.is_dir() {
        let enemy_files = collect_ron_files(&enemies_dir)?;
        if enemy_files.is_empty() {
            return Err(ContentError::NoEnemyFiles(enemies_dir));
        }
        bundle.enemies = parse_ron_records(&enemy_files)?;
    }

    let modifiers_dir = root.join("modifiers");
    if modifiers_dir.is_dir() {
        let mod_files = collect_ron_files(&modifiers_dir)?;
        if mod_files.is_empty() {
            return Err(ContentError::NoModifierFiles(modifiers_dir));
        }
        bundle.modifiers = parse_ron_records(&mod_files)?;
    }

    let items_dir = root.join("items");
    if items_dir.is_dir() {
        let item_files = collect_ron_files(&items_dir)?;
        if item_files.is_empty() {
            return Err(ContentError::NoItemFiles(items_dir));
        }
        bundle.items = parse_ron_records(&item_files)?;
    }

    let loot_dir = root.join("loot_tables");
    if loot_dir.is_dir() {
        let loot_files = collect_ron_files(&loot_dir)?;
        if loot_files.is_empty() {
            return Err(ContentError::NoLootTableFiles(loot_dir));
        }
        bundle.loot_tables = parse_ron_records(&loot_files)?;
    }

    let passives_dir = root.join("passives");
    if passives_dir.is_dir() {
        let passive_files = collect_ron_files(&passives_dir)?;
        if passive_files.is_empty() {
            return Err(ContentError::NoPassiveFiles(passives_dir));
        }
        bundle.passives = parse_ron_records(&passive_files)?;
    }

    let objectives_dir = root.join("objectives");
    if objectives_dir.is_dir() {
        let objective_files = collect_ron_files(&objectives_dir)?;
        if objective_files.is_empty() {
            return Err(ContentError::NoObjectiveFiles(objectives_dir));
        }
        bundle.objectives = parse_ron_records(&objective_files)?;
    }

    let campaigns_dir = root.join("campaigns");
    if campaigns_dir.is_dir() {
        let campaign_files = collect_ron_files(&campaigns_dir)?;
        if campaign_files.is_empty() {
            return Err(ContentError::NoCampaignFiles(campaigns_dir));
        }
        bundle.campaigns = parse_ron_records(&campaign_files)?;
    }

    let bosses_dir = root.join("bosses");
    if bosses_dir.is_dir() {
        let files = collect_ron_files(&bosses_dir)?;
        if files.is_empty() {
            return Err(ContentError::NoBossFiles(bosses_dir));
        }
        bundle.bosses = parse_ron_records(&files)?;
    }

    let recipes_dir = root.join("recipes");
    if recipes_dir.is_dir() {
        let files = collect_ron_files(&recipes_dir)?;
        if files.is_empty() {
            return Err(ContentError::NoRecipeFiles(recipes_dir));
        }
        bundle.recipes = parse_ron_records(&files)?;
    }

    Ok(bundle)
}

fn parse_ron_records<T: DeserializeOwned>(
    paths: &[PathBuf],
) -> Result<Vec<LoadedRecord<T>>, ContentError> {
    let mut records = Vec::with_capacity(paths.len());
    for path in paths {
        let contents = fs::read_to_string(path).map_err(|source| ContentError::Io {
            path: path.clone(),
            source,
        })?;
        let data: T = ron::from_str(&contents).map_err(|source| ContentError::RonParse {
            path: path.clone(),
            source: Box::new(source),
        })?;
        records.push(LoadedRecord {
            source_path: path.clone(),
            data,
        });
    }
    Ok(records)
}

fn collect_ron_files(dir: &Path) -> Result<Vec<PathBuf>, ContentError> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).map_err(|source| ContentError::Io {
        path: dir.to_path_buf(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| ContentError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            files.extend(collect_ron_files(&path)?);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("ron") {
            files.push(path);
        }
    }

    files.sort();
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_content_root_without_zones_directory() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
        assert!(matches!(
            load_content_directory(&root),
            Err(ContentError::MissingZonesDirectory(_))
        ));
    }

    #[test]
    fn rejects_missing_content_root() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/does-not-exist");
        assert!(matches!(
            load_content_directory(&root),
            Err(ContentError::InvalidRoot(_))
        ));
    }

    #[test]
    fn rejects_zones_directory_without_ron_files() -> std::io::Result<()> {
        let root =
            std::env::temp_dir().join(format!("project-arpg-empty-content-{}", std::process::id()));
        let zones = root.join("zones");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&zones)?;

        let result = load_content_directory(&root);
        let cleanup_result = fs::remove_dir_all(&root);

        assert!(matches!(result, Err(ContentError::NoZoneFiles(_))));
        cleanup_result?;
        Ok(())
    }

    #[test]
    fn loads_full_assets_data_directory_including_phase7_content() -> Result<(), ContentError> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/data");
        let bundle = load_content_directory(&root)?;
        assert_eq!(bundle.zones.len(), 3);
        assert_eq!(bundle.skills.len(), 4);
        assert_eq!(bundle.enemies.len(), 2);
        assert_eq!(bundle.modifiers.len(), 5);
        assert_eq!(bundle.items.len(), 6);
        assert_eq!(bundle.loot_tables.len(), 3);
        assert_eq!(bundle.passives.len(), 7);
        assert_eq!(bundle.objectives.len(), 4);
        assert_eq!(bundle.campaigns.len(), 1);
        assert_eq!(bundle.bosses.len(), 1);
        assert_eq!(bundle.recipes.len(), 1);
        Ok(())
    }
}
