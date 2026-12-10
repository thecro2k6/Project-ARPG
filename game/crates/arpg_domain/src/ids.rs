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
    EnemySpawnId,
    "spawn",
    "Stable authored identity for one enemy spawn within a named encounter."
);

define_namespaced_id!(
    EnemyArchetypeId,
    "enemy",
    "Strongly typed identifier for a data-driven enemy archetype."
);

define_namespaced_id!(
    ItemDefinitionId,
    "item",
    "Strongly typed identifier for a data-driven item base definition."
);

define_namespaced_id!(
    ModId,
    "mod",
    "Strongly typed identifier for a data-driven item modifier/affix."
);

define_namespaced_id!(
    LootTableId,
    "loot",
    "Strongly typed identifier for a deterministic loot table."
);

define_namespaced_id!(
    PassiveNodeId,
    "passive",
    "Strongly typed identifier for a data-driven passive progression node."
);

define_namespaced_id!(
    CampaignId,
    "campaign",
    "Strongly typed identifier for a connected campaign progression slice."
);

define_namespaced_id!(
    TransitionId,
    "tr",
    "Strongly typed identifier for an authored interactive zone transition."
);

define_namespaced_id!(
    CheckpointId,
    "chk",
    "Strongly typed identifier for an authored zone respawn checkpoint."
);

define_namespaced_id!(
    LocationTriggerId,
    "loc",
    "Strongly typed identifier for an authored campaign location trigger."
);

define_namespaced_id!(
    ObjectiveId,
    "obj",
    "Strongly typed identifier for a data-driven campaign objective node."
);

define_namespaced_id!(
    EncounterId,
    "enc",
    "Strongly typed identifier for a named authored enemy encounter."
);

define_namespaced_id!(
    RewardId,
    "rew",
    "Strongly typed identifier for an idempotent campaign or encounter reward."
);

define_namespaced_id!(
    BossId,
    "boss",
    "Strongly typed identifier for an authored multi-phase boss."
);

define_namespaced_id!(
    BossAttackId,
    "boss_attack",
    "Strongly typed identifier for a boss attack pattern."
);

define_namespaced_id!(
    RecipeId,
    "recipe",
    "Strongly typed identifier for an authored crafting recipe."
);

/// Unique non-zero persisted identity for a single replay challenge run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct ReplayRunId(u64);

impl ReplayRunId {
    /// Constructs a validated non-zero replay run identity.
    pub const fn new(raw: u64) -> Result<Self, InstanceIdError> {
        if raw == 0 {
            Err(InstanceIdError::ZeroNotAllowed)
        } else {
            Ok(Self(raw))
        }
    }

    /// Returns the underlying run sequence.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }

    /// Returns the next monotonically increasing run ID without wrapping.
    pub const fn next(self) -> Result<Self, InstanceIdError> {
        match self.0.checked_add(1) {
            Some(next) => Self::new(next),
            None => Err(InstanceIdError::Exhausted),
        }
    }
}

impl fmt::Display for ReplayRunId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "replay#{}", self.0)
    }
}

impl TryFrom<u64> for ReplayRunId {
    type Error = InstanceIdError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ReplayRunId> for u64 {
    fn from(value: ReplayRunId) -> Self {
        value.0
    }
}

/// Error returned when constructing or incrementing a runtime [`ItemInstanceId`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceIdError {
    /// Runtime item instance IDs must be strictly greater than zero.
    ZeroNotAllowed,
    /// Monotonic [`ItemInstanceIdGenerator`] reached `u64::MAX` and cannot overflow.
    Exhausted,
}

impl fmt::Display for InstanceIdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroNotAllowed => write!(f, "item instance ID must be non-zero"),
            Self::Exhausted => write!(f, "item instance ID generator exhausted"),
        }
    }
}

impl std::error::Error for InstanceIdError {}

/// Unique non-zero runtime and save-persistent identity for a specific item instance.
///
/// Distinct from [`ItemDefinitionId`] (shared catalog template) and engine ECS entities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct ItemInstanceId(u64);

impl ItemInstanceId {
    /// Constructs a validated non-zero [`ItemInstanceId`].
    pub const fn new(raw: u64) -> Result<Self, InstanceIdError> {
        if raw == 0 {
            Err(InstanceIdError::ZeroNotAllowed)
        } else {
            Ok(Self(raw))
        }
    }

    /// Returns the underlying non-zero `u64` value.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ItemInstanceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

impl TryFrom<u64> for ItemInstanceId {
    type Error = InstanceIdError;

    fn try_from(value: u64) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl From<ItemInstanceId> for u64 {
    fn from(value: ItemInstanceId) -> Self {
        value.0
    }
}

/// Monotonic generator issuing unique non-zero [`ItemInstanceId`] values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstanceIdGenerator {
    next_id: u64,
}

impl Default for ItemInstanceIdGenerator {
    fn default() -> Self {
        Self { next_id: 1 }
    }
}

impl ItemInstanceIdGenerator {
    /// Creates a generator starting from `next_id` (must be `>= 1`).
    pub const fn from_next_id(next_id: u64) -> Result<Self, InstanceIdError> {
        if next_id == 0 {
            Err(InstanceIdError::ZeroNotAllowed)
        } else {
            Ok(Self { next_id })
        }
    }

    /// Returns the next ID that will be allocated.
    #[must_use]
    pub const fn peek_next(self) -> u64 {
        self.next_id
    }

    /// Issues the next unique [`ItemInstanceId`] and increments the monotonic counter.
    pub fn allocate(&mut self) -> Result<ItemInstanceId, InstanceIdError> {
        let issued = ItemInstanceId::new(self.next_id)?;
        let Some(next) = self.next_id.checked_add(1) else {
            return Err(InstanceIdError::Exhausted);
        };
        self.next_id = next;
        Ok(issued)
    }

    /// Ensures the generator will not re-issue `existing` or any smaller ID after loading a save.
    pub fn advance_past(&mut self, existing: ItemInstanceId) -> Result<(), InstanceIdError> {
        if self.next_id <= existing.get() {
            let Some(next) = existing.get().checked_add(1) else {
                return Err(InstanceIdError::Exhausted);
            };
            self.next_id = next;
        }
        Ok(())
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
    fn parses_phase_seven_namespaced_ids() {
        assert!(BossId::parse("boss.obsidian_warden").is_ok());
        assert!(BossAttackId::parse("boss_attack.shardfall").is_ok());
        assert!(RecipeId::parse("recipe.temper_equipment").is_ok());
        assert!(BossId::parse("enemy.obsidian_warden").is_err());
        assert!(RecipeId::parse("recipe.").is_err());
    }

    #[test]
    fn replay_run_ids_are_nonzero_and_checked() {
        assert_eq!(ReplayRunId::new(0), Err(InstanceIdError::ZeroNotAllowed));
        let first = ReplayRunId::new(1);
        assert!(first.is_ok());
        if let Ok(id) = first {
            assert_eq!(id.next().map(ReplayRunId::get), Ok(2));
        }
        let last = ReplayRunId::new(u64::MAX);
        assert!(matches!(last, Ok(id) if id.next() == Err(InstanceIdError::Exhausted)));
    }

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
        let spawn = EnemySpawnId::parse("spawn.courtyard_ashen_stalker")?;
        assert_eq!(spawn.as_str(), "spawn.courtyard_ashen_stalker");
        assert!(EnemySpawnId::parse("enemy.courtyard_ashen_stalker").is_err());

        let item = ItemDefinitionId::parse("item.iron_cleaver")?;
        assert_eq!(item.as_str(), "item.iron_cleaver");
        assert!(ItemDefinitionId::parse("mod.iron_cleaver").is_err());

        let modifier = ModId::parse("mod.of_brutality")?;
        assert_eq!(modifier.as_str(), "mod.of_brutality");
        assert!(ModId::parse("item.of_brutality").is_err());

        let loot = LootTableId::parse("loot.ashen_stalker")?;
        assert_eq!(loot.as_str(), "loot.ashen_stalker");
        assert!(LootTableId::parse("enemy.ashen_stalker").is_err());

        let passive = PassiveNodeId::parse("passive.battle_origin")?;
        assert_eq!(passive.as_str(), "passive.battle_origin");
        assert!(PassiveNodeId::parse("skill.battle_origin").is_err());

        let campaign = CampaignId::parse("campaign.ashen_march")?;
        assert_eq!(campaign.as_str(), "campaign.ashen_march");
        assert!(CampaignId::parse("zone.ashen_march").is_err());

        let tr = TransitionId::parse("tr.courtyard_to_ruins")?;
        assert_eq!(tr.as_str(), "tr.courtyard_to_ruins");
        assert!(TransitionId::parse("chk.courtyard_to_ruins").is_err());

        let chk = CheckpointId::parse("chk.courtyard_brazier")?;
        assert_eq!(chk.as_str(), "chk.courtyard_brazier");
        assert!(CheckpointId::parse("tr.courtyard_brazier").is_err());

        let loc = LocationTriggerId::parse("loc.sanctum_reliquary")?;
        assert_eq!(loc.as_str(), "loc.sanctum_reliquary");
        assert!(LocationTriggerId::parse("zone.sanctum_reliquary").is_err());

        let obj = ObjectiveId::parse("obj.clear_courtyard")?;
        assert_eq!(obj.as_str(), "obj.clear_courtyard");
        assert!(ObjectiveId::parse("enc.clear_courtyard").is_err());

        let enc = EncounterId::parse("enc.courtyard_vanguard")?;
        assert_eq!(enc.as_str(), "enc.courtyard_vanguard");
        assert!(EncounterId::parse("obj.courtyard_vanguard").is_err());

        let rew = RewardId::parse("rew.courtyard_cleared")?;
        assert_eq!(rew.as_str(), "rew.courtyard_cleared");
        assert!(RewardId::parse("item.courtyard_cleared").is_err());
        Ok(())
    }

    #[test]
    fn item_instance_ids_reject_zero_and_increment_monotonically() -> Result<(), InstanceIdError> {
        assert_eq!(ItemInstanceId::new(0), Err(InstanceIdError::ZeroNotAllowed));
        assert_eq!(
            ItemInstanceIdGenerator::from_next_id(0),
            Err(InstanceIdError::ZeroNotAllowed)
        );

        let mut generator = ItemInstanceIdGenerator::default();
        let a = generator.allocate()?;
        let b = generator.allocate()?;
        assert_eq!(a.get(), 1);
        assert_eq!(b.get(), 2);
        assert_ne!(a, b);

        generator.advance_past(ItemInstanceId::new(10)?)?;
        assert_eq!(generator.peek_next(), 11);
        let c = generator.allocate()?;
        assert_eq!(c.get(), 11);
        Ok(())
    }
}
