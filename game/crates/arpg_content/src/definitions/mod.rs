//! Strongly typed RON content definition schemas.

use arpg_domain::ids::ZoneId;
use serde::{Deserialize, Serialize};

/// Current supported RON schema version for content files.
pub const CURRENT_CONTENT_VERSION: u32 = 1;

/// Minimal zone metadata definition used in Phase 0 content validation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZoneMetadata {
    /// Content schema version of this definition file.
    pub content_version: u32,
    /// Stable zone identifier (must use `zone.<name>`).
    pub id: ZoneId,
    /// Human-readable display name.
    pub display_name: String,
}
