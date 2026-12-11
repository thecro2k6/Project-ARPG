//! Cross-definition content validation rules.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};

use arpg_domain::campaign::{CampaignCatalog, CampaignError};
use arpg_domain::item::ItemCatalog;
use arpg_domain::passives::PassiveCatalog;

use crate::definitions::CURRENT_CONTENT_VERSION;
use crate::loader::ContentBundle;

/// A single validation problem found in a [`ContentBundle`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationIssue {
    /// A content file declared an unsupported `content_version`.
    UnsupportedVersion {
        /// File path of the offending record.
        path: PathBuf,
        /// Version found in the file.
        found: u32,
        /// Version expected by this build.
        expected: u32,
    },
    /// Two or more definitions share the same content identifier.
    DuplicateId {
        /// Duplicated identifier string.
        id: String,
        /// First file defining the ID.
        first_path: PathBuf,
        /// Conflicting file defining the same ID.
        duplicate_path: PathBuf,
    },
    /// A definition has an empty or whitespace-only display name.
    EmptyDisplayName {
        /// File path of the offending record.
        path: PathBuf,
        /// Identifier of the offending record.
        id: String,
    },
    /// A skill definition failed domain validation.
    InvalidSkill {
        /// File path of the offending skill record.
        path: PathBuf,
        /// Skill identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// An enemy archetype definition failed domain validation or referenced a missing loot table.
    InvalidEnemy {
        /// File path of the offending enemy record.
        path: PathBuf,
        /// Enemy archetype identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// A modifier definition failed domain validation.
    InvalidModifier {
        /// File path of the offending modifier record.
        path: PathBuf,
        /// Modifier identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// An item definition failed domain validation.
    InvalidItem {
        /// File path of the offending item record.
        path: PathBuf,
        /// Item identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// A loot table definition failed domain validation or referenced missing items.
    InvalidLootTable {
        /// File path of the offending loot table record.
        path: PathBuf,
        /// Loot table identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// A passive node or passive graph failed domain validation (cycle, missing prerequisite, unreachable node).
    InvalidPassive {
        /// File path of the offending passive record (or passives root summary).
        path: PathBuf,
        /// Passive identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// A zone layout failed navigation or enemy archetype validation.
    InvalidZone {
        /// File path of the offending zone record.
        path: PathBuf,
        /// Zone identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// An objective definition or prerequisite DAG failed validation.
    InvalidObjective {
        /// File path of the offending objective record.
        path: PathBuf,
        /// Objective identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// A campaign manifest failed topology, walkability, or solvability validation.
    InvalidCampaign {
        /// File path of the offending campaign record.
        path: PathBuf,
        /// Campaign identifier.
        id: String,
        /// Specific domain validation diagnostic.
        reason: String,
    },
    /// A Phase 7 boss definition or attack pattern failed validation.
    InvalidBoss {
        path: PathBuf,
        id: String,
        reason: String,
    },
    /// A Phase 7 crafting recipe failed validation against the item/affix catalog.
    InvalidRecipe {
        path: PathBuf,
        id: String,
        reason: String,
    },
}

impl fmt::Display for ValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedVersion {
                path,
                found,
                expected,
            } => write!(
                f,
                "{}: unsupported content_version {found} (expected {expected})",
                path.display()
            ),
            Self::DuplicateId {
                id,
                first_path,
                duplicate_path,
            } => write!(
                f,
                "{}: duplicate content ID '{id}' (already defined in {})",
                duplicate_path.display(),
                first_path.display()
            ),
            Self::EmptyDisplayName { path, id } => write!(
                f,
                "{}: definition '{id}' must have a non-empty display_name",
                path.display()
            ),
            Self::InvalidSkill { path, id, reason } => {
                write!(f, "{}: invalid skill '{id}': {reason}", path.display())
            }
            Self::InvalidEnemy { path, id, reason } => write!(
                f,
                "{}: invalid enemy archetype '{id}': {reason}",
                path.display()
            ),
            Self::InvalidModifier { path, id, reason } => {
                write!(f, "{}: invalid modifier '{id}': {reason}", path.display())
            }
            Self::InvalidItem { path, id, reason } => {
                write!(f, "{}: invalid item '{id}': {reason}", path.display())
            }
            Self::InvalidLootTable { path, id, reason } => {
                write!(f, "{}: invalid loot table '{id}': {reason}", path.display())
            }
            Self::InvalidPassive { path, id, reason } => write!(
                f,
                "{}: invalid passive node '{id}': {reason}",
                path.display()
            ),
            Self::InvalidZone { path, id, reason } => {
                write!(f, "{}: invalid zone '{id}': {reason}", path.display())
            }
            Self::InvalidObjective { path, id, reason } => {
                write!(f, "{}: invalid objective '{id}': {reason}", path.display())
            }
            Self::InvalidCampaign { path, id, reason } => {
                write!(f, "{}: invalid campaign '{id}': {reason}", path.display())
            }
            Self::InvalidBoss { path, id, reason } => {
                write!(f, "{}: invalid boss '{id}': {reason}", path.display())
            }
            Self::InvalidRecipe { path, id, reason } => write!(
                f,
                "{}: invalid crafting recipe '{id}': {reason}",
                path.display()
            ),
        }
    }
}

/// Validates all zone, skill, enemy, modifier, item, and loot table records inside `bundle`.
#[must_use]
pub fn validate_bundle(bundle: &ContentBundle) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut seen_ids: HashMap<String, PathBuf> = HashMap::new();

    let mut zone_records_by_id = HashMap::new();
    let mut zone_defs_by_id = HashMap::new();
    for record in &bundle.zones {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        zone_records_by_id
            .entry(data.id.clone())
            .or_insert_with(|| record.source_path.clone());
        if let Some(zone_def) = data.to_zone_definition() {
            if let Err(err) = zone_def.build_nav_grid() {
                issues.push(ValidationIssue::InvalidZone {
                    path: record.source_path.clone(),
                    id: id_str,
                    reason: err.to_string(),
                });
            }
            zone_defs_by_id.entry(data.id.clone()).or_insert(zone_def);
        }
    }

    for record in &bundle.skills {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        if let Err(err) = data.to_domain().validate() {
            issues.push(ValidationIssue::InvalidSkill {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            });
        }
    }

    let mut valid_items = Vec::new();
    let mut valid_affixes = Vec::new();
    for record in &bundle.modifiers {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        let domain = data.to_domain();
        match domain.validate() {
            Ok(()) => valid_affixes.push(domain),
            Err(err) => issues.push(ValidationIssue::InvalidModifier {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            }),
        }
    }

    for record in &bundle.items {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        let domain = data.to_domain();
        match domain.validate() {
            Ok(()) => valid_items.push(domain),
            Err(err) => issues.push(ValidationIssue::InvalidItem {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            }),
        }
    }

    let mut unique_items = Vec::new();
    let mut seen_item_ids = BTreeSet::new();
    for item in valid_items {
        if seen_item_ids.insert(item.id.clone()) {
            unique_items.push(item);
        }
    }
    let item_catalog = ItemCatalog::new(unique_items, valid_affixes).unwrap_or_default();

    for record in &bundle.bosses {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        if let Err(err) = data.to_domain().validate() {
            issues.push(ValidationIssue::InvalidBoss {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            });
        }
    }

    for record in &bundle.recipes {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        if let Err(err) = data.to_domain().validate(&item_catalog) {
            issues.push(ValidationIssue::InvalidRecipe {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            });
        }
    }

    let mut known_loot_ids = BTreeSet::new();
    for record in &bundle.loot_tables {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        known_loot_ids.insert(data.id.clone());
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        if let Err(err) = data.to_domain().validate(&item_catalog) {
            issues.push(ValidationIssue::InvalidLootTable {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            });
        }
    }

    let mut known_enemy_ids = BTreeSet::new();
    for record in &bundle.enemies {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        known_enemy_ids.insert(data.id.clone());
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        let domain = data.to_domain();
        if let Err(err) = domain.validate() {
            issues.push(ValidationIssue::InvalidEnemy {
                path: record.source_path.clone(),
                id: id_str.clone(),
                reason: err.to_string(),
            });
        }
        if let Some(loot_id) = &domain.loot_table_id
            && !known_loot_ids.contains(loot_id)
        {
            issues.push(ValidationIssue::InvalidEnemy {
                path: record.source_path.clone(),
                id: id_str,
                reason: format!("references unknown loot_table_id '{loot_id}'"),
            });
        }
    }

    if !known_enemy_ids.is_empty() {
        for record in &bundle.zones {
            if let Some(zone_def) = record.data.to_zone_definition() {
                for enc in &zone_def.encounters {
                    for spawn in &enc.spawns {
                        if !known_enemy_ids.contains(&spawn.archetype_id) {
                            issues.push(ValidationIssue::InvalidZone {
                                path: record.source_path.clone(),
                                id: record.data.id.as_str().to_owned(),
                                reason: format!(
                                    "encounter '{}' spawn '{}' references unknown enemy archetype '{}'",
                                    enc.id, spawn.spawn_id, spawn.archetype_id
                                ),
                            });
                        }
                    }
                }
            }
        }
    }

    if !bundle.passives.is_empty() {
        let mut passive_paths = HashMap::new();
        let mut passive_defs = Vec::with_capacity(bundle.passives.len());
        let mut has_duplicate_passive = false;
        for record in &bundle.passives {
            let data = &record.data;
            let id_str = data.id.as_str().to_owned();
            if seen_ids.contains_key(&id_str) {
                has_duplicate_passive = true;
            }
            check_common_header(
                &record.source_path,
                data.content_version,
                &id_str,
                &data.display_name,
                &mut seen_ids,
                &mut issues,
            );
            passive_paths.insert(id_str, record.source_path.clone());
            passive_defs.push(data.to_domain());
        }
        if !has_duplicate_passive && let Err(err) = PassiveCatalog::new(passive_defs) {
            let offending_id = match &err {
                arpg_domain::passives::PassiveGraphError::DuplicateNode(id)
                | arpg_domain::passives::PassiveGraphError::InvalidNodeDefinition { id, .. }
                | arpg_domain::passives::PassiveGraphError::InvalidModifier { id, .. }
                | arpg_domain::passives::PassiveGraphError::SelfPrerequisite(id)
                | arpg_domain::passives::PassiveGraphError::CycleDetected(id)
                | arpg_domain::passives::PassiveGraphError::UnreachableNode(id) => id.as_str(),
                arpg_domain::passives::PassiveGraphError::DuplicatePrerequisite {
                    node, ..
                }
                | arpg_domain::passives::PassiveGraphError::MissingPrerequisite { node, .. } => {
                    node.as_str()
                }
                arpg_domain::passives::PassiveGraphError::EmptyCatalog => "passive.catalog",
            };
            let path = passive_paths
                .get(offending_id)
                .cloned()
                .or_else(|| bundle.passives.first().map(|r| r.source_path.clone()))
                .unwrap_or_else(|| PathBuf::from("passives"));
            issues.push(ValidationIssue::InvalidPassive {
                path,
                id: offending_id.to_owned(),
                reason: err.to_string(),
            });
        }
    }

    let mut objective_paths = HashMap::new();
    let mut objective_defs = Vec::with_capacity(bundle.objectives.len());
    let mut has_duplicate_objective = false;
    for record in &bundle.objectives {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        if seen_ids.contains_key(&id_str) {
            has_duplicate_objective = true;
        }
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
        if data.description.trim().is_empty() {
            issues.push(ValidationIssue::InvalidObjective {
                path: record.source_path.clone(),
                id: id_str.clone(),
                reason: "objective description cannot be empty".to_owned(),
            });
        }
        objective_paths.insert(data.id.clone(), record.source_path.clone());
        objective_defs.push(data.to_domain());
    }

    for record in &bundle.campaigns {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();
        check_common_header(
            &record.source_path,
            data.content_version,
            &id_str,
            &data.display_name,
            &mut seen_ids,
            &mut issues,
        );
    }

    if !bundle.objectives.is_empty() && bundle.campaigns.is_empty() {
        let first_path = bundle
            .objectives
            .first()
            .map_or_else(|| PathBuf::from("objectives"), |r| r.source_path.clone());
        issues.push(ValidationIssue::InvalidCampaign {
            path: first_path,
            id: "campaign.missing".to_owned(),
            reason: "objective files exist without any campaign manifest in campaigns/".to_owned(),
        });
    }

    if bundle.campaigns.len() > 1 {
        for extra in &bundle.campaigns[1..] {
            issues.push(ValidationIssue::InvalidCampaign {
                path: extra.source_path.clone(),
                id: extra.data.id.as_str().to_owned(),
                reason: "multiple campaign manifests found; expected exactly one campaign"
                    .to_owned(),
            });
        }
    }

    if let Some(campaign_record) = bundle.campaigns.first() {
        let campaign = &campaign_record.data;
        let mut campaign_zones = Vec::with_capacity(campaign.zones.len());
        let mut seen_campaign_zones = BTreeSet::new();
        let mut missing_or_incomplete_zones = false;

        for zone_id in &campaign.zones {
            if !seen_campaign_zones.insert(zone_id.clone()) {
                missing_or_incomplete_zones = true;
                issues.push(ValidationIssue::InvalidCampaign {
                    path: campaign_record.source_path.clone(),
                    id: campaign.id.as_str().to_owned(),
                    reason: format!("campaign lists zone '{zone_id}' more than once"),
                });
                continue;
            }
            if let Some(zone_def) = zone_defs_by_id.get(zone_id) {
                campaign_zones.push(zone_def.clone());
            } else if let Some(zone_path) = zone_records_by_id.get(zone_id) {
                missing_or_incomplete_zones = true;
                issues.push(ValidationIssue::InvalidZone {
                    path: zone_path.clone(),
                    id: zone_id.as_str().to_owned(),
                    reason: "zone is referenced by campaign but is missing authored `layout`"
                        .to_owned(),
                });
            } else {
                missing_or_incomplete_zones = true;
                issues.push(ValidationIssue::InvalidCampaign {
                    path: campaign_record.source_path.clone(),
                    id: campaign.id.as_str().to_owned(),
                    reason: format!("campaign references unknown zone '{zone_id}'"),
                });
            }
        }

        if !missing_or_incomplete_zones && !has_duplicate_objective {
            let domain_campaign = campaign.to_domain(campaign_zones, objective_defs);
            if let Err(err) = CampaignCatalog::new(domain_campaign) {
                match &err {
                    CampaignError::ZoneNavigation { zone_id, reason } => {
                        let path = zone_records_by_id
                            .get(zone_id)
                            .cloned()
                            .unwrap_or_else(|| campaign_record.source_path.clone());
                        issues.push(ValidationIssue::InvalidZone {
                            path,
                            id: zone_id.as_str().to_owned(),
                            reason: reason.clone(),
                        });
                    }
                    CampaignError::UnwalkablePoint { zone_id, detail } => {
                        let path = zone_records_by_id
                            .get(zone_id)
                            .cloned()
                            .unwrap_or_else(|| campaign_record.source_path.clone());
                        issues.push(ValidationIssue::InvalidZone {
                            path,
                            id: zone_id.as_str().to_owned(),
                            reason: detail.clone(),
                        });
                    }
                    CampaignError::InvalidObjectiveDag(reason) => {
                        let path = bundle.objectives.first().map_or_else(
                            || campaign_record.source_path.clone(),
                            |r| r.source_path.clone(),
                        );
                        issues.push(ValidationIssue::InvalidObjective {
                            path,
                            id: "objectives".to_owned(),
                            reason: reason.clone(),
                        });
                    }
                    CampaignError::UnknownObjective(obj_id) => {
                        let path = objective_paths
                            .get(obj_id)
                            .cloned()
                            .unwrap_or_else(|| campaign_record.source_path.clone());
                        issues.push(ValidationIssue::InvalidObjective {
                            path,
                            id: obj_id.as_str().to_owned(),
                            reason: err.to_string(),
                        });
                    }
                    _ => issues.push(ValidationIssue::InvalidCampaign {
                        path: campaign_record.source_path.clone(),
                        id: campaign.id.as_str().to_owned(),
                        reason: err.to_string(),
                    }),
                }
            }
        }
    }

    issues
}

fn check_common_header(
    path: &Path,
    content_version: u32,
    id_str: &str,
    display_name: &str,
    seen_ids: &mut HashMap<String, PathBuf>,
    issues: &mut Vec<ValidationIssue>,
) {
    if content_version != CURRENT_CONTENT_VERSION {
        issues.push(ValidationIssue::UnsupportedVersion {
            path: path.to_path_buf(),
            found: content_version,
            expected: CURRENT_CONTENT_VERSION,
        });
    }

    if display_name.trim().is_empty() {
        issues.push(ValidationIssue::EmptyDisplayName {
            path: path.to_path_buf(),
            id: id_str.to_owned(),
        });
    }

    if let Some(first_path) = seen_ids.get(id_str) {
        issues.push(ValidationIssue::DuplicateId {
            id: id_str.to_owned(),
            first_path: first_path.clone(),
            duplicate_path: path.to_path_buf(),
        });
    } else {
        seen_ids.insert(id_str.to_owned(), path.to_path_buf());
    }
}

#[cfg(test)]
mod tests {
    use arpg_domain::combat::EnemyCombatConfig;
    use arpg_domain::ids::{IdError, ItemDefinitionId, LootTableId, ModId, PassiveNodeId, ZoneId};
    use arpg_domain::item::{ItemCategory, StatId, StatModifier};
    use arpg_domain::loot::{LootEntry, RarityWeights};
    use arpg_domain::skills::basic_strike;

    use super::*;
    use crate::definitions::{
        EnemyContentDefinition, ItemContentDefinition, LootTableContentDefinition,
        ModifierContentDefinition, PassiveNodeContentDefinition, SkillContentDefinition,
        ZoneMetadata,
    };
    use crate::loader::LoadedRecord;

    #[test]
    fn accepts_valid_unique_zones_skills_enemies_items_modifiers_and_loot() -> Result<(), IdError> {
        let skill = basic_strike();
        let mut enemy = EnemyCombatConfig::ashen_stalker();
        enemy.loot_table_id = Some(LootTableId::parse("loot.alpha")?);

        let bundle = ContentBundle {
            zones: vec![LoadedRecord {
                source_path: PathBuf::from("zones/a.ron"),
                data: ZoneMetadata {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: ZoneId::parse("zone.alpha")?,
                    display_name: "Alpha Sanctum".to_owned(),
                    layout: None,
                },
            }],
            skills: vec![LoadedRecord {
                source_path: PathBuf::from("skills/basic_strike.ron"),
                data: SkillContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: skill.id,
                    display_name: skill.display_name,
                    targeting: skill.targeting,
                    shape: skill.shape,
                    damage: skill.damage,
                    max_cast_range: skill.max_cast_range,
                    resource_cost: skill.resource_cost,
                    lifecycle: skill.lifecycle,
                    evade: skill.evade,
                },
            }],
            enemies: vec![LoadedRecord {
                source_path: PathBuf::from("enemies/ashen_stalker.ron"),
                data: EnemyContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: enemy.archetype_id,
                    display_name: enemy.display_name,
                    max_health: enemy.max_health,
                    move_speed: enemy.move_speed,
                    aggro_radius: enemy.aggro_radius,
                    leash_radius: enemy.leash_radius,
                    retarget_threshold: enemy.retarget_threshold,
                    trigger_range: enemy.trigger_range,
                    damage: enemy.damage,
                    telegraph_seconds: enemy.telegraph_seconds,
                    active_seconds: enemy.active_seconds,
                    recovery_seconds: enemy.recovery_seconds,
                    cooldown_seconds: enemy.cooldown_seconds,
                    attack_shape: enemy.attack_shape,
                    xp_reward: enemy.xp_reward,
                    loot_table_id: enemy.loot_table_id,
                },
            }],
            modifiers: vec![LoadedRecord {
                source_path: PathBuf::from("modifiers/of_brutality.ron"),
                data: ModifierContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: ModId::parse("mod.of_brutality")?,
                    display_name: "of Brutality".to_owned(),
                    allowed_categories: vec![ItemCategory::Weapon],
                    modifier: StatModifier {
                        stat: StatId::FlatStrikeDamage,
                        value: 3.0,
                    },
                    weight: 40,
                },
            }],
            items: vec![LoadedRecord {
                source_path: PathBuf::from("items/iron_cleaver.ron"),
                data: ItemContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: ItemDefinitionId::parse("item.iron_cleaver")?,
                    display_name: "Iron Cleaver".to_owned(),
                    category: ItemCategory::Weapon,
                    max_stack: 1,
                    implicit_modifiers: vec![StatModifier {
                        stat: StatId::FlatStrikeDamage,
                        value: 4.0,
                    }],
                },
            }],
            loot_tables: vec![LoadedRecord {
                source_path: PathBuf::from("loot_tables/alpha.ron"),
                data: LootTableContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: LootTableId::parse("loot.alpha")?,
                    display_name: "Alpha Drops".to_owned(),
                    no_drop_weight: 10,
                    min_rolls: 1,
                    max_rolls: 1,
                    entries: vec![LootEntry {
                        item_id: ItemDefinitionId::parse("item.iron_cleaver")?,
                        weight: 50,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 50,
                            magic: 50,
                            rare: 0,
                        },
                    }],
                },
            }],
            passives: vec![LoadedRecord {
                source_path: PathBuf::from("passives/origin.ron"),
                data: PassiveNodeContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: PassiveNodeId::parse("passive.battle_origin")?,
                    display_name: "Battle Origin".to_owned(),
                    description: "Foundational conditioning.".to_owned(),
                    point_cost: 1,
                    prerequisites: Vec::new(),
                    modifiers: vec![StatModifier {
                        stat: StatId::MaxHealthBonus,
                        value: 10.0,
                    }],
                },
            }],
            objectives: Vec::new(),
            campaigns: Vec::new(),
            ..ContentBundle::default()
        };

        assert!(validate_bundle(&bundle).is_empty());
        Ok(())
    }

    #[test]
    fn detects_invalid_skill_damage_and_invalid_enemy_leash() -> Result<(), IdError> {
        let mut bad_skill = basic_strike();
        bad_skill.damage = -10.0;
        let mut bad_enemy = EnemyCombatConfig::ashen_stalker();
        bad_enemy.leash_radius = 2.0;
        bad_enemy.loot_table_id = None;

        let bundle = ContentBundle {
            zones: Vec::new(),
            skills: vec![LoadedRecord {
                source_path: PathBuf::from("skills/bad.ron"),
                data: SkillContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: bad_skill.id,
                    display_name: bad_skill.display_name,
                    targeting: bad_skill.targeting,
                    shape: bad_skill.shape,
                    damage: bad_skill.damage,
                    max_cast_range: bad_skill.max_cast_range,
                    resource_cost: bad_skill.resource_cost,
                    lifecycle: bad_skill.lifecycle,
                    evade: bad_skill.evade,
                },
            }],
            enemies: vec![LoadedRecord {
                source_path: PathBuf::from("enemies/bad.ron"),
                data: EnemyContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: bad_enemy.archetype_id,
                    display_name: bad_enemy.display_name,
                    max_health: bad_enemy.max_health,
                    move_speed: bad_enemy.move_speed,
                    aggro_radius: bad_enemy.aggro_radius,
                    leash_radius: bad_enemy.leash_radius,
                    retarget_threshold: bad_enemy.retarget_threshold,
                    trigger_range: bad_enemy.trigger_range,
                    damage: bad_enemy.damage,
                    telegraph_seconds: bad_enemy.telegraph_seconds,
                    active_seconds: bad_enemy.active_seconds,
                    recovery_seconds: bad_enemy.recovery_seconds,
                    cooldown_seconds: bad_enemy.cooldown_seconds,
                    attack_shape: bad_enemy.attack_shape,
                    xp_reward: bad_enemy.xp_reward,
                    loot_table_id: None,
                },
            }],
            modifiers: Vec::new(),
            items: Vec::new(),
            loot_tables: Vec::new(),
            passives: Vec::new(),
            objectives: Vec::new(),
            campaigns: Vec::new(),
            ..ContentBundle::default()
        };

        let issues = validate_bundle(&bundle);
        assert_eq!(issues.len(), 2);
        assert!(matches!(issues[0], ValidationIssue::InvalidSkill { .. }));
        assert!(matches!(issues[1], ValidationIssue::InvalidEnemy { .. }));
        Ok(())
    }

    #[test]
    fn detects_invalid_item_modifier_and_dangling_loot_references() -> Result<(), IdError> {
        let bundle = ContentBundle {
            zones: Vec::new(),
            skills: Vec::new(),
            enemies: Vec::new(),
            modifiers: vec![LoadedRecord {
                source_path: PathBuf::from("modifiers/bad.ron"),
                data: ModifierContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: ModId::parse("mod.bad")?,
                    display_name: "Bad Mod".to_owned(),
                    allowed_categories: vec![ItemCategory::Supply],
                    modifier: StatModifier {
                        stat: StatId::FlatStrikeDamage,
                        value: 1.0,
                    },
                    weight: 10,
                },
            }],
            items: vec![LoadedRecord {
                source_path: PathBuf::from("items/bad.ron"),
                data: ItemContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: ItemDefinitionId::parse("item.bad")?,
                    display_name: "Bad Sword".to_owned(),
                    category: ItemCategory::Weapon,
                    max_stack: 5,
                    implicit_modifiers: Vec::new(),
                },
            }],
            loot_tables: vec![LoadedRecord {
                source_path: PathBuf::from("loot_tables/bad.ron"),
                data: LootTableContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: LootTableId::parse("loot.bad")?,
                    display_name: "Bad Table".to_owned(),
                    no_drop_weight: 0,
                    min_rolls: 1,
                    max_rolls: 1,
                    entries: vec![LootEntry {
                        item_id: ItemDefinitionId::parse("item.missing")?,
                        weight: 10,
                        min_quantity: 1,
                        max_quantity: 1,
                        rarity_weights: RarityWeights {
                            normal: 100,
                            magic: 0,
                            rare: 0,
                        },
                    }],
                },
            }],
            passives: Vec::new(),
            objectives: Vec::new(),
            campaigns: Vec::new(),
            ..ContentBundle::default()
        };

        let issues = validate_bundle(&bundle);
        assert_eq!(issues.len(), 3);
        assert!(matches!(issues[0], ValidationIssue::InvalidModifier { .. }));
        assert!(matches!(issues[1], ValidationIssue::InvalidItem { .. }));
        assert!(matches!(
            issues[2],
            ValidationIssue::InvalidLootTable { .. }
        ));
        Ok(())
    }

    #[test]
    fn detects_duplicate_ids_and_bad_versions() -> Result<(), IdError> {
        let bundle = ContentBundle {
            zones: vec![
                LoadedRecord {
                    source_path: PathBuf::from("zones/first.ron"),
                    data: ZoneMetadata {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: ZoneId::parse("zone.duplicate")?,
                        display_name: "First".to_owned(),
                        layout: None,
                    },
                },
                LoadedRecord {
                    source_path: PathBuf::from("zones/second.ron"),
                    data: ZoneMetadata {
                        content_version: 99,
                        id: ZoneId::parse("zone.duplicate")?,
                        display_name: "   ".to_owned(),
                        layout: None,
                    },
                },
            ],
            skills: Vec::new(),
            enemies: Vec::new(),
            modifiers: Vec::new(),
            items: Vec::new(),
            loot_tables: Vec::new(),
            passives: Vec::new(),
            objectives: Vec::new(),
            campaigns: Vec::new(),
            ..ContentBundle::default()
        };

        let issues = validate_bundle(&bundle);
        assert_eq!(issues.len(), 3);
        assert!(matches!(
            issues[0],
            ValidationIssue::UnsupportedVersion { found: 99, .. }
        ));
        assert!(matches!(
            issues[1],
            ValidationIssue::EmptyDisplayName { .. }
        ));
        assert!(matches!(issues[2], ValidationIssue::DuplicateId { .. }));
        Ok(())
    }

    #[test]
    fn detects_passive_cycle_and_missing_prerequisite() -> Result<(), IdError> {
        let cycle_bundle = ContentBundle {
            passives: vec![
                LoadedRecord {
                    source_path: PathBuf::from("passives/a.ron"),
                    data: PassiveNodeContentDefinition {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: PassiveNodeId::parse("passive.a")?,
                        display_name: "Node A".to_owned(),
                        description: "Cycle node A".to_owned(),
                        point_cost: 1,
                        prerequisites: vec![PassiveNodeId::parse("passive.b")?],
                        modifiers: vec![StatModifier {
                            stat: StatId::MaxHealthBonus,
                            value: 5.0,
                        }],
                    },
                },
                LoadedRecord {
                    source_path: PathBuf::from("passives/b.ron"),
                    data: PassiveNodeContentDefinition {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: PassiveNodeId::parse("passive.b")?,
                        display_name: "Node B".to_owned(),
                        description: "Cycle node B".to_owned(),
                        point_cost: 1,
                        prerequisites: vec![PassiveNodeId::parse("passive.a")?],
                        modifiers: vec![StatModifier {
                            stat: StatId::FlatStrikeDamage,
                            value: 1.0,
                        }],
                    },
                },
            ],
            ..ContentBundle::default()
        };
        let issues = validate_bundle(&cycle_bundle);
        assert!(
            issues
                .iter()
                .any(|i| matches!(i, ValidationIssue::InvalidPassive { .. }))
        );

        let missing_bundle = ContentBundle {
            passives: vec![LoadedRecord {
                source_path: PathBuf::from("passives/orphan.ron"),
                data: PassiveNodeContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: PassiveNodeId::parse("passive.orphan")?,
                    display_name: "Orphan".to_owned(),
                    description: "Missing prereq".to_owned(),
                    point_cost: 1,
                    prerequisites: vec![PassiveNodeId::parse("passive.nonexistent")?],
                    modifiers: vec![StatModifier {
                        stat: StatId::MaxHealthBonus,
                        value: 5.0,
                    }],
                },
            }],
            ..ContentBundle::default()
        };
        let issues_missing = validate_bundle(&missing_bundle);
        assert!(
            issues_missing
                .iter()
                .any(|i| matches!(i, ValidationIssue::InvalidPassive { .. }))
        );
        Ok(())
    }

    #[test]
    fn validates_campaign_bundle_and_rejects_broken_layout_or_cycle() -> Result<(), IdError> {
        use crate::definitions::{
            CampaignContentDefinition, ObjectiveContentDefinition, ZoneLayoutContent,
        };
        let baseline = CampaignCatalog::baseline_phase6();
        let def = baseline.definition();

        let valid_bundle = ContentBundle {
            zones: def
                .zones
                .iter()
                .map(|z| LoadedRecord {
                    source_path: PathBuf::from(format!("zones/{}.ron", z.id.as_str())),
                    data: ZoneMetadata {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: z.id.clone(),
                        display_name: z.display_name.clone(),
                        layout: Some(ZoneLayoutContent {
                            half_extent: z.half_extent,
                            cell_size: z.cell_size,
                            agent_radius: z.agent_radius,
                            max_click_clamp_radius: z.max_click_clamp_radius,
                            default_entry: z.default_entry,
                            obstacles: z.obstacles.clone(),
                            transitions: z.transitions.clone(),
                            checkpoints: z.checkpoints.clone(),
                            location_triggers: z.location_triggers.clone(),
                            encounters: z.encounters.clone(),
                        }),
                    },
                })
                .collect(),
            objectives: def
                .objectives
                .iter()
                .map(|o| LoadedRecord {
                    source_path: PathBuf::from(format!("objectives/{}.ron", o.id.as_str())),
                    data: ObjectiveContentDefinition {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: o.id.clone(),
                        display_name: o.display_name.clone(),
                        description: o.description.clone(),
                        prerequisites: o.prerequisites.clone(),
                        requirement: o.requirement.clone(),
                        reward: o.reward.clone(),
                    },
                })
                .collect(),
            campaigns: vec![LoadedRecord {
                source_path: PathBuf::from("campaigns/ashen_march.ron"),
                data: CampaignContentDefinition {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: def.id.clone(),
                    display_name: def.display_name.clone(),
                    starting_zone: def.starting_zone.clone(),
                    starting_checkpoint: def.starting_checkpoint.clone(),
                    zones: def.zones.iter().map(|z| z.id.clone()).collect(),
                },
            }],
            ..ContentBundle::default()
        };
        assert!(validate_bundle(&valid_bundle).is_empty());

        let mut missing_layout = valid_bundle.clone();
        missing_layout.zones[0].data.layout = None;
        let issues = validate_bundle(&missing_layout);
        assert!(
            issues
                .iter()
                .any(|i| matches!(i, ValidationIssue::InvalidZone { .. }))
        );

        let mut cyclic = valid_bundle;
        let last_id = cyclic.objectives[3].data.id.clone();
        cyclic.objectives[0].data.prerequisites.push(last_id);
        let cycle_issues = validate_bundle(&cyclic);
        assert!(
            cycle_issues
                .iter()
                .any(|i| matches!(i, ValidationIssue::InvalidObjective { .. }))
        );
        Ok(())
    }
}
