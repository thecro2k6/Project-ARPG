//! Filesystem RON loader for content definitions.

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
    /// The content root does not contain the required zones directory.
    MissingZonesDirectory(PathBuf),
    /// The zones directory contains no RON files to validate.
    NoZoneFiles(PathBuf),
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
            Self::InvalidRoot(_) | Self::MissingZonesDirectory(_) | Self::NoZoneFiles(_) => None,
            Self::Io { source, .. } => Some(source),
            Self::RonParse { source, .. } => Some(source),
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
        let root = std::env::temp_dir().join(format!(
            "project-arpg-empty-content-{}",
            std::process::id()
        ));
        let zones = root.join("zones");
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&zones)?;

        let result = load_content_directory(&root);
        let cleanup_result = fs::remove_dir_all(&root);

        assert!(matches!(result, Err(ContentError::NoZoneFiles(_))));
        cleanup_result?;
        Ok(())
    }
}
