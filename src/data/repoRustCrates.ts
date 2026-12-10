import type { RepoFile } from '../types/arpg';

export const RUST_CRATE_FILES: RepoFile[] = [
  // ── Root /game Workspace Files ───────────────────────────────────────────
  {
    path: 'rust-toolchain.toml',
    category: 'root',
    language: 'toml',
    summary: 'Pins exact stable Rust 1.97.1 toolchain matching Bevy 0.20.1 MSRV.',
    content: `[toolchain]
channel = "1.97.1"
components = ["rustfmt", "clippy"]
profile = "default"
`,
  },
  {
    path: 'Cargo.toml',
    category: 'root',
    language: 'toml',
    summary: 'Cargo workspace manifest under /game pinning Bevy =0.20.1 and Rust 2024 edition.',
    content: `[workspace]
resolver = "3"
members = [
    "crates/arpg_app",
    "crates/arpg_domain",
    "crates/arpg_content",
    "crates/arpg_content_check",
]

[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.97.1"
license = "LicenseRef-Project-ARPG-NonCommercial"

[workspace.dependencies]
bevy = "=0.20.1"
ron = "0.12"
serde = { version = "1.0", features = ["derive"] }

arpg_domain = { path = "crates/arpg_domain" }
arpg_content = { path = "crates/arpg_content" }

[workspace.lints.rust]
unsafe_code = "forbid"
missing_docs = "warn"

[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
unwrap_used = "warn"
expect_used = "warn"

[profile.dev]
opt-level = 1

[profile.dev.package."*"]
opt-level = 3
`,
  },
  {
    path: 'LICENSE',
    category: 'root',
    language: 'text',
    summary: 'Legacy snapshot pointer to the repository-wide non-commercial licence.',
    content: `This legacy snapshot is not authoritative. The current Project ARPG source-available, non-commercial licence is in the repository root at ../LICENSE.

Commercial use requires prior express written permission. Non-commercial public forks and implementations must attribute the original repository and disclose modifications.
`,
  },
  {
    path: 'README.md',
    category: 'root',
    language: 'markdown',
    summary: 'Game workspace prerequisites, toolchain pin, and validation commands.',
    content: `# Project ARPG — Rust/Bevy Game Workspace

Authoritative game runtime workspace for Project ARPG, located under \`/game\`.

## Selected Toolchain & Dependencies

- **Rust toolchain:** \`1.97.1\` (pinned in \`rust-toolchain.toml\`, Rust edition \`2024\`)
- **Bevy:** \`=0.20.1\` (pinned in \`Cargo.toml\`)
- **Serialization / Content:** \`serde\` 1.0, \`ron\` 0.12

## Prerequisites (Linux)

Install Rust via [rustup](https://rustup.rs/) (\`rust-toolchain.toml\` will automatically select \`1.97.1\` with \`rustfmt\` and \`clippy\`).

Install Bevy Linux system libraries (Ubuntu/Debian example):

\`\`\`bash
sudo apt-get update && sudo apt-get install -y \\
  g++ pkg-config libx11-dev libasound2-dev libudev-dev \\
  libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev vulkan-tools
\`\`\`

Ensure a Vulkan-capable GPU driver is active (\`vulkaninfo --summary\`).

## Build, Run & Validate (from \`/game\`)

\`\`\`bash
# Generate Cargo.lock on first checkout with a Rust toolchain
cargo generate-lockfile

# Launch the Phase 0 Bevy 3D window
cargo run -p arpg_app

# Validate RON zone content
cargo run -p arpg_content_check -- assets/data

# Phase 0 verification commands
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
\`\`\`

## Crate Layout

- \`crates/arpg_app\` — Bevy executable client, 3D scene, fixed-angle camera, and left-click ground raycasting.
- \`crates/arpg_domain\` — Pure Rust domain identifiers and rules (no Bevy dependency).
- \`crates/arpg_content\` — RON content schemas, filesystem loader, and validation rules.
- \`crates/arpg_content_check\` — CLI validator for RON content directories.
`,
  },

  // ── crates/arpg_domain ───────────────────────────────────────────────────
  {
    path: 'crates/arpg_domain/Cargo.toml',
    category: 'arpg_domain',
    language: 'toml',
    summary: 'Pure Rust domain crate manifest (strictly zero Bevy dependency).',
    content: `[package]
name = "arpg_domain"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
serde = { workspace = true }

[lints]
workspace = true
`,
  },
  {
    path: 'crates/arpg_domain/src/lib.rs',
    category: 'arpg_domain',
    language: 'rust',
    summary: 'Domain crate entry point exposing typed content identifiers.',
    content: `//! Pure Rust game-domain types and rules for Project ARPG.
//!
//! This crate has **no** dependency on Bevy or rendering systems so all
//! domain rules can be compiled and tested independently.

pub mod ids;
`,
  },
  {
    path: 'crates/arpg_domain/src/ids.rs',
    category: 'arpg_domain',
    language: 'rust',
    summary: 'Validated ContentId and ZoneId types with namespace enforcement and unit tests.',
    content: `//! Stable string-based content identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Errors produced when parsing or validating a [\`ContentId\`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    /// The identifier string was empty.
    Empty,
    /// The identifier did not follow the \`namespace.name\` format.
    MissingNamespaceSeparator,
    /// Either the namespace or item segment was empty.
    EmptySegment,
    /// The identifier contained characters outside \`[a-z0-9_]\` in a segment.
    InvalidCharacters,
    /// A typed ID wrapper rejected an unexpected namespace prefix.
    UnexpectedNamespace {
        /// Namespace expected by the typed wrapper.
        expected: &'static str,
        /// Namespace actually found on the content ID.
        found: String,
    },
}

impl fmt::Display for IdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "content ID cannot be empty"),
            Self::MissingNamespaceSeparator => {
                write!(f, "content ID must follow 'namespace.identifier' format")
            }
            Self::EmptySegment => {
                write!(f, "content ID namespace and identifier cannot be empty")
            }
            Self::InvalidCharacters => write!(
                f,
                "content ID segments may only contain lowercase ASCII letters, digits, and '_'"
            ),
            Self::UnexpectedNamespace { expected, found } => {
                write!(f, "expected namespace '{expected}.', but found '{found}.'")
            }
        }
    }
}

impl std::error::Error for IdError {}

/// A validated, stable content identifier in \`namespace.name\` format
/// (for example: \`zone.forgotten_ruins\`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ContentId(String);

impl ContentId {
    /// Validates and constructs a [\`ContentId\`].
    pub fn parse(raw: impl Into<String>) -> Result<Self, IdError> {
        let value = raw.into();
        validate_raw_id(&value)?;
        Ok(Self(value))
    }

    /// Returns the raw string slice of this identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Returns the namespace prefix (before the \`.\`).
    #[must_use]
    pub fn namespace(&self) -> &str {
        self.0
            .split_once('.')
            .map_or("", |(namespace, _)| namespace)
    }

    /// Returns the local name suffix (after the \`.\`).
    #[must_use]
    pub fn name(&self) -> &str {
        self.0.split_once('.').map_or("", |(_, name)| name)
    }
}

impl fmt::Display for ContentId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for ContentId {
    type Error = IdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<ContentId> for String {
    fn from(value: ContentId) -> Self {
        value.0
    }
}

/// Strongly typed identifier for a handcrafted world zone.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ZoneId(ContentId);

impl ZoneId {
    /// Parses a [\`ZoneId\`], enforcing the \`zone.\` namespace prefix.
    pub fn parse(raw: impl Into<String>) -> Result<Self, IdError> {
        let id = ContentId::parse(raw)?;
        if id.namespace() != "zone" {
            return Err(IdError::UnexpectedNamespace {
                expected: "zone",
                found: id.namespace().to_owned(),
            });
        }
        Ok(Self(id))
    }

    /// Returns the underlying [\`ContentId\`].
    #[must_use]
    pub fn as_content_id(&self) -> &ContentId {
        &self.0
    }

    /// Returns the raw identifier string.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl fmt::Display for ZoneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl TryFrom<String> for ZoneId {
    type Error = IdError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::parse(value)
    }
}

impl From<ZoneId> for String {
    fn from(value: ZoneId) -> Self {
        value.0.into()
    }
}

fn validate_raw_id(raw: &str) -> Result<(), IdError> {
    if raw.is_empty() {
        return Err(IdError::Empty);
    }

    let Some((namespace, name)) = raw.split_once('.') else {
        return Err(IdError::MissingNamespaceSeparator);
    };

    if namespace.is_empty() || name.is_empty() {
        return Err(IdError::EmptySegment);
    }

    if !is_valid_segment(namespace) || !is_valid_segment(name) {
        return Err(IdError::InvalidCharacters);
    }

    Ok(())
}

fn is_valid_segment(segment: &str) -> bool {
    segment
        .bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_content_id() -> Result<(), IdError> {
        let id = ContentId::parse("zone.forgotten_ruins")?;
        assert_eq!(id.namespace(), "zone");
        assert_eq!(id.name(), "forgotten_ruins");
        assert_eq!(id.as_str(), "zone.forgotten_ruins");
        Ok(())
    }

    #[test]
    fn rejects_invalid_content_ids() {
        assert_eq!(ContentId::parse(""), Err(IdError::Empty));
        assert_eq!(
            ContentId::parse("no_dot"),
            Err(IdError::MissingNamespaceSeparator)
        );
        assert_eq!(ContentId::parse(".missing_ns"), Err(IdError::EmptySegment));
        assert_eq!(ContentId::parse("zone."), Err(IdError::EmptySegment));
        assert_eq!(
            ContentId::parse("zone.UpperCase"),
            Err(IdError::InvalidCharacters)
        );
        assert_eq!(
            ContentId::parse("zone.a.b"),
            Err(IdError::InvalidCharacters)
        );
    }

    #[test]
    fn parses_zone_id_with_zone_namespace() -> Result<(), IdError> {
        let id = ZoneId::parse("zone.phase0_test_ground")?;
        assert_eq!(id.as_str(), "zone.phase0_test_ground");
        assert_eq!(
            ZoneId::parse("skill.fireball"),
            Err(IdError::UnexpectedNamespace {
                expected: "zone",
                found: "skill".to_owned()
            })
        );
        Ok(())
    }
}
`,
  },

  // ── crates/arpg_content ──────────────────────────────────────────────────
  {
    path: 'crates/arpg_content/Cargo.toml',
    category: 'arpg_content',
    language: 'toml',
    summary: 'Data-driven content crate depending on arpg_domain, ron, and serde.',
    content: `[package]
name = "arpg_content"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
arpg_domain = { workspace = true }
ron = { workspace = true }
serde = { workspace = true }

[lints]
workspace = true
`,
  },
  {
    path: 'crates/arpg_content/src/lib.rs',
    category: 'arpg_content',
    language: 'rust',
    summary: 'Re-exports RON definitions, directory loader, and content validation API.',
    content: `//! Data-driven RON content loading and validation for Project ARPG.

pub mod definitions;
pub mod loader;
pub mod validation;

pub use definitions::{CURRENT_CONTENT_VERSION, ZoneMetadata};
pub use loader::{ContentBundle, ContentError, LoadedRecord, load_content_directory};
pub use validation::{ValidationIssue, validate_bundle};
`,
  },
  {
    path: 'crates/arpg_content/src/definitions/mod.rs',
    category: 'arpg_content',
    language: 'rust',
    summary: 'Strongly typed ZoneMetadata definition and CURRENT_CONTENT_VERSION constant.',
    content: `//! Strongly typed RON content definition schemas.

use arpg_domain::ids::ZoneId;
use serde::{Deserialize, Serialize};

/// Current supported RON schema version for content files.
pub const CURRENT_CONTENT_VERSION: u32 = 1;

/// Minimal zone metadata definition used in Phase 0 content validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneMetadata {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable zone identifier (must use \`zone.<name>\`).
    pub id: ZoneId,
    /// Human-readable display name.
    pub display_name: String,
}
`,
  },
  {
    path: 'crates/arpg_content/src/loader.rs',
    category: 'arpg_content',
    language: 'rust',
    summary: 'Deterministic filesystem RON loader with structured I/O and parse error reporting.',
    content: `//! Filesystem RON loader for content definitions.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use crate::definitions::ZoneMetadata;

/// A deserialized content record paired with its source path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedRecord<T> {
    /// Path to the RON file on disk.
    pub source_path: PathBuf,
    /// Parsed definition payload.
    pub data: T,
}

/// Collection of all content definitions loaded from a content root.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ContentBundle {
    /// Loaded zone metadata definitions.
    pub zones: Vec<LoadedRecord<ZoneMetadata>>,
}

/// Errors encountered while reading or deserializing content definitions.
#[derive(Debug)]
pub enum ContentError {
    /// The provided root path does not exist or is not a directory.
    InvalidRoot(PathBuf),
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
        source: ron::error::SpannedError,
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
            Self::InvalidRoot(_) => None,
            Self::Io { source, .. } => Some(source),
            Self::RonParse { source, .. } => Some(source),
        }
    }
}

/// Loads all supported RON content definitions under \`root\`.
pub fn load_content_directory(root: &Path) -> Result<ContentBundle, ContentError> {
    if !root.is_dir() {
        return Err(ContentError::InvalidRoot(root.to_path_buf()));
    }

    let mut bundle = ContentBundle::default();

    let zones_dir = root.join("zones");
    if zones_dir.is_dir() {
        let zone_files = collect_ron_files(&zones_dir)?;
        for path in zone_files {
            let contents = fs::read_to_string(&path).map_err(|source| ContentError::Io {
                path: path.clone(),
                source,
            })?;
            let data: ZoneMetadata =
                ron::from_str(&contents).map_err(|source| ContentError::RonParse {
                    path: path.clone(),
                    source,
                })?;
            bundle.zones.push(LoadedRecord {
                source_path: path,
                data,
            });
        }
    }

    Ok(bundle)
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
`,
  },
  {
    path: 'crates/arpg_content/src/validation.rs',
    category: 'arpg_content',
    language: 'rust',
    summary: 'Cross-definition validator checking schema version, duplicate IDs, empty names, and unit tests.',
    content: `//! Cross-definition content validation rules.

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

use crate::definitions::CURRENT_CONTENT_VERSION;
use crate::loader::ContentBundle;

/// A single validation problem found in a [\`ContentBundle\`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationIssue {
    /// A content file declared an unsupported \`content_version\`.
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
    /// A zone definition did not use the \`zone.\` namespace prefix.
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

/// Validates all records inside \`bundle\`, returning any detected issues.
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
`,
  },

  // ── crates/arpg_content_check ────────────────────────────────────────────
  {
    path: 'crates/arpg_content_check/Cargo.toml',
    category: 'arpg_content_check',
    language: 'toml',
    summary: 'CLI validator binary crate manifest.',
    content: `[package]
name = "arpg_content_check"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
arpg_content = { workspace = true }

[lints]
workspace = true
`,
  },
  {
    path: 'crates/arpg_content_check/src/main.rs',
    category: 'arpg_content_check',
    language: 'rust',
    summary: 'CLI entry point validating RON content directories and exiting non-zero on failure.',
    content: `//! Command-line content validation utility for Project ARPG.
//!
//! Usage:
//! \`\`\`text
//! cargo run -p arpg_content_check -- assets/data
//! \`\`\`

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use arpg_content::{load_content_directory, validate_bundle};

fn run_check(root: &Path) -> Result<usize, String> {
    let bundle = load_content_directory(root).map_err(|err| err.to_string())?;
    let issues = validate_bundle(&bundle);

    if issues.is_empty() {
        return Ok(bundle.zones.len());
    }

    let formatted = issues
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("\\n");
    Err(formatted)
}

fn main() -> ExitCode {
    let target = env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("assets/data"), PathBuf::from);

    match run_check(&target) {
        Ok(zone_count) => {
            println!(
                "Content validation succeeded ({zone_count} zone(s) checked in '{}').",
                target.display()
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("Content validation failed:\\n{message}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passes_on_valid_fixture_directory() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/valid");
        assert!(run_check(&path).is_ok());
    }

    #[test]
    fn fails_on_duplicate_id_fixture_directory() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/invalid_duplicate");
        assert!(run_check(&path).is_err());
    }
}
`,
  },

  // ── crates/arpg_app ──────────────────────────────────────────────────────
  {
    path: 'crates/arpg_app/Cargo.toml',
    category: 'arpg_app',
    language: 'toml',
    summary: 'Bevy 0.20.1 executable game client manifest.',
    content: `[package]
name = "arpg_app"
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true

[dependencies]
bevy = { workspace = true }
arpg_domain = { workspace = true }
arpg_content = { workspace = true }

[lints]
workspace = true
`,
  },
  {
    path: 'crates/arpg_app/src/main.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Executable entry point delegating to arpg_app::run().',
    content: `//! Executable entry point for Project ARPG.

use bevy::app::AppExit;

fn main() -> AppExit {
    arpg_app::run()
}
`,
  },
  {
    path: 'crates/arpg_app/src/lib.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Library root exposing application builder, plugins, states, and startup systems.',
    content: `//! Project ARPG Bevy client library.

pub mod app;
pub mod plugins;
pub mod startup;
pub mod states;

pub use app::{build_app, build_headless_app, run};
`,
  },
  {
    path: 'crates/arpg_app/src/app.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Central Bevy application builder configuring DefaultPlugins (1920x1080) and Phase 0 plugins.',
    content: `//! Central Bevy application builder.

use bevy::app::AppExit;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::window::WindowResolution;

use crate::plugins::{CameraPlugin, CorePlugin, InputPlugin, WorldPlugin};

/// Builds the full graphical Bevy application for Project ARPG.
#[must_use]
pub fn build_app() -> App {
    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Project ARPG — Phase 0".to_owned(),
                    resolution: WindowResolution::new(1920, 1080),
                    ..default()
                }),
                ..default()
            })
            .set(LogPlugin {
                level: Level::INFO,
                filter: "wgpu=error,naga=warn,arpg_app=info".to_owned(),
                ..default()
            }),
    )
    .add_plugins((CorePlugin, CameraPlugin, WorldPlugin, InputPlugin));

    app
}

/// Builds a headless Bevy application for state and domain integration tests.
#[must_use]
pub fn build_headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, CorePlugin));
    app
}

/// Launches the Bevy application loop.
pub fn run() -> AppExit {
    build_app().run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::states::AppState;

    #[test]
    fn headless_app_transitions_from_boot_to_in_world() {
        let mut app = build_headless_app();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Boot);

        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InWorld
        );
    }
}
`,
  },
  {
    path: 'crates/arpg_app/src/states/mod.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Application lifecycle states (Boot -> InWorld).',
    content: `//! Application-level states.

use bevy::prelude::*;

/// Top-level lifecycle state for the client application.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    /// Initial bootstrap state before entering the 3D test world.
    #[default]
    Boot,
    /// Active 3D world state.
    InWorld,
}
`,
  },
  {
    path: 'crates/arpg_app/src/startup/mod.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Startup transition system moving from Boot into InWorld.',
    content: `//! Startup systems executed during initial boot.

use bevy::prelude::*;

use crate::states::AppState;

/// Transitions the application from [\`AppState::Boot\`] into [\`AppState::InWorld\`].
pub fn complete_boot(mut next_state: ResMut<NextState<AppState>>) {
    info!("Phase 0 bootstrap finished; entering InWorld state");
    next_state.set(AppState::InWorld);
}
`,
  },
  {
    path: 'crates/arpg_app/src/plugins/mod.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Exports Phase 0 Bevy plugins (Core, Camera, World, Input).',
    content: `//! Bevy plugin modules for Phase 0.

pub mod camera;
pub mod core;
pub mod input;
pub mod world;

pub use camera::CameraPlugin;
pub use core::CorePlugin;
pub use input::InputPlugin;
pub use world::WorldPlugin;
`,
  },
  {
    path: 'crates/arpg_app/src/plugins/core.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'CorePlugin registering AppState and startup diagnostics.',
    content: `//! Core application lifecycle plugin.

use bevy::prelude::*;

use crate::startup::complete_boot;
use crate::states::AppState;

/// Registers core application states and boot transitions.
pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_systems(Update, complete_boot.run_if(in_state(AppState::Boot)))
            .add_systems(OnEnter(AppState::InWorld), log_in_world_ready);
    }
}

fn log_in_world_ready() {
    info!("Project ARPG Phase 0 scene ready (left-click ground to place marker)");
}
`,
  },
  {
    path: 'crates/arpg_app/src/plugins/camera.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Fixed-angle isometric CameraPlugin with safe finite guards and unit tests.',
    content: `//! Fixed-angle isometric-style 3D camera foundation.

use bevy::camera::ScalingMode;
use bevy::prelude::*;

use crate::states::AppState;

/// Selects between narrow-FOV isometric perspective and true orthographic projection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraProjectionMode {
    /// Narrow-FOV perspective projection with subtle depth cues.
    #[default]
    Perspective,
    /// Parallel orthographic projection.
    Orthographic,
}

/// Configurable camera rig parameters.
#[derive(Resource, Debug, Clone)]
pub struct CameraConfig {
    /// Vertical pitch above the ground plane in degrees (clamped to \`15.0..=85.0\`).
    pub pitch_degrees: f32,
    /// Horizontal yaw around the vertical Y axis in degrees.
    pub yaw_degrees: f32,
    /// Distance from [\`CameraTarget\`] to the camera eye.
    pub distance: f32,
    /// Vertical field of view in degrees when using perspective projection.
    pub fov_degrees: f32,
    /// Active projection mode.
    pub projection_mode: CameraProjectionMode,
}

impl Default for CameraConfig {
    fn default() -> Self {
        Self {
            pitch_degrees: 48.0,
            yaw_degrees: 45.0,
            distance: 18.0,
            fov_degrees: 38.0,
            projection_mode: CameraProjectionMode::Perspective,
        }
    }
}

/// World-space focal point followed by the isometric camera.
#[derive(Resource, Debug, Clone, Copy, Default)]
pub struct CameraTarget {
    /// Target focal position in world space.
    pub position: Vec3,
}

/// Marker component for the primary 3D camera entity.
#[derive(Component, Debug)]
pub struct MainCamera;

/// Registers the isometric camera resources and systems.
pub struct CameraPlugin;

impl Plugin for CameraPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CameraConfig>()
            .init_resource::<CameraTarget>()
            .add_systems(OnEnter(AppState::InWorld), spawn_camera)
            .add_systems(
                Update,
                sync_camera_to_target
                    .run_if(in_state(AppState::InWorld))
                    .run_if(resource_changed::<CameraConfig>.or(resource_changed::<CameraTarget>)),
            );
    }
}

/// Computes the camera [\`Transform\`] from a focal target and [\`CameraConfig\`].
#[must_use]
pub fn compute_camera_transform(target: Vec3, config: &CameraConfig) -> Transform {
    let safe_target = if target.is_finite() {
        target
    } else {
        Vec3::ZERO
    };
    let distance = if config.distance.is_finite() {
        config.distance.clamp(4.0, 60.0)
    } else {
        18.0
    };
    let pitch = if config.pitch_degrees.is_finite() {
        config.pitch_degrees.clamp(15.0, 85.0).to_radians()
    } else {
        48.0_f32.to_radians()
    };
    let yaw = if config.yaw_degrees.is_finite() {
        config.yaw_degrees.to_radians()
    } else {
        45.0_f32.to_radians()
    };

    let horiz = pitch.cos() * distance;
    let offset = Vec3::new(yaw.sin() * horiz, pitch.sin() * distance, yaw.cos() * horiz);

    Transform::from_translation(safe_target + offset).looking_at(safe_target, Vec3::Y)
}

fn build_projection(config: &CameraConfig) -> Projection {
    match config.projection_mode {
        CameraProjectionMode::Perspective => Projection::Perspective(PerspectiveProjection {
            fov: config.fov_degrees.clamp(20.0, 85.0).to_radians(),
            near: 0.25,
            far: 200.0,
            ..default()
        }),
        CameraProjectionMode::Orthographic => {
            Projection::Orthographic(OrthographicProjection {
                near: -100.0,
                far: 200.0,
                scaling_mode: ScalingMode::FixedVertical {
                    viewport_height: config.distance.clamp(4.0, 60.0) * 0.85,
                },
                ..OrthographicProjection::default_3d()
            })
        }
    }
}

fn spawn_camera(mut commands: Commands, config: Res<CameraConfig>, target: Res<CameraTarget>) {
    commands.spawn((
        MainCamera,
        Camera3d::default(),
        build_projection(&config),
        compute_camera_transform(target.position, &config),
    ));
}

fn sync_camera_to_target(
    config: Res<CameraConfig>,
    target: Res<CameraTarget>,
    mut query: Query<(&mut Transform, &mut Projection), With<MainCamera>>,
) {
    for (mut transform, mut projection) in &mut query {
        *transform = compute_camera_transform(target.position, &config);
        *projection = build_projection(&config);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_sits_above_ground_and_faces_target() {
        let cfg = CameraConfig::default();
        let target = Vec3::ZERO;
        let transform = compute_camera_transform(target, &cfg);

        assert!(transform.translation.is_finite());
        assert!(transform.translation.y > 5.0);
        let forward = transform.forward().as_vec3();
        let expected_dir = (target - transform.translation).normalize();
        assert!(forward.dot(expected_dir) > 0.999);
    }

    #[test]
    fn non_finite_camera_inputs_fall_back_safely() {
        let cfg = CameraConfig {
            pitch_degrees: f32::NAN,
            yaw_degrees: f32::INFINITY,
            distance: f32::NEG_INFINITY,
            ..default()
        };
        let transform = compute_camera_transform(Vec3::NAN, &cfg);
        assert!(transform.translation.is_finite());
        assert!(transform.rotation.is_finite());
    }
}
`,
  },
  {
    path: 'crates/arpg_app/src/plugins/world.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Minimal 3D Phase 0 test environment with ground plane, directional lighting, and origin landmarks.',
    content: `//! Minimal 3D Phase 0 test environment and lighting rig.

use bevy::prelude::*;

use crate::states::AppState;

/// Marker component for the clickable ground plane entity (\`Y = 0\`).
#[derive(Component, Debug)]
pub struct GroundPlane;

/// Spawns the Phase 0 ground plane, lighting, scene origin marker, and reference landmarks.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.55, 0.62, 0.74),
            brightness: 260.0,
            ..default()
        })
        .add_systems(OnEnter(AppState::InWorld), setup_test_environment)
        .add_systems(Update, draw_origin_axes.run_if(in_state(AppState::InWorld)));
    }
}

fn setup_test_environment(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Ground plane (64m x 64m dark basalt courtyard at Y = 0)
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.13, 0.16),
        perceptual_roughness: 0.88,
        metallic: 0.05,
        ..default()
    });
    commands.spawn((
        GroundPlane,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(64.0, 64.0))),
        MeshMaterial3d(ground_material),
    ));

    // Directional key light with controlled shadow settings (GTX 970 budget conscious)
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.90, 0.78),
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(12.0, 20.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Origin plinth & amber marker spire at (0, 0, 0)
    let plinth_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.25, 0.30),
        perceptual_roughness: 0.75,
        ..default()
    });
    let origin_spire_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.48, 0.12),
        emissive: LinearRgba::rgb(0.95, 0.42, 0.05),
        perceptual_roughness: 0.25,
        metallic: 0.4,
        ..default()
    });

    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(1.35, 0.22))),
        MeshMaterial3d(plinth_mat.clone()),
        Transform::from_xyz(0.0, 0.11, 0.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.36, 0.90, 0.36))),
        MeshMaterial3d(origin_spire_mat),
        Transform::from_xyz(0.0, 0.67, 0.0),
    ));

    // Minimal courtyard reference pillars for spatial framing
    let pillar_mesh = meshes.add(Cuboid::new(1.1, 2.8, 1.1));
    for (x, z) in [(-7.5, -7.5), (7.5, -7.5), (-7.5, 7.5), (7.5, 7.5)] {
        commands.spawn((
            Mesh3d(pillar_mesh.clone()),
            MeshMaterial3d(plinth_mat.clone()),
            Transform::from_xyz(x, 1.4, z),
        ));
    }
}

fn draw_origin_axes(mut gizmos: Gizmos) {
    let origin = Vec3::new(0.0, 0.03, 0.0);
    gizmos.line(origin, origin + Vec3::X * 2.5, Color::srgb(0.9, 0.25, 0.25));
    gizmos.line(origin, origin + Vec3::Y * 2.5, Color::srgb(0.25, 0.9, 0.35));
    gizmos.line(origin, origin + Vec3::Z * 2.5, Color::srgb(0.25, 0.55, 0.95));
}
`,
  },
  {
    path: 'crates/arpg_app/src/plugins/input.rs',
    category: 'arpg_app',
    language: 'rust',
    summary: 'Mouse click-to-ground raycast system, safe plane math, click marker, and unit tests.',
    content: `//! Mouse cursor ground-plane raycasting and click marker visualization.

use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bevy::window::PrimaryWindow;

use crate::plugins::camera::MainCamera;
use crate::plugins::world::GroundPlane;
use crate::states::AppState;

/// Minimum absolute dot product between ray direction and plane normal to avoid
/// parallel or extreme near-horizon intersections.
const MIN_RAY_PLANE_DOT: f32 = 1e-4;

/// Message emitted whenever a left-click intersects the ground plane.
#[derive(Message, Debug, Clone, Copy)]
pub struct GroundClickMessage {
    /// World-space intersection point on the ground plane.
    pub world_position: Vec3,
}

/// Stores the most recently clicked ground coordinate.
#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct GroundSelection {
    /// Last selected world-space position, if any.
    pub last_world_position: Option<Vec3>,
}

/// Marker component for the visual ground-click indicator entity.
#[derive(Component, Debug)]
pub struct ClickMarker;

/// Registers ground-click raycasting and debug marker visualization.
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<GroundClickMessage>()
            .init_resource::<GroundSelection>()
            .add_systems(OnEnter(AppState::InWorld), spawn_click_marker)
            .add_systems(
                PostUpdate,
                (handle_ground_click, update_click_marker, draw_click_gizmo)
                    .chain()
                    .after(TransformSystems::Propagate)
                    .run_if(in_state(AppState::InWorld)),
            );
    }
}

/// Safely intersects a world-space ray with a plane defined by \`plane_origin\` and
/// \`plane_normal\`.
///
/// Rejects non-finite inputs, zero/non-finite normals, parallel/near-parallel rays,
/// and intersections behind the ray origin so invalid inputs never yield \`NaN\` or
/// infinite coordinates.
#[must_use]
pub fn ray_ground_intersection(
    ray: Ray3d,
    plane_origin: Vec3,
    plane_normal: Vec3,
) -> Option<Vec3> {
    if !ray.origin.is_finite() || !ray.direction.is_finite() || !plane_origin.is_finite() {
        return None;
    }

    let normal_dir = Dir3::new(plane_normal).ok()?;
    let denom = ray.direction.dot(*normal_dir);
    if !denom.is_finite() || denom.abs() < MIN_RAY_PLANE_DOT {
        return None;
    }

    let t = (plane_origin - ray.origin).dot(*normal_dir) / denom;
    if !t.is_finite() || t < 0.0 {
        return None;
    }

    let point = ray.origin + *ray.direction * t;
    if !point.is_finite() {
        return None;
    }

    Some(point)
}

fn spawn_click_marker(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let marker_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.62, 0.04),
        emissive: LinearRgba::rgb(1.4, 0.75, 0.08),
        perceptual_roughness: 0.25,
        ..default()
    });

    commands.spawn((
        ClickMarker,
        Mesh3d(meshes.add(Sphere::new(0.22))),
        MeshMaterial3d(marker_mat),
        Transform::from_xyz(0.0, 0.22, 0.0),
        Visibility::Hidden,
    ));
}

fn handle_ground_click(
    buttons: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    camera_query: Single<(&Camera, &GlobalTransform), (With<MainCamera>, Without<GroundPlane>)>,
    ground_transform: Single<&GlobalTransform, (With<GroundPlane>, Without<MainCamera>)>,
    mut selection: ResMut<GroundSelection>,
    mut click_messages: MessageWriter<GroundClickMessage>,
) {
    if !buttons.just_pressed(MouseButton::Left) {
        return;
    }

    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };

    let (camera, camera_transform) = *camera_query;
    let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos) else {
        return;
    };

    let ground_origin = ground_transform.translation();
    let ground_normal = ground_transform.up().as_vec3();

    if let Some(world_pos) = ray_ground_intersection(ray, ground_origin, ground_normal) {
        info!(
            "Ground clicked at ({:.2}, {:.2}, {:.2})",
            world_pos.x, world_pos.y, world_pos.z
        );
        selection.last_world_position = Some(world_pos);
        click_messages.write(GroundClickMessage {
            world_position: world_pos,
        });
    } else {
        debug!("Ignored invalid or off-plane ground click ray");
    }
}

fn update_click_marker(
    selection: Res<GroundSelection>,
    marker: Single<(&mut Transform, &mut Visibility), With<ClickMarker>>,
) {
    if !selection.is_changed() {
        return;
    }

    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        let (mut transform, mut visibility) = marker.into_inner();
        transform.translation = Vec3::new(pos.x, pos.y + 0.22, pos.z);
        *visibility = Visibility::Visible;
    }
}

fn draw_click_gizmo(selection: Res<GroundSelection>, mut gizmos: Gizmos) {
    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        let isometry = Isometry3d::new(
            pos + Vec3::Y * 0.04,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        );
        gizmos.circle(isometry, 0.75, Color::srgb(0.96, 0.62, 0.04));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_intersects_ground_plane_at_expected_coordinate() {
        let Ok(dir) = Dir3::from_xyz(0.5, -1.0, -0.25) else {
            panic!("expected valid ray direction");
        };
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), dir);
        let hit = ray_ground_intersection(ray, Vec3::ZERO, Vec3::Y);
        assert!(hit.is_some());
        if let Some(pt) = hit {
            assert!(pt.is_finite());
            assert!((pt.x - 5.0).abs() < 1e-4);
            assert!(pt.y.abs() < 1e-4);
            assert!((pt.z + 2.5).abs() < 1e-4);
        }
    }

    #[test]
    fn parallel_and_near_parallel_rays_return_none() {
        let parallel = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), Dir3::X);
        assert!(ray_ground_intersection(parallel, Vec3::ZERO, Vec3::Y).is_none());

        let Ok(grazing_dir) = Dir3::from_xyz(1.0, -1e-6, 0.0) else {
            panic!("expected valid grazing direction");
        };
        let grazing = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), grazing_dir);
        assert!(ray_ground_intersection(grazing, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn intersection_behind_ray_origin_returns_none() {
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), Dir3::Y);
        assert!(ray_ground_intersection(ray, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn invalid_non_finite_and_zero_normal_inputs_return_none() {
        let nan_ray = Ray3d::new(Vec3::NAN, Dir3::NEG_Y);
        assert!(ray_ground_intersection(nan_ray, Vec3::ZERO, Vec3::Y).is_none());

        let valid_ray = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), Dir3::NEG_Y);
        assert!(ray_ground_intersection(valid_ray, Vec3::ZERO, Vec3::ZERO).is_none());
        assert!(ray_ground_intersection(valid_ray, Vec3::INFINITY, Vec3::Y).is_none());
    }
}
`,
  },
];
