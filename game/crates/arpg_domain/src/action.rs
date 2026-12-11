//! Pure Rust player action lifecycle, per-phase movement & cancellation policies, and cooldowns.
//!
//! Models explicit action phases (`Idle`, `Windup`, `Active`, `Recovery`, `Interrupted`, `Completed`)
//! with single-resolution strike window guarantees and composable action-speed / cooldown rules.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::combat::{CombatError, sanitize_action_speed_multiplier, sanitize_combat_dt};
use crate::ids::SkillId;
use crate::navigation::PlanarPoint;

/// Explicit lifecycle phase of a player combat or movement-producing action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ActionPhase {
    /// Neutral ready state with no active action.
    #[default]
    Idle,
    /// Pre-strike telegraph/commitment window before resolution.
    Windup,
    /// Active hit or displacement window (resolution fires at most once).
    Active,
    /// Post-strike follow-through before returning to neutral state.
    Recovery,
    /// Action was cancelled mid-execution; resets cleanly to `Idle` on next tick/start.
    Interrupted,
    /// Action finished `Recovery` normally; resets cleanly to `Idle` on next tick/start.
    Completed,
}

/// Locomotion constraint enforced while an action occupies a given lifecycle phase.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum MovementPolicy {
    /// Normal click-to-move continues uninhibited.
    FullyMobile,
    /// Active click-to-move continues scaled by `speed_multiplier` (`0.0..=1.0`).
    MovementReduced {
        /// Finite movement multiplier in `[0.0, 1.0]`.
        speed_multiplier: f32,
    },
    /// Stops existing ground movement on phase entry and blocks locomotion during the phase.
    StationaryCommitted,
    /// The action itself produces grid-validated displacement (for example Evade).
    MovementProducing,
}

impl MovementPolicy {
    /// Validates that any embedded speed multiplier is finite and in `0.0..=1.0`.
    pub fn validate(&self) -> Result<(), CombatError> {
        if let Self::MovementReduced { speed_multiplier } = *self
            && (!speed_multiplier.is_finite() || !(0.0..=1.0).contains(&speed_multiplier))
        {
            return Err(CombatError::InvalidSkillConfig(
                "MovementReduced speed_multiplier must be finite and within [0.0, 1.0]",
            ));
        }
        Ok(())
    }
}

/// Explicit reason an in-flight action may be interrupted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActionInterruptReason {
    /// Player issued a ground movement command (`LMB`).
    PlayerMove,
    /// Player triggered an explicit Defensive Evade (`Space`).
    Evade,
    /// Player requested a different offensive skill.
    SkillReplace,
    /// Combatant took incoming hit damage while performing an action.
    IncomingDamage,
    /// Combatant reached zero health.
    CombatantDied,
    /// External cancellation outside normal player input.
    ExternalCancel,
}

/// Explicit per-phase cancellation matrix authored per skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhaseCancellationPolicy {
    /// Whether issuing a ground move cancels `Windup`.
    pub move_cancels_windup: bool,
    /// Whether issuing a ground move cancels `Active`.
    pub move_cancels_active: bool,
    /// Whether issuing a ground move cancels `Recovery`.
    pub move_cancels_recovery: bool,
    /// Whether triggering Evade cancels `Windup`.
    pub evade_cancels_windup: bool,
    /// Whether triggering Evade cancels `Active`.
    pub evade_cancels_active: bool,
    /// Whether triggering Evade cancels `Recovery`.
    pub evade_cancels_recovery: bool,
    /// Whether triggering another offensive skill cancels `Windup`.
    pub skill_cancels_windup: bool,
    /// Whether triggering another offensive skill cancels `Active`.
    pub skill_cancels_active: bool,
    /// Whether triggering another offensive skill cancels `Recovery`.
    pub skill_cancels_recovery: bool,
    /// Whether incoming non-lethal hit damage interrupts `Windup`.
    #[serde(default)]
    pub damage_cancels_windup: bool,
}

impl PhaseCancellationPolicy {
    /// Evaluates whether an action currently in `phase` may be cancelled for `reason`.
    #[must_use]
    pub const fn allows_interrupt(
        &self,
        phase: ActionPhase,
        reason: ActionInterruptReason,
    ) -> bool {
        if matches!(
            reason,
            ActionInterruptReason::CombatantDied | ActionInterruptReason::ExternalCancel
        ) {
            return true;
        }
        match phase {
            ActionPhase::Idle | ActionPhase::Interrupted | ActionPhase::Completed => true,
            ActionPhase::Windup => match reason {
                ActionInterruptReason::PlayerMove => self.move_cancels_windup,
                ActionInterruptReason::Evade => self.evade_cancels_windup,
                ActionInterruptReason::SkillReplace => self.skill_cancels_windup,
                ActionInterruptReason::IncomingDamage => self.damage_cancels_windup,
                ActionInterruptReason::CombatantDied | ActionInterruptReason::ExternalCancel => {
                    true
                }
            },
            ActionPhase::Active => match reason {
                ActionInterruptReason::PlayerMove => self.move_cancels_active,
                ActionInterruptReason::Evade => self.evade_cancels_active,
                ActionInterruptReason::SkillReplace => self.skill_cancels_active,
                ActionInterruptReason::IncomingDamage => false,
                ActionInterruptReason::CombatantDied | ActionInterruptReason::ExternalCancel => {
                    true
                }
            },
            ActionPhase::Recovery => match reason {
                ActionInterruptReason::PlayerMove => self.move_cancels_recovery,
                ActionInterruptReason::Evade => self.evade_cancels_recovery,
                ActionInterruptReason::SkillReplace => self.skill_cancels_recovery,
                ActionInterruptReason::IncomingDamage => false,
                ActionInterruptReason::CombatantDied | ActionInterruptReason::ExternalCancel => {
                    true
                }
            },
        }
    }
}

/// Validated lifecycle timing and policy specification for a skill or Evade action.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionSpec {
    /// Stable identifier of the skill owning this action spec.
    pub skill_id: SkillId,
    /// Pre-resolution wind-up duration in seconds (`>= 0.0`).
    pub windup_seconds: f32,
    /// Active hit or displacement window duration in seconds (`> 0.0`).
    pub active_seconds: f32,
    /// Post-active recovery duration in seconds (`>= 0.0`).
    pub recovery_seconds: f32,
    /// Independent per-skill cooldown duration in seconds (`>= 0.0`).
    pub cooldown_seconds: f32,
    /// Movement constraint during `Windup`.
    pub windup_movement: MovementPolicy,
    /// Movement constraint during `Active`.
    pub active_movement: MovementPolicy,
    /// Movement constraint during `Recovery`.
    pub recovery_movement: MovementPolicy,
    /// Explicit interruption rules per phase and input kind.
    pub cancellation: PhaseCancellationPolicy,
    /// Whether `action_speed_multiplier` scales wind-up/active/recovery progression.
    pub scales_with_action_speed: bool,
    /// If `true`, cooldown starts immediately when the action begins; otherwise when `Active` begins.
    pub cooldown_starts_on_begin: bool,
}

impl ActionSpec {
    /// Validates all durations, cooldown, and movement policies.
    pub fn validate(&self) -> Result<(), CombatError> {
        if !self.windup_seconds.is_finite() || self.windup_seconds < 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "windup_seconds must be finite and non-negative",
            ));
        }
        if !self.active_seconds.is_finite() || self.active_seconds <= 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "active_seconds must be finite and greater than zero",
            ));
        }
        if !self.recovery_seconds.is_finite() || self.recovery_seconds < 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "recovery_seconds must be finite and non-negative",
            ));
        }
        if !self.cooldown_seconds.is_finite() || self.cooldown_seconds < 0.0 {
            return Err(CombatError::InvalidSkillConfig(
                "cooldown_seconds must be finite and non-negative",
            ));
        }
        self.windup_movement.validate()?;
        self.active_movement.validate()?;
        self.recovery_movement.validate()?;

        // MovementProducing is an active displacement window, not a generic
        // locomotion policy. The runtime only creates and advances an Evade plan
        // when the action enters Active; accepting it in Windup/Recovery would
        // freeze ordinary movement without producing any displacement.
        if matches!(self.windup_movement, MovementPolicy::MovementProducing)
            || matches!(self.recovery_movement, MovementPolicy::MovementProducing)
        {
            return Err(CombatError::InvalidSkillConfig(
                "MovementProducing is only supported during the Active phase",
            ));
        }

        Ok(())
    }

    /// Returns the [`MovementPolicy`] active in `phase`.
    #[must_use]
    pub const fn movement_for_phase(&self, phase: ActionPhase) -> MovementPolicy {
        match phase {
            ActionPhase::Windup => self.windup_movement,
            ActionPhase::Active => self.active_movement,
            ActionPhase::Recovery => self.recovery_movement,
            ActionPhase::Idle | ActionPhase::Interrupted | ActionPhase::Completed => {
                MovementPolicy::FullyMobile
            }
        }
    }
}

/// Snapshot of an action's committed spatial orientation and targeting metadata.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommittedActionTarget {
    /// Locked facing yaw around `+Y` in radians (`0.0` faces `-Z`).
    pub facing_yaw: f32,
    /// Resolved world-space planar target point (used by ground-targeted or evade skills).
    pub target_point: PlanarPoint,
    /// Optional selected entity bits at initiation (informational/optional only).
    pub optional_entity_bits: Option<u64>,
}

/// Transition events emitted during one [`ActionRuntime::tick`] step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionTickOutcome {
    /// Lifecycle phase before this tick.
    pub phase_before: ActionPhase,
    /// Lifecycle phase after this tick.
    pub phase_after: ActionPhase,
    /// `true` on the single tick when the action entered `Active`.
    pub entered_active: bool,
    /// `true` at most once per action instance, when spatial hit resolution should execute.
    pub resolve_strike_window: bool,
    /// `true` on the tick when the action entered `Recovery`.
    pub entered_recovery: bool,
    /// `true` on the tick when `Recovery` completed.
    pub completed: bool,
}

/// Mutable runtime state for the player's currently executing action and independent cooldowns.
#[derive(Debug, Clone, Default)]
pub struct ActionRuntime {
    phase: ActionPhase,
    active_skill: Option<SkillId>,
    phase_remaining: f32,
    phase_elapsed: f32,
    has_resolved_active_window: bool,
    committed_target: Option<CommittedActionTarget>,
    cooldowns: BTreeMap<SkillId, f32>,
}

impl ActionRuntime {
    /// Creates an idle [`ActionRuntime`] with no active cooldowns.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current lifecycle phase.
    #[must_use]
    pub const fn phase(&self) -> ActionPhase {
        self.phase
    }

    /// Active or most recently completed/interrupted skill ID, if still observable.
    #[must_use]
    pub fn active_skill(&self) -> Option<&SkillId> {
        self.active_skill.as_ref()
    }

    /// Locked spatial aim/target metadata for the active action, if any.
    #[must_use]
    pub const fn committed_target(&self) -> Option<CommittedActionTarget> {
        self.committed_target
    }

    /// Remaining time in seconds for the current phase.
    #[must_use]
    pub const fn phase_remaining(&self) -> f32 {
        self.phase_remaining
    }

    /// Elapsed time in seconds within the current phase.
    #[must_use]
    pub const fn phase_elapsed(&self) -> f32 {
        self.phase_elapsed
    }

    /// Whether the single-resolution strike flag has already fired for the current action.
    #[must_use]
    pub const fn has_resolved_active_window(&self) -> bool {
        self.has_resolved_active_window
    }

    /// Returns `true` when in `Windup`, `Active`, or `Recovery`.
    #[must_use]
    pub const fn is_busy(&self) -> bool {
        matches!(
            self.phase,
            ActionPhase::Windup | ActionPhase::Active | ActionPhase::Recovery
        )
    }

    /// Returns remaining cooldown in seconds for `skill_id` (`0.0` if ready).
    #[must_use]
    pub fn cooldown_remaining(&self, skill_id: &SkillId) -> f32 {
        self.cooldowns.get(skill_id).copied().unwrap_or(0.0)
    }

    /// Returns `true` if `skill_id` has zero remaining cooldown.
    #[must_use]
    pub fn is_off_cooldown(&self, skill_id: &SkillId) -> bool {
        self.cooldown_remaining(skill_id) <= 0.0
    }

    /// Evaluates whether an in-flight action can be interrupted for `reason`.
    #[must_use]
    pub fn can_interrupt(
        &self,
        active_spec: Option<&ActionSpec>,
        reason: ActionInterruptReason,
    ) -> bool {
        if !self.is_busy() {
            return true;
        }
        let Some(spec) = active_spec else {
            return true;
        };
        spec.cancellation.allows_interrupt(self.phase, reason)
    }

    /// Attempts to interrupt an active action if `active_spec`'s cancellation policy allows it.
    ///
    /// Returns `true` when either no action was busy or the active action transitioned to `Interrupted`.
    pub fn try_interrupt(
        &mut self,
        active_spec: Option<&ActionSpec>,
        reason: ActionInterruptReason,
    ) -> bool {
        if !self.is_busy() {
            return true;
        }
        if !self.can_interrupt(active_spec, reason) {
            return false;
        }
        self.phase = ActionPhase::Interrupted;
        self.phase_remaining = 0.0;
        self.phase_elapsed = 0.0;
        self.committed_target = None;
        true
    }

    /// Clears active action state and cooldowns completely (for death reset).
    pub fn reset_all(&mut self) {
        self.phase = ActionPhase::Idle;
        self.active_skill = None;
        self.phase_remaining = 0.0;
        self.phase_elapsed = 0.0;
        self.has_resolved_active_window = false;
        self.committed_target = None;
        self.cooldowns.clear();
    }

    /// Begins a new action if `spec` is off cooldown and any currently running action allows
    /// interruption for `interrupt_reason`.
    pub fn try_begin_action(
        &mut self,
        spec: &ActionSpec,
        active_spec: Option<&ActionSpec>,
        interrupt_reason: ActionInterruptReason,
        committed_target: CommittedActionTarget,
    ) -> Result<ActionTickOutcome, &'static str> {
        if spec.validate().is_err() {
            return Err("invalid ActionSpec");
        }
        if !self.is_off_cooldown(&spec.skill_id) {
            return Err("skill is on cooldown");
        }
        if self.is_busy() && !self.try_interrupt(active_spec, interrupt_reason) {
            return Err("current action phase cannot be interrupted");
        }

        let phase_before = self.phase;
        self.active_skill = Some(spec.skill_id.clone());
        self.committed_target = Some(committed_target);
        self.phase_elapsed = 0.0;
        self.has_resolved_active_window = false;

        if spec.cooldown_starts_on_begin && spec.cooldown_seconds > 0.0 {
            self.cooldowns
                .insert(spec.skill_id.clone(), spec.cooldown_seconds);
        }

        if spec.windup_seconds > 0.0 {
            self.phase = ActionPhase::Windup;
            self.phase_remaining = spec.windup_seconds;
            Ok(ActionTickOutcome {
                phase_before,
                phase_after: ActionPhase::Windup,
                entered_active: false,
                resolve_strike_window: false,
                entered_recovery: false,
                completed: false,
            })
        } else {
            self.phase = ActionPhase::Active;
            self.phase_remaining = spec.active_seconds;
            self.has_resolved_active_window = true;
            if spec.cooldown_seconds > 0.0 {
                self.cooldowns
                    .insert(spec.skill_id.clone(), spec.cooldown_seconds);
            }
            Ok(ActionTickOutcome {
                phase_before,
                phase_after: ActionPhase::Active,
                entered_active: true,
                resolve_strike_window: true,
                entered_recovery: false,
                completed: false,
            })
        }
    }

    /// Advances all cooldowns (in real combat `dt`) and the active action lifecycle (at most one
    /// phase transition per tick, optionally scaled by `action_speed_multiplier`).
    pub fn tick(
        &mut self,
        dt_seconds: f32,
        action_speed_multiplier: f32,
        active_spec: Option<&ActionSpec>,
    ) -> ActionTickOutcome {
        let dt = sanitize_combat_dt(dt_seconds);
        self.tick_cooldowns(dt);

        let phase_before = self.phase;
        let mut outcome = ActionTickOutcome {
            phase_before,
            phase_after: phase_before,
            entered_active: false,
            resolve_strike_window: false,
            entered_recovery: false,
            completed: false,
        };

        if matches!(
            self.phase,
            ActionPhase::Completed | ActionPhase::Interrupted
        ) {
            self.phase = ActionPhase::Idle;
            self.active_skill = None;
            self.phase_remaining = 0.0;
            self.phase_elapsed = 0.0;
            self.has_resolved_active_window = false;
            self.committed_target = None;
            outcome.phase_after = ActionPhase::Idle;
            return outcome;
        }

        if self.phase == ActionPhase::Idle || dt <= 0.0 {
            return outcome;
        }

        let Some(spec) = active_spec else {
            // The active definition disappeared (for example after a future
            // hot-reload). Clear the complete active-action snapshot so stale
            // committed targeting cannot leak into a later action.
            self.phase = ActionPhase::Idle;
            self.active_skill = None;
            self.phase_remaining = 0.0;
            self.phase_elapsed = 0.0;
            self.has_resolved_active_window = false;
            self.committed_target = None;
            outcome.phase_after = ActionPhase::Idle;
            return outcome;
        };

        let speed = if spec.scales_with_action_speed {
            sanitize_action_speed_multiplier(action_speed_multiplier)
        } else {
            1.0
        };
        let step_dt = dt * speed;
        if !step_dt.is_finite() || step_dt <= 0.0 {
            return outcome;
        }

        self.phase_elapsed += step_dt;
        self.phase_remaining = (self.phase_remaining - step_dt).max(0.0);

        match self.phase {
            ActionPhase::Windup => {
                if self.phase_remaining <= 0.0 {
                    self.phase = ActionPhase::Active;
                    self.phase_remaining = spec.active_seconds;
                    self.phase_elapsed = 0.0;
                    outcome.entered_active = true;
                    if !self.has_resolved_active_window {
                        self.has_resolved_active_window = true;
                        outcome.resolve_strike_window = true;
                    }
                    if spec.cooldown_seconds > 0.0 {
                        self.cooldowns
                            .entry(spec.skill_id.clone())
                            .or_insert(spec.cooldown_seconds);
                        if !spec.cooldown_starts_on_begin
                            && let Some(cd) = self.cooldowns.get_mut(&spec.skill_id)
                        {
                            *cd = spec.cooldown_seconds;
                        }
                    }
                }
            }
            ActionPhase::Active => {
                if self.phase_remaining <= 0.0 {
                    if spec.recovery_seconds > 0.0 {
                        self.phase = ActionPhase::Recovery;
                        self.phase_remaining = spec.recovery_seconds;
                        self.phase_elapsed = 0.0;
                        outcome.entered_recovery = true;
                    } else {
                        self.phase = ActionPhase::Completed;
                        self.phase_remaining = 0.0;
                        self.phase_elapsed = 0.0;
                        self.committed_target = None;
                        outcome.completed = true;
                    }
                }
            }
            ActionPhase::Recovery => {
                if self.phase_remaining <= 0.0 {
                    self.phase = ActionPhase::Completed;
                    self.phase_remaining = 0.0;
                    self.phase_elapsed = 0.0;
                    self.committed_target = None;
                    outcome.completed = true;
                }
            }
            ActionPhase::Idle | ActionPhase::Interrupted | ActionPhase::Completed => {}
        }

        outcome.phase_after = self.phase;
        outcome
    }

    fn tick_cooldowns(&mut self, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        self.cooldowns.retain(|_, remaining| {
            *remaining = (*remaining - dt).max(0.0);
            *remaining > 0.0
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skills::{basic_strike, evade, heavy_strike};

    fn dummy_target() -> CommittedActionTarget {
        CommittedActionTarget {
            facing_yaw: 0.0,
            target_point: PlanarPoint::new(0.0, -1.5),
            optional_entity_bits: None,
        }
    }

    #[test]
    fn action_spec_rejects_movement_producing_outside_active_phase() {
        let mut spec = basic_strike().lifecycle;
        spec.windup_movement = MovementPolicy::MovementProducing;
        assert!(spec.validate().is_err());

        let mut spec = basic_strike().lifecycle;
        spec.recovery_movement = MovementPolicy::MovementProducing;
        assert!(spec.validate().is_err());
    }

    #[test]
    fn missing_active_definition_clears_all_committed_action_state() {
        let mut runtime = ActionRuntime::new();
        let skill = basic_strike();
        match runtime.try_begin_action(
            &skill.lifecycle,
            None,
            ActionInterruptReason::SkillReplace,
            dummy_target(),
        ) {
            Ok(_) => {}
            Err(error) => panic!("baseline skill spec should start: {error}"),
        }
        let outcome = runtime.tick(0.05, 1.0, None);
        assert_eq!(outcome.phase_after, ActionPhase::Idle);
        assert_eq!(runtime.phase(), ActionPhase::Idle);
        assert!(runtime.active_skill().is_none());
        assert!(runtime.committed_target().is_none());
    }

    #[test]
    fn zero_windup_action_reports_immediate_single_resolution() {
        let mut skill = basic_strike();
        skill.lifecycle.windup_seconds = 0.0;
        let mut runtime = ActionRuntime::new();
        let started = match runtime.try_begin_action(
            &skill.lifecycle,
            None,
            ActionInterruptReason::SkillReplace,
            dummy_target(),
        ) {
            Ok(outcome) => outcome,
            Err(error) => panic!("valid zero-windup action should start: {error}"),
        };
        assert!(started.entered_active);
        assert!(started.resolve_strike_window);
        assert_eq!(runtime.phase(), ActionPhase::Active);
    }

    #[test]
    fn action_lifecycle_transitions_cleanly_and_resolves_once() {
        let skill = basic_strike();
        let spec = &skill.lifecycle;
        let mut rt = ActionRuntime::new();
        assert_eq!(rt.phase(), ActionPhase::Idle);

        let start = rt.try_begin_action(
            spec,
            None,
            ActionInterruptReason::SkillReplace,
            dummy_target(),
        );
        assert!(start.is_ok());
        assert_eq!(rt.phase(), ActionPhase::Windup);

        // Advance through 0.16s windup -> enters Active and triggers strike resolution once.
        let mut strike_triggers = 0_u32;
        for _ in 0..20 {
            let out = rt.tick(0.02, 1.0, Some(spec));
            if out.resolve_strike_window {
                strike_triggers += 1;
            }
            if out.phase_after == ActionPhase::Active {
                break;
            }
        }
        assert_eq!(rt.phase(), ActionPhase::Active);
        assert_eq!(strike_triggers, 1);

        // Advance through remaining Active window -> enters Recovery with zero extra strike triggers.
        for _ in 0..10 {
            let out = rt.tick(0.02, 1.0, Some(spec));
            assert!(!out.resolve_strike_window);
            if out.phase_after == ActionPhase::Recovery {
                break;
            }
        }
        assert_eq!(rt.phase(), ActionPhase::Recovery);

        // Advance through Recovery -> Completed -> next tick returns to Idle.
        for _ in 0..20 {
            let out = rt.tick(0.02, 1.0, Some(spec));
            assert!(!out.resolve_strike_window);
            if out.phase_after == ActionPhase::Completed {
                break;
            }
        }
        assert_eq!(rt.phase(), ActionPhase::Completed);

        let idle_out = rt.tick(0.02, 1.0, None);
        assert_eq!(idle_out.phase_after, ActionPhase::Idle);
        assert!(rt.active_skill().is_none());
    }

    #[test]
    fn cancellation_policy_distinguishes_basic_strike_heavy_strike_and_evade() {
        let basic = basic_strike();
        let heavy = heavy_strike();
        let evade_skill = evade();
        let mut rt = ActionRuntime::new();

        // Heavy Strike windup resists ground-move cancel, but allows Evade cancel.
        assert!(
            rt.try_begin_action(
                &heavy.lifecycle,
                None,
                ActionInterruptReason::SkillReplace,
                dummy_target()
            )
            .is_ok()
        );
        assert!(!rt.try_interrupt(Some(&heavy.lifecycle), ActionInterruptReason::PlayerMove));
        assert_eq!(rt.phase(), ActionPhase::Windup);

        // Evade interrupts Heavy Strike Windup without consuming Heavy Strike's cooldown!
        assert!(
            rt.try_begin_action(
                &evade_skill.lifecycle,
                Some(&heavy.lifecycle),
                ActionInterruptReason::Evade,
                dummy_target()
            )
            .is_ok()
        );
        assert!(rt.is_off_cooldown(&heavy.id));
        assert!(!rt.is_off_cooldown(&evade_skill.id));

        // Evade itself cannot be interrupted by PlayerMove or another SkillReplace.
        assert!(!rt.try_interrupt(
            Some(&evade_skill.lifecycle),
            ActionInterruptReason::PlayerMove
        ));
        assert!(!rt.try_interrupt(
            Some(&evade_skill.lifecycle),
            ActionInterruptReason::SkillReplace
        ));

        // Basic Strike resists move during Windup, allows move cancel during Recovery.
        let mut basic_rt = ActionRuntime::new();
        assert!(
            basic_rt
                .try_begin_action(
                    &basic.lifecycle,
                    None,
                    ActionInterruptReason::SkillReplace,
                    dummy_target()
                )
                .is_ok()
        );
        assert!(!basic_rt.try_interrupt(Some(&basic.lifecycle), ActionInterruptReason::PlayerMove));
        for _ in 0..20 {
            let out = basic_rt.tick(0.02, 1.0, Some(&basic.lifecycle));
            if out.phase_after == ActionPhase::Recovery {
                break;
            }
        }
        assert_eq!(basic_rt.phase(), ActionPhase::Recovery);
        assert!(basic_rt.try_interrupt(Some(&basic.lifecycle), ActionInterruptReason::PlayerMove));
        assert_eq!(basic_rt.phase(), ActionPhase::Interrupted);
    }

    #[test]
    fn independent_cooldowns_block_same_skill_while_permitting_other_ready_skills() {
        let heavy = heavy_strike();
        let basic = basic_strike();
        let mut rt = ActionRuntime::new();

        assert!(
            rt.try_begin_action(
                &heavy.lifecycle,
                None,
                ActionInterruptReason::SkillReplace,
                dummy_target()
            )
            .is_ok()
        );
        // Run Heavy Strike through Active and Recovery into Idle.
        for _ in 0..60 {
            rt.tick(0.02, 1.0, Some(&heavy.lifecycle));
            if rt.phase() == ActionPhase::Idle {
                break;
            }
        }
        assert_eq!(rt.phase(), ActionPhase::Idle);
        assert!(!rt.is_off_cooldown(&heavy.id));
        // Heavy Strike is still on cooldown; Basic Strike is ready!
        assert!(
            rt.try_begin_action(
                &heavy.lifecycle,
                None,
                ActionInterruptReason::SkillReplace,
                dummy_target()
            )
            .is_err()
        );
        assert!(
            rt.try_begin_action(
                &basic.lifecycle,
                None,
                ActionInterruptReason::SkillReplace,
                dummy_target()
            )
            .is_ok()
        );
    }

    #[test]
    fn incoming_damage_and_death_cancellation_never_resolve_cancelled_windup_later() {
        let mut interruptible = basic_strike();
        interruptible.lifecycle.cancellation.damage_cancels_windup = true;
        let poise = heavy_strike();
        let mut rt = ActionRuntime::new();

        // Non-interruptible poise skill ignores IncomingDamage during Windup.
        assert!(
            rt.try_begin_action(
                &poise.lifecycle,
                None,
                ActionInterruptReason::SkillReplace,
                dummy_target()
            )
            .is_ok()
        );
        assert!(!rt.try_interrupt(
            Some(&poise.lifecycle),
            ActionInterruptReason::IncomingDamage
        ));
        assert_eq!(rt.phase(), ActionPhase::Windup);

        // Death cancels anything immediately and never fires Active strike later.
        assert!(rt.try_interrupt(Some(&poise.lifecycle), ActionInterruptReason::CombatantDied));
        assert_eq!(rt.phase(), ActionPhase::Interrupted);
        for _ in 0..30 {
            let out = rt.tick(0.05, 1.0, Some(&poise.lifecycle));
            assert!(!out.resolve_strike_window);
        }

        // Configurable damage_cancels_windup interrupts Windup cleanly without resolving later.
        assert!(
            rt.try_begin_action(
                &interruptible.lifecycle,
                None,
                ActionInterruptReason::SkillReplace,
                dummy_target()
            )
            .is_ok()
        );
        assert!(rt.try_interrupt(
            Some(&interruptible.lifecycle),
            ActionInterruptReason::IncomingDamage
        ));
        assert_eq!(rt.phase(), ActionPhase::Interrupted);
        for _ in 0..20 {
            let out = rt.tick(0.05, 1.0, Some(&interruptible.lifecycle));
            assert!(!out.resolve_strike_window);
        }
    }
}
