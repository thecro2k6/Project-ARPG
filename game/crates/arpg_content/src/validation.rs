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
    /// A zone definition did not use the `zone.` namespace prefix.
    InvalidNamespace {
        /// File path of the offending record.
        path: PathBuf,
        /// Identifier found in the file.
        id: String,
        /// Required namespace prefix.
        expected_namespace: &'static str,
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
            Self::InvalidNamespace {
                path,
                id,
                expected_namespace,
            } => write!(
                f,
                "{}: identifier '{id}' must start with '{expected_namespace}.'",
                path.display()
            ),
        }
    }
}

/// Validates all records inside `bundle`, returning any detected issues.
#[must_use]
pub fn validate_bundle(bundle: &ContentBundle) -> Vec<ValidationIssue> {
    let mut issues = Vec::new();
    let mut seen_ids: HashMap<String, PathBuf> = HashMap::new();

    for record in &bundle.zones {
        let data = &record.data;
        let id_str = data.id.as_str().to_owned();

        if data.content_version != CURRENT_CONTENT_VERSION {
            issues.push(ValidationIssue::UnsupportedVersion {
                path: record.source_path.clone(),
                found: data.content_version,
                expected: CURRENT_CONTENT_VERSION,
            });
        }

        if data.id.as_content_id().namespace() != "zone" {
            issues.push(ValidationIssue::InvalidNamespace {
                path: record.source_path.clone(),
                id: id_str.clone(),
                expected_namespace: "zone",
            });
        }

        if data.display_name.trim().is_empty() {
            issues.push(ValidationIssue::EmptyDisplayName {
                path: record.source_path.clone(),
                id: id_str.clone(),
            });
        }

        if let Some(first_path) = seen_ids.get(&id_str) {
            issues.push(ValidationIssue::DuplicateId {
                id: id_str,
                first_path: first_path.clone(),
                duplicate_path: record.source_path.clone(),
            });
        } else {
            seen_ids.insert(id_str, record.source_path.clone());
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use arpg_domain::ids::{IdError, ZoneId};

    use super::*;
    use crate::definitions::ZoneMetadata;
    use crate::loader::LoadedRecord;

    #[test]
    fn accepts_valid_unique_zones() -> Result<(), IdError> {
        let bundle = ContentBundle {
            zones: vec![
                LoadedRecord {
                    source_path: PathBuf::from("zones/a.ron"),
                    data: ZoneMetadata {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: ZoneId::parse("zone.alpha")?,
                        display_name: "Alpha Sanctum".to_owned(),
                    },
                },
                LoadedRecord {
                    source_path: PathBuf::from("zones/b.ron"),
                    data: ZoneMetadata {
                        content_version: CURRENT_CONTENT_VERSION,
                        id: ZoneId::parse("zone.beta")?,
                        display_name: "Beta Courtyard".to_owned(),
                    },
                },
            ],
        };

        assert!(validate_bundle(&bundle).is_empty());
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
