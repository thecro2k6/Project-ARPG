class_name ActionRuntime
extends RefCounted

## Explicit skill action phases, interruption matrix and independent cooldowns.

enum Phase { IDLE, WINDUP, ACTIVE, RECOVERY, INTERRUPTED, COMPLETED }
enum MovementPolicy { FULLY_MOBILE, MOVEMENT_REDUCED, STATIONARY_COMMITTED, MOVEMENT_PRODUCING }
enum InterruptReason { PLAYER_MOVE, EVADE, SKILL_REPLACE, INCOMING_DAMAGE, COMBATANT_DIED, EXTERNAL_CANCEL }

const MAX_STEP_DT: float = 0.05
const MAX_ACTION_SPEED: float = 10.0

var phase: Phase = Phase.IDLE
var active_skill_id: String = ""
var phase_remaining: float = 0.0
var phase_elapsed: float = 0.0
var has_resolved_active_window: bool = false
var committed_target: Dictionary = {}
var cooldowns: Dictionary = {}

func is_busy() -> bool:
	return phase == Phase.WINDUP or phase == Phase.ACTIVE or phase == Phase.RECOVERY

func cooldown_remaining(skill_id: String) -> float:
	return maxf(float(cooldowns.get(skill_id, 0.0)), 0.0)

func is_off_cooldown(skill_id: String) -> bool:
	return cooldown_remaining(skill_id) <= 0.0

func can_interrupt(active_spec: SkillDefinitionResource, reason: InterruptReason) -> bool:
	if not is_busy() or active_spec == null:
		return true
	return _allows_interrupt(active_spec, phase, reason)

func try_interrupt(active_spec: SkillDefinitionResource, reason: InterruptReason) -> bool:
	if not is_busy():
		return true
	if not can_interrupt(active_spec, reason):
		return false
	phase = Phase.INTERRUPTED
	phase_remaining = 0.0
	phase_elapsed = 0.0
	committed_target.clear()
	return true

func try_begin_action(spec: SkillDefinitionResource, active_spec: SkillDefinitionResource, reason: InterruptReason, target: Dictionary) -> Dictionary:
	if spec == null or not spec.validate().is_empty():
		return {"ok": false, "error": "invalid_skill_spec"}
	if not is_off_cooldown(spec.content_id):
		return {"ok": false, "error": "skill_on_cooldown"}
	if is_busy() and not try_interrupt(active_spec, reason):
		return {"ok": false, "error": "current_phase_cannot_be_interrupted"}
	var phase_before: Phase = phase
	active_skill_id = spec.content_id
	committed_target = target.duplicate(true)
	phase_elapsed = 0.0
	has_resolved_active_window = false
	if spec.cooldown_starts_on_begin and spec.cooldown_seconds > 0.0:
		cooldowns[spec.content_id] = spec.cooldown_seconds
	if spec.windup_seconds > 0.0:
		phase = Phase.WINDUP
		phase_remaining = spec.windup_seconds
		return _outcome(phase_before, false, false, false, false)
	phase = Phase.ACTIVE
	phase_remaining = spec.active_seconds
	has_resolved_active_window = true
	if spec.cooldown_seconds > 0.0:
		cooldowns[spec.content_id] = spec.cooldown_seconds
	return _outcome(phase_before, true, true, false, false)

func tick(delta: float, action_speed_multiplier: float, active_spec: SkillDefinitionResource) -> Dictionary:
	var dt: float = clampf(delta, 0.0, MAX_STEP_DT) if is_finite(delta) and delta > 0.0 else 0.0
	_tick_cooldowns(dt)
	var phase_before: Phase = phase
	if phase == Phase.COMPLETED or phase == Phase.INTERRUPTED:
		_reset_active_state()
		return _outcome(phase_before, false, false, false, false)
	if phase == Phase.IDLE or dt <= 0.0:
		return _outcome(phase_before, false, false, false, false)
	if active_spec == null or active_spec.content_id != active_skill_id or not active_spec.validate().is_empty():
		_reset_active_state()
		return _outcome(phase_before, false, false, false, false)
	var speed: float = clampf(action_speed_multiplier, 0.0, MAX_ACTION_SPEED) if is_finite(action_speed_multiplier) and action_speed_multiplier > 0.0 else 0.0
	if not active_spec.scales_with_action_speed:
		speed = 1.0
	var step_delta: float = dt * speed
	if step_delta <= 0.0:
		return _outcome(phase_before, false, false, false, false)
	phase_elapsed += step_delta
	phase_remaining = maxf(phase_remaining - step_delta, 0.0)
	var entered_active: bool = false
	var resolve_active: bool = false
	var entered_recovery: bool = false
	var completed: bool = false
	match phase:
		Phase.WINDUP:
			if phase_remaining <= 0.0:
				phase = Phase.ACTIVE
				phase_remaining = active_spec.active_seconds
				phase_elapsed = 0.0
				entered_active = true
				if not has_resolved_active_window:
					has_resolved_active_window = true
					resolve_active = true
				if active_spec.cooldown_seconds > 0.0 and not active_spec.cooldown_starts_on_begin:
					cooldowns[active_skill_id] = active_spec.cooldown_seconds
		Phase.ACTIVE:
			if phase_remaining <= 0.0:
				if active_spec.recovery_seconds > 0.0:
					phase = Phase.RECOVERY
					phase_remaining = active_spec.recovery_seconds
					phase_elapsed = 0.0
					entered_recovery = true
				else:
					phase = Phase.COMPLETED
					phase_remaining = 0.0
					phase_elapsed = 0.0
					committed_target.clear()
					completed = true
		Phase.RECOVERY:
			if phase_remaining <= 0.0:
				phase = Phase.COMPLETED
				phase_remaining = 0.0
				phase_elapsed = 0.0
				committed_target.clear()
				completed = true
	return _outcome(phase_before, entered_active, resolve_active, entered_recovery, completed)

func movement_policy_for_phase(spec: SkillDefinitionResource, requested_phase: Phase = phase) -> Dictionary:
	if spec == null:
		return {"policy": MovementPolicy.FULLY_MOBILE, "speed_multiplier": 1.0}
	match requested_phase:
		Phase.WINDUP:
			return {"policy": spec.windup_movement, "speed_multiplier": spec.windup_speed_multiplier}
		Phase.ACTIVE:
			return {"policy": spec.active_movement, "speed_multiplier": spec.active_speed_multiplier}
		Phase.RECOVERY:
			return {"policy": spec.recovery_movement, "speed_multiplier": spec.recovery_speed_multiplier}
	return {"policy": MovementPolicy.FULLY_MOBILE, "speed_multiplier": 1.0}

func reset_all() -> void:
	_reset_active_state()
	cooldowns.clear()

func _allows_interrupt(spec: SkillDefinitionResource, current_phase: Phase, reason: InterruptReason) -> bool:
	if reason == InterruptReason.COMBATANT_DIED or reason == InterruptReason.EXTERNAL_CANCEL:
		return true
	if current_phase == Phase.IDLE or current_phase == Phase.INTERRUPTED or current_phase == Phase.COMPLETED:
		return true
	match current_phase:
		Phase.WINDUP:
			match reason:
				InterruptReason.PLAYER_MOVE: return spec.move_cancels_windup
				InterruptReason.EVADE: return spec.evade_cancels_windup
				InterruptReason.SKILL_REPLACE: return spec.skill_cancels_windup
				InterruptReason.INCOMING_DAMAGE: return spec.damage_cancels_windup
		Phase.ACTIVE:
			match reason:
				InterruptReason.PLAYER_MOVE: return spec.move_cancels_active
				InterruptReason.EVADE: return spec.evade_cancels_active
				InterruptReason.SKILL_REPLACE: return spec.skill_cancels_active
				InterruptReason.INCOMING_DAMAGE: return false
		Phase.RECOVERY:
			match reason:
				InterruptReason.PLAYER_MOVE: return spec.move_cancels_recovery
				InterruptReason.EVADE: return spec.evade_cancels_recovery
				InterruptReason.SKILL_REPLACE: return spec.skill_cancels_recovery
				InterruptReason.INCOMING_DAMAGE: return false
	return false

func _tick_cooldowns(delta: float) -> void:
	if delta <= 0.0:
		return
	for skill_id: Variant in cooldowns.keys():
		var remaining: float = maxf(float(cooldowns[skill_id]) - delta, 0.0)
		if remaining <= 0.0:
			cooldowns.erase(skill_id)
		else:
			cooldowns[skill_id] = remaining

func _reset_active_state() -> void:
	phase = Phase.IDLE
	active_skill_id = ""
	phase_remaining = 0.0
	phase_elapsed = 0.0
	has_resolved_active_window = false
	committed_target.clear()

func _outcome(before: Phase, entered_active: bool, resolve_active: bool, entered_recovery: bool, completed: bool) -> Dictionary:
	return {"ok": true, "phase_before": before, "phase_after": phase, "entered_active": entered_active, "resolve_strike_window": resolve_active, "entered_recovery": entered_recovery, "completed": completed}
