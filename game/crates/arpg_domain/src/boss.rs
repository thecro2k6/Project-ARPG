//! Pure-domain boss phases, committed attack geometry, and deterministic attack sequencing.
//! Boss state is independent of Bevy/ECS and advances only from explicit simulation events.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ids::{BossAttackId, BossId};
use crate::navigation::PlanarPoint;
use crate::targeting::AreaShape;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BossPhase {
    PhaseOne,
    PhaseTwo,
    PhaseThree,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BossPhaseState {
    Dormant,
    Engaging,
    PhaseOne,
    PhaseTransition,
    PhaseTwo,
    PhaseThree,
    Defeated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossAttackDefinition {
    pub id: BossAttackId,
    pub phases: Vec<BossPhase>,
    pub shape: AreaShape,
    pub damage: f32,
    pub windup_seconds: f32,
    pub active_seconds: f32,
    pub recovery_seconds: f32,
    pub cooldown_seconds: f32,
}

impl BossAttackDefinition {
    pub fn validate(&self) -> Result<(), BossError> {
        self.shape
            .validate()
            .map_err(|_| BossError::InvalidAttack("attack shape is invalid"))?;
        if self.phases.is_empty()
            || self.phases.iter().copied().collect::<BTreeSet<_>>().len() != self.phases.len()
        {
            return Err(BossError::InvalidAttack(
                "phase list must be non-empty and unique",
            ));
        }
        if !self.damage.is_finite() || self.damage < 0.0 {
            return Err(BossError::InvalidAttack(
                "damage must be finite and non-negative",
            ));
        }
        for (value, positive, reason) in [
            (
                self.windup_seconds,
                true,
                "windup must be finite and positive",
            ),
            (
                self.active_seconds,
                true,
                "active window must be finite and positive",
            ),
            (
                self.recovery_seconds,
                false,
                "recovery must be finite and non-negative",
            ),
            (
                self.cooldown_seconds,
                false,
                "cooldown must be finite and non-negative",
            ),
        ] {
            let invalid_range = if positive { value <= 0.0 } else { value < 0.0 };
            if !value.is_finite() || invalid_range {
                return Err(BossError::InvalidAttack(reason));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossDefinition {
    pub id: BossId,
    pub display_name: String,
    pub max_health: f32,
    pub phase_two_threshold: f32,
    pub phase_three_threshold: f32,
    pub attacks: Vec<BossAttackDefinition>,
}

/// Bounded Echo challenge scaling applied to a cloned authored boss definition.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BossReplayModifiers {
    pub health_multiplier: f32,
    pub recovery_multiplier: f32,
}

impl BossReplayModifiers {
    pub fn validate(self) -> Result<(), BossError> {
        if !self.health_multiplier.is_finite()
            || !(1.0..=2.0).contains(&self.health_multiplier)
            || !self.recovery_multiplier.is_finite()
            || !(0.5..=1.0).contains(&self.recovery_multiplier)
        {
            return Err(BossError::InvalidReplayModifiers);
        }
        Ok(())
    }
}

impl BossDefinition {
    pub fn validate(&self) -> Result<(), BossError> {
        if self.display_name.trim().is_empty()
            || !self.max_health.is_finite()
            || self.max_health <= 0.0
        {
            return Err(BossError::InvalidDefinition(
                "display name and max health are invalid",
            ));
        }
        if !self.phase_two_threshold.is_finite()
            || !self.phase_three_threshold.is_finite()
            || self.phase_two_threshold <= 0.0
            || self.phase_two_threshold >= 1.0
            || self.phase_three_threshold <= 0.0
            || self.phase_three_threshold >= self.phase_two_threshold
        {
            return Err(BossError::InvalidDefinition(
                "thresholds must satisfy 0 < phase three < phase two < 1",
            ));
        }
        if self.attacks.is_empty() {
            return Err(BossError::InvalidDefinition("boss must define attacks"));
        }
        let mut ids = BTreeSet::new();
        let mut phases = BTreeSet::new();
        for attack in &self.attacks {
            attack.validate()?;
            if !ids.insert(attack.id.clone()) {
                return Err(BossError::DuplicateAttackId(attack.id.clone()));
            }
            phases.extend(attack.phases.iter().copied());
        }
        if [
            BossPhase::PhaseOne,
            BossPhase::PhaseTwo,
            BossPhase::PhaseThree,
        ]
        .into_iter()
        .any(|p| !phases.contains(&p))
        {
            return Err(BossError::InvalidDefinition(
                "each boss phase requires at least one attack",
            ));
        }
        Ok(())
    }

    /// Creates a validated replay variant without mutating the campaign boss definition.
    pub fn for_replay(&self, modifiers: BossReplayModifiers) -> Result<Self, BossError> {
        self.validate()?;
        modifiers.validate()?;
        let mut replay = self.clone();
        replay.max_health *= modifiers.health_multiplier;
        for attack in &mut replay.attacks {
            attack.recovery_seconds *= modifiers.recovery_multiplier;
        }
        replay.validate()?;
        Ok(replay)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CommittedBossAttack {
    pub attack_id: BossAttackId,
    pub sequence: u64,
    pub origin: PlanarPoint,
    pub facing_yaw: f32,
    pub shape: AreaShape,
    pub damage: f32,
    pub resolved: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossRuntimeState {
    pub phase: BossPhaseState,
    pub current_health: f32,
    pub pending_phase: Option<BossPhase>,
    /// Excess damage held until the pending phase transition completes.
    pub pending_damage: f32,
    pub committed_attack: Option<CommittedBossAttack>,
    pub cooldowns: BTreeMap<BossAttackId, f32>,
    pub next_attack_sequence: u64,
}

impl BossRuntimeState {
    pub fn new(definition: &BossDefinition) -> Result<Self, BossError> {
        definition.validate()?;
        Ok(Self {
            phase: BossPhaseState::Dormant,
            current_health: definition.max_health,
            pending_phase: None,
            pending_damage: 0.0,
            committed_attack: None,
            cooldowns: BTreeMap::new(),
            next_attack_sequence: 1,
        })
    }

    pub fn engage(&mut self) -> Result<(), BossError> {
        if self.phase != BossPhaseState::Dormant {
            return Err(BossError::InvalidState);
        }
        self.phase = BossPhaseState::PhaseOne;
        Ok(())
    }

    pub fn apply_damage(
        &mut self,
        amount: f32,
        definition: &BossDefinition,
    ) -> Result<f32, BossError> {
        definition.validate()?;
        if !self.current_health.is_finite()
            || self.current_health < 0.0
            || self.current_health > definition.max_health
        {
            return Err(BossError::InvalidState);
        }
        if !amount.is_finite() || amount < 0.0 {
            return Err(BossError::InvalidDamage);
        }
        if matches!(
            self.phase,
            BossPhaseState::Dormant | BossPhaseState::Defeated
        ) {
            return Err(BossError::InvalidState);
        }
        if self.phase == BossPhaseState::PhaseTransition {
            return Ok(0.0);
        }
        self.apply_damage_with_phase_cap(amount, definition)
    }

    fn apply_damage_with_phase_cap(
        &mut self,
        amount: f32,
        definition: &BossDefinition,
    ) -> Result<f32, BossError> {
        let threshold = match self.phase {
            BossPhaseState::PhaseOne => {
                Some(definition.max_health * definition.phase_two_threshold)
            }
            BossPhaseState::PhaseTwo => {
                Some(definition.max_health * definition.phase_three_threshold)
            }
            BossPhaseState::PhaseThree => None,
            _ => return Err(BossError::InvalidState),
        };
        let applied = if let Some(threshold) = threshold {
            amount.min((self.current_health - threshold).max(0.0))
        } else {
            amount.min(self.current_health)
        };
        self.current_health = (self.current_health - applied).max(0.0);
        let remainder = (amount - applied).max(0.0);
        if self.current_health <= 0.0 {
            self.phase = BossPhaseState::Defeated;
            self.pending_phase = None;
            self.pending_damage = 0.0;
            self.committed_attack = None;
            return Ok(applied);
        }
        let next = match self.phase {
            BossPhaseState::PhaseOne
                if self.current_health / definition.max_health
                    <= definition.phase_two_threshold =>
            {
                Some(BossPhase::PhaseTwo)
            }
            BossPhaseState::PhaseTwo
                if self.current_health / definition.max_health
                    <= definition.phase_three_threshold =>
            {
                Some(BossPhase::PhaseThree)
            }
            _ => None,
        };
        if let Some(next) = next {
            self.pending_phase = Some(next);
            self.pending_damage = remainder;
            self.phase = BossPhaseState::PhaseTransition;
            self.committed_attack = None;
        }
        Ok(applied)
    }

    /// Completes one transition interval and then applies any deferred overkill to the next phase.
    /// A single hit crossing both thresholds therefore requires two distinct transition intervals.
    pub fn complete_phase_transition(
        &mut self,
        definition: &BossDefinition,
    ) -> Result<(), BossError> {
        definition.validate()?;
        if self.phase != BossPhaseState::PhaseTransition
            || !self.pending_damage.is_finite()
            || self.pending_damage < 0.0
        {
            return Err(BossError::InvalidState);
        }
        let next = self.pending_phase.take().ok_or(BossError::InvalidState)?;
        self.phase = match next {
            BossPhase::PhaseOne => BossPhaseState::PhaseOne,
            BossPhase::PhaseTwo => BossPhaseState::PhaseTwo,
            BossPhase::PhaseThree => BossPhaseState::PhaseThree,
        };
        let deferred = std::mem::take(&mut self.pending_damage);
        if deferred > 0.0 {
            let _ = self.apply_damage_with_phase_cap(deferred, definition)?;
        }
        Ok(())
    }

    /// Selects a ready attack deterministically from authored order and sequence number.
    #[must_use]
    pub fn select_next_attack(&self, definition: &BossDefinition) -> Option<BossAttackId> {
        let phase = match self.phase {
            BossPhaseState::PhaseOne => BossPhase::PhaseOne,
            BossPhaseState::PhaseTwo => BossPhase::PhaseTwo,
            BossPhaseState::PhaseThree => BossPhase::PhaseThree,
            _ => return None,
        };
        let ready: Vec<_> = definition
            .attacks
            .iter()
            .filter(|attack| {
                attack.phases.contains(&phase)
                    && self.cooldowns.get(&attack.id).copied().unwrap_or(0.0) <= 0.0
            })
            .collect();
        if ready.is_empty() || self.next_attack_sequence == 0 {
            return None;
        }
        let index = ((self.next_attack_sequence - 1) % ready.len() as u64) as usize;
        Some(ready[index].id.clone())
    }

    pub fn commit_attack(
        &mut self,
        definition: &BossDefinition,
        attack_id: &BossAttackId,
        origin: PlanarPoint,
        facing_yaw: f32,
    ) -> Result<CommittedBossAttack, BossError> {
        definition.validate()?;
        if self.committed_attack.is_some()
            || self.next_attack_sequence == 0
            || !facing_yaw.is_finite()
            || !origin.x.is_finite()
            || !origin.z.is_finite()
            || self
                .cooldowns
                .values()
                .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err(BossError::InvalidState);
        }
        let phase = match self.phase {
            BossPhaseState::PhaseOne => BossPhase::PhaseOne,
            BossPhaseState::PhaseTwo => BossPhase::PhaseTwo,
            BossPhaseState::PhaseThree => BossPhase::PhaseThree,
            _ => return Err(BossError::InvalidState),
        };
        if self.cooldowns.get(attack_id).copied().unwrap_or(0.0) > 0.0 {
            return Err(BossError::AttackOnCooldown);
        }
        let attack = definition
            .attacks
            .iter()
            .find(|a| &a.id == attack_id)
            .ok_or(BossError::UnknownAttack)?;
        if !attack.phases.contains(&phase) {
            return Err(BossError::AttackUnavailableInPhase);
        }
        let committed = CommittedBossAttack {
            attack_id: attack.id.clone(),
            sequence: self.next_attack_sequence,
            origin,
            facing_yaw,
            shape: attack.shape,
            damage: attack.damage,
            resolved: false,
        };
        self.next_attack_sequence = self
            .next_attack_sequence
            .checked_add(1)
            .ok_or(BossError::SequenceExhausted)?;
        self.committed_attack = Some(committed.clone());
        Ok(committed)
    }

    /// Returns the immutable committed attack once; subsequent calls return None.
    pub fn resolve_committed_attack(&mut self) -> Result<Option<CommittedBossAttack>, BossError> {
        let attack = self
            .committed_attack
            .as_mut()
            .ok_or(BossError::NoCommittedAttack)?;
        if attack.resolved {
            return Ok(None);
        }
        attack.resolved = true;
        Ok(Some(attack.clone()))
    }

    pub fn finish_attack(&mut self, definition: &BossDefinition) -> Result<(), BossError> {
        definition.validate()?;
        let attack = self
            .committed_attack
            .as_ref()
            .ok_or(BossError::NoCommittedAttack)?;
        if !attack.resolved {
            return Err(BossError::InvalidState);
        }
        let cooldown = definition
            .attacks
            .iter()
            .find(|candidate| candidate.id == attack.attack_id)
            .map(|authored| authored.cooldown_seconds)
            .ok_or(BossError::UnknownAttack)?;
        let attack_id = attack.attack_id.clone();
        self.committed_attack = None;
        self.cooldowns.insert(attack_id, cooldown);
        Ok(())
    }

    pub fn tick_cooldowns(&mut self, delta_seconds: f32) -> Result<(), BossError> {
        if !delta_seconds.is_finite() || delta_seconds < 0.0 {
            return Err(BossError::InvalidDelta);
        }
        if self
            .cooldowns
            .values()
            .any(|value| !value.is_finite() || *value < 0.0)
        {
            return Err(BossError::InvalidState);
        }
        for value in self.cooldowns.values_mut() {
            *value = (*value - delta_seconds).max(0.0);
        }
        self.cooldowns.retain(|_, value| *value > 0.0);
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BossError {
    InvalidDefinition(&'static str),
    InvalidAttack(&'static str),
    DuplicateAttackId(BossAttackId),
    InvalidState,
    InvalidDamage,
    InvalidDelta,
    AttackOnCooldown,
    UnknownAttack,
    AttackUnavailableInPhase,
    NoCommittedAttack,
    SequenceExhausted,
    InvalidReplayModifiers,
}

impl fmt::Display for BossError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDefinition(s) => write!(f, "invalid boss definition: {s}"),
            Self::InvalidAttack(s) => write!(f, "invalid boss attack: {s}"),
            Self::DuplicateAttackId(id) => write!(f, "duplicate boss attack ID: {id}"),
            Self::InvalidState => f.write_str("boss operation is invalid in the current state"),
            Self::InvalidDamage => f.write_str("boss damage must be finite and non-negative"),
            Self::InvalidDelta => {
                f.write_str("boss simulation delta must be finite and non-negative")
            }
            Self::AttackOnCooldown => f.write_str("boss attack is on cooldown"),
            Self::UnknownAttack => f.write_str("unknown boss attack"),
            Self::AttackUnavailableInPhase => {
                f.write_str("boss attack unavailable in current phase")
            }
            Self::NoCommittedAttack => f.write_str("no boss attack is committed"),
            Self::SequenceExhausted => f.write_str("boss attack sequence exhausted"),
            Self::InvalidReplayModifiers => {
                f.write_str("boss replay modifiers are outside their safe bounds")
            }
        }
    }
}
impl std::error::Error for BossError {}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Result<BossDefinition, BossError> {
        let make = |name: &str,
                    phases: Vec<BossPhase>,
                    shape|
         -> Result<BossAttackDefinition, BossError> {
            Ok(BossAttackDefinition {
                id: BossAttackId::parse(format!("boss_attack.{name}"))
                    .map_err(|_| BossError::UnknownAttack)?,
                phases,
                shape,
                damage: 25.0,
                windup_seconds: 1.0,
                active_seconds: 0.2,
                recovery_seconds: 1.0,
                cooldown_seconds: 2.0,
            })
        };
        Ok(BossDefinition {
            id: BossId::parse("boss.obsidian_warden").map_err(|_| BossError::InvalidState)?,
            display_name: "The Obsidian Warden".to_owned(),
            max_health: 1000.0,
            phase_two_threshold: 0.70,
            phase_three_threshold: 0.35,
            attacks: vec![
                make(
                    "cinder_arc",
                    vec![
                        BossPhase::PhaseOne,
                        BossPhase::PhaseTwo,
                        BossPhase::PhaseThree,
                    ],
                    AreaShape::MeleeSector {
                        range: 5.0,
                        half_angle_radians: 0.8,
                    },
                )?,
                make(
                    "rupture",
                    vec![
                        BossPhase::PhaseOne,
                        BossPhase::PhaseTwo,
                        BossPhase::PhaseThree,
                    ],
                    AreaShape::MeleeCapsule {
                        range: 7.0,
                        half_width: 1.2,
                    },
                )?,
                make(
                    "shardfall",
                    vec![BossPhase::PhaseTwo, BossPhase::PhaseThree],
                    AreaShape::Circle { radius: 3.0 },
                )?,
            ],
        })
    }

    #[test]
    fn thresholds_are_sequential_even_when_one_hit_crosses_both() -> Result<(), BossError> {
        let def = sample()?;
        let mut state = BossRuntimeState::new(&def)?;
        state.engage()?;
        state.apply_damage(1000.0, &def)?;
        assert_eq!(state.phase, BossPhaseState::PhaseTransition);
        assert_eq!(state.pending_phase, Some(BossPhase::PhaseTwo));
        assert_eq!(state.current_health, 700.0);
        state.complete_phase_transition(&def)?;
        assert_eq!(state.phase, BossPhaseState::PhaseTransition);
        assert_eq!(state.pending_phase, Some(BossPhase::PhaseThree));
        assert_eq!(state.current_health, 350.0);
        state.complete_phase_transition(&def)?;
        assert_eq!(state.phase, BossPhaseState::Defeated);
        Ok(())
    }

    #[test]
    fn committed_attack_is_locked_and_resolves_once() -> Result<(), BossError> {
        let def = sample()?;
        let mut state = BossRuntimeState::new(&def)?;
        state.engage()?;
        let id =
            BossAttackId::parse("boss_attack.cinder_arc").map_err(|_| BossError::UnknownAttack)?;
        let committed = state.commit_attack(&def, &id, PlanarPoint::new(2.0, 3.0), 1.25)?;
        assert_eq!(committed.origin, PlanarPoint::new(2.0, 3.0));
        assert_eq!(committed.facing_yaw, 1.25);
        assert!(state.resolve_committed_attack()?.is_some());
        assert!(state.resolve_committed_attack()?.is_none());
        state.finish_attack(&def)?;
        assert_eq!(
            state.commit_attack(&def, &id, PlanarPoint::new(0.0, 0.0), 0.0),
            Err(BossError::AttackOnCooldown)
        );
        Ok(())
    }

    #[test]
    fn attack_selection_and_replay_scaling_are_deterministic_and_bounded() -> Result<(), BossError>
    {
        let def = sample()?;
        let mut state = BossRuntimeState::new(&def)?;
        state.engage()?;
        let first = state
            .select_next_attack(&def)
            .ok_or(BossError::UnknownAttack)?;
        assert_eq!(
            first,
            state
                .select_next_attack(&def)
                .ok_or(BossError::UnknownAttack)?
        );
        let replay = def.for_replay(BossReplayModifiers {
            health_multiplier: 1.35,
            recovery_multiplier: 0.85,
        })?;
        assert_eq!(replay.max_health, 1350.0);
        assert!((replay.attacks[0].recovery_seconds - 0.85).abs() < 0.0001);
        assert!(
            def.for_replay(BossReplayModifiers {
                health_multiplier: 4.0,
                recovery_multiplier: 0.2
            })
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn invalid_thresholds_and_timers_are_rejected() -> Result<(), BossError> {
        let mut def = sample()?;
        def.phase_three_threshold = 0.8;
        assert!(def.validate().is_err());
        let mut def = sample()?;
        def.attacks[0].windup_seconds = f32::NAN;
        assert!(def.validate().is_err());
        Ok(())
    }
}
