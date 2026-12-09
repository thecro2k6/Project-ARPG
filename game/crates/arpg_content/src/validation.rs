//! Cross-definition content validation rules.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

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
    /// An enemy archetype definition failed domain validation.
    InvalidEnemy {
        /// File path of the offending enemy record.
        path: PathBuf,
        /// Enemy archetype identifier.
        id: String,
        /// Specific domain validation diagnostic.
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
            Self::InvalidSkill { path, id, reason } => write!(
                f,
                "{}: invalid skill '{id}': {reason}",
                path.display()
            ),
            Self::InvalidEnemy { path, id, reason } => write!(
                f,
                "{}: invalid enemy archetype '{id}': {reason}",
                path.display()
            ),
        }
    }
}

/// Validates all zone, skill, and enemy records inside `bundle`, returning any detected issues.
#[must_use]
pub fn validate_bundle(bundle: &ContentBundle) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut seen_ids: HashMap<String, PathBuf> = HashMap::new();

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

    for record in &bundle.enemies {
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
            issues.push(ValidationIssue::InvalidEnemy {
                path: record.source_path.clone(),
                id: id_str,
                reason: err.to_string(),
            });
        }
    }

    issues
}

fn check_common_header(
    path: &PathBuf,
    content_version: u32,
    id_str: &str,
    display_name: &str,
    seen_ids: &mut HashMap<String, PathBuf>,
    issues: &mut Vec<ValidationIssue>,
) {
    if content_version != CURRENT_CONTENT_VERSION {
        issues.push(ValidationIssue::UnsupportedVersion {
            path: path.clone(),
            found: content_version,
            expected: CURRENT_CONTENT_VERSION,
        });
    }

    if display_name.trim().is_empty() {
        issues.push(ValidationIssue::EmptyDisplayName {
            path: path.clone(),
            id: id_str.to_owned(),
        });
    }

    if let Some(first_path) = seen_ids.get(id_str) {
        issues.push(ValidationIssue::DuplicateId {
            id: id_str.to_owned(),
            first_path: first_path.clone(),
            duplicate_path: path.clone(),
        });
    } else {
        seen_ids.insert(id_str.to_owned(), path.clone());
    }
}

#[cfg(test)]
mod tests {
    use arpg_domain::ids::{IdError, ZoneId};
    use arpg_domain::skills::basic_strike;
    use arpg_domain::combat::EnemyCombatConfig;

    use super::*;
    use crate::definitions::{EnemyContentDefinition, SkillContentDefinition, ZoneMetadata};
    use crate::loader::LoadedRecord;

    #[test]
    fn accepts_valid_unique_zones_skills_and_enemies() -> Result<(), IdError> {
        let skill = basic_strike();
        let enemy = EnemyCombatConfig::ashen_stalker();
        let bundle = ContentBundle {
            zones: vec![LoadedRecord {
                source_path: PathBuf::from("zones/a.ron"),
                data: ZoneMetadata {
                    content_version: CURRENT_CONTENT_VERSION,
                    id: ZoneId::parse("zone.alpha")?,
                    display_name: "Alpha Sanctum".to_owned(),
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
                },
            }],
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
                },
            }],
        };

        let issues = validate_bundle(&bundle);
        assert_eq!(issues.len(), 2);
        assert!(matches!(issues[0], ValidationIssue::InvalidSkill { .. }));
        assert!(matches!(issues[1], ValidationIssue::InvalidEnemy { .. }));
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
                    },
                },
                LoadedRecord {
                    source_path: PathBuf::from("zones/second.ron"),
                    data: ZoneMetadata {
                        content_version: 99,
                        id: ZoneId::parse("zone.duplicate")?,
                        display_name: "   ".to_owned(),
                    },
                },
            ],
            skills: Vec::new(),
            enemies: Vec::new(),
        };

        let issues = validate_bundle(&bundle);
        assert_eq!(issues.len(), 3);
        assert!(matches!(
            issues[0],
            ValidationIssue::UnsupportedVersion { found: 99, .. }
        ));
        assert!(matches!(issues[1], ValidationIssue::EmptyDisplayName { .. }));
        assert!(matches!(issues[2], ValidationIssue::DuplicateId { .. }));
        Ok(())
    }
}
