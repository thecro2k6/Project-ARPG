//! Stable string-based content identifiers.

use std::fmt;

use serde::{Deserialize, Serialize};

/// Errors produced when parsing or validating a [`ContentId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IdError {
    /// The identifier string was empty.
    Empty,
    /// The identifier did not follow the `namespace.name` format.
    MissingNamespaceSeparator,
    /// Either the namespace or item segment was empty.
    EmptySegment,
    /// The identifier contained characters outside `[a-z0-9_]` in a segment.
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

/// A validated, stable content identifier in `namespace.name` format
/// (for example: `zone.forgotten_ruins`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ContentId(String);

impl ContentId {
    /// Validates and constructs a [`ContentId`].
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

    /// Returns the namespace prefix (before the `.`).
    #[must_use]
    pub fn namespace(&self) -> &str {
        self.0
            .split_once('.')
            .map_or("", |(namespace, _)| namespace)
    }

    /// Returns the local name suffix (after the `.`).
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

macro_rules! define_namespaced_id {
    ($name:ident, $namespace:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(ContentId);

        impl $name {
            #[doc = concat!("Parses this identifier, enforcing the `", $namespace, ".` namespace prefix.")]
            pub fn parse(raw: impl Into<String>) -> Result<Self, IdError> {
                let id = ContentId::parse(raw)?;
                if id.namespace() != $namespace {
                    return Err(IdError::UnexpectedNamespace {
                        expected: $namespace,
                        found: id.namespace().to_owned(),
                    });
                }
                Ok(Self(id))
            }

            /// Returns the underlying [`ContentId`].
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

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }

        impl TryFrom<String> for $name {
            type Error = IdError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                Self::parse(value)
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0.into()
            }
        }
    };
}

define_namespaced_id!(
    ZoneId,
    "zone",
    "Strongly typed identifier for a handcrafted world zone."
);

define_namespaced_id!(
    SkillId,
    "skill",
    "Strongly typed identifier for a player combat skill or active action."
);

define_namespaced_id!(
    EnemyArchetypeId,
    "enemy",
    "Strongly typed identifier for a data-driven enemy archetype."
);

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
    fn parses_typed_namespaced_ids() -> Result<(), IdError> {
        let zone = ZoneId::parse("zone.phase0_test_ground")?;
        assert_eq!(zone.as_str(), "zone.phase0_test_ground");
        assert_eq!(
            ZoneId::parse("skill.fireball"),
            Err(IdError::UnexpectedNamespace {
                expected: "zone",
                found: "skill".to_owned()
            })
        );

        let skill = SkillId::parse("skill.basic_strike")?;
        assert_eq!(skill.as_str(), "skill.basic_strike");
        assert!(SkillId::parse("zone.basic_strike").is_err());

        let enemy = EnemyArchetypeId::parse("enemy.ashen_stalker")?;
        assert_eq!(enemy.as_str(), "enemy.ashen_stalker");
        assert!(EnemyArchetypeId::parse("skill.ashen_stalker").is_err());
        Ok(())
    }
}
