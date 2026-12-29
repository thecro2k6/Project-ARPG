class_name BossRuntime
extends RefCounted

## Deterministic multi-phase boss state machine. No SceneTree, physics or wall-clock dependency.

enum Phase { DORMANT, ENGAGING, PHASE_ONE, PHASE_TRANSITION, PHASE_TWO, PHASE_THREE, DEFEATED }

var definition: BossDefinitionResource
var phase: Phase = Phase.DORMANT
var current_health: float = 0.0
var pending_phase: int = -1
var pending_damage: float = 0.0
var committed_attack: Dictionary = {}
var cooldowns: Dictionary = {}
var next_attack_sequence: int = 1
var replay_seed_u64: String = "0000000000000000"

func initialize(authored: BossDefinitionResource, replay_health_multiplier: float = 1.0, replay_recovery_multiplier: float = 1.0, seed_u64: String = "0000000000000000") -> Dictionary:
	if authored == null: return {"ok": false, "error": "boss_definition_missing"}
	var issues: PackedStringArray = authored.validate()
	if not issues.is_empty(): return {"ok": false, "error": "boss_definition_invalid", "issues": issues}
	if not is_finite(replay_health_multiplier) or replay_health_multiplier < 1.0 or replay_health_multiplier > 2.0 or not is_finite(replay_recovery_multiplier) or replay_recovery_multiplier < 0.5 or replay_recovery_multiplier > 1.0:
		return {"ok": false, "error": "boss_replay_modifiers_invalid"}
	if not bool(Unsigned64Codec.decode(seed_u64).get("ok", false)): return {"ok": false, "error": "boss_seed_invalid"}
	definition = authored.duplicate(true) as BossDefinitionResource
	definition.max_health *= replay_health_multiplier
	cooldowns.clear()
	if not is_finite(definition.max_health): return {"ok": false, "error": "boss_replay_health_overflow"}
	for attack_id: String in definition.attack_ids:
		# Attack Resources are immutable authored definitions; recovery scaling is applied when read.
		cooldowns[attack_id] = 0.0
	phase = Phase.DORMANT
	current_health = definition.max_health
	pending_phase = -1
	pending_damage = 0.0
	committed_attack.clear()
	next_attack_sequence = 1
	replay_seed_u64 = seed_u64
	_replay_recovery_multiplier = replay_recovery_multiplier
	return {"ok": true}

var _replay_recovery_multiplier: float = 1.0

func engage() -> Dictionary:
	if phase != Phase.DORMANT: return {"ok": false, "error": "boss_invalid_state"}
	phase = Phase.PHASE_ONE
	return {"ok": true, "phase": phase}

func apply_damage(amount: float) -> Dictionary:
	if definition == null or phase in [Phase.DORMANT, Phase.DEFEATED]: return {"ok": false, "error": "boss_invalid_state", "applied": 0.0}
	if not is_finite(current_health) or current_health < 0.0 or current_health > definition.max_health: return {"ok": false, "error": "boss_invalid_state", "applied": 0.0}
	if not is_finite(amount) or amount < 0.0: return {"ok": false, "error": "boss_invalid_damage", "applied": 0.0}
	if phase == Phase.PHASE_TRANSITION: return {"ok": true, "applied": 0.0, "deferred": true}
	return _apply_damage_capped(amount)

func _apply_damage_capped(amount: float) -> Dictionary:
	var threshold: float = INF
	match phase:
		Phase.PHASE_ONE: threshold = definition.max_health * definition.phase_two_threshold
		Phase.PHASE_TWO: threshold = definition.max_health * definition.phase_three_threshold
		Phase.PHASE_THREE: threshold = 0.0
		_: return {"ok": false, "error": "boss_invalid_state", "applied": 0.0}
	var applied: float = minf(amount, current_health if phase == Phase.PHASE_THREE else maxf(current_health - threshold, 0.0))
	current_health = maxf(current_health - applied, 0.0)
	var remainder: float = maxf(amount - applied, 0.0)
	if current_health <= 0.0:
		phase = Phase.DEFEATED
		pending_phase = -1
		pending_damage = 0.0
		committed_attack.clear()
		return {"ok": true, "applied": applied, "defeated": true}
	var next_phase: int = -1
	if phase == Phase.PHASE_ONE and current_health / definition.max_health <= definition.phase_two_threshold: next_phase = Phase.PHASE_TWO
	elif phase == Phase.PHASE_TWO and current_health / definition.max_health <= definition.phase_three_threshold: next_phase = Phase.PHASE_THREE
	if next_phase >= 0:
		pending_phase = next_phase
		pending_damage = remainder
		phase = Phase.PHASE_TRANSITION
		committed_attack.clear()
	return {"ok": true, "applied": applied, "phase_transition": next_phase >= 0, "pending_phase": next_phase}

func complete_phase_transition() -> Dictionary:
	if phase != Phase.PHASE_TRANSITION or pending_phase < 0 or not is_finite(pending_damage) or pending_damage < 0.0:
		return {"ok": false, "error": "boss_transition_invalid_state"}
	phase = pending_phase
	pending_phase = -1
	var deferred: float = pending_damage
	pending_damage = 0.0
	if deferred > 0.0: return _apply_damage_capped(deferred)
	return {"ok": true, "applied": 0.0, "phase": phase}

func select_next_attack(registry: ContentRegistry) -> String:
	if definition == null or registry == null: return ""
	var phase_key: String = _phase_key()
	if phase_key.is_empty() or next_attack_sequence <= 0: return ""
	var ready: Array[String] = []
	for attack_id: String in definition.attack_ids:
		var attack: BossAttackDefinitionResource = registry.get_definition(attack_id) as BossAttackDefinitionResource
		if attack != null and attack.phases.has(phase_key) and float(cooldowns.get(attack_id, 0.0)) <= 0.0: ready.append(attack_id)
	if ready.is_empty(): return ""
	return ready[(next_attack_sequence - 1) % ready.size()]

func commit_attack(registry: ContentRegistry, attack_id: String, origin: Vector2, facing_yaw: float) -> Dictionary:
	if definition == null or registry == null or not committed_attack.is_empty() or not origin.is_finite() or not is_finite(facing_yaw) or next_attack_sequence <= 0 or next_attack_sequence >= 0x7FFFFFFFFFFFFFFF:
		return {"ok": false, "error": "boss_commit_invalid_state"}
	var attack: BossAttackDefinitionResource = registry.get_definition(attack_id) as BossAttackDefinitionResource
	if attack == null or not definition.attack_ids.has(attack_id): return {"ok": false, "error": "boss_attack_unknown"}
	if not attack.phases.has(_phase_key()): return {"ok": false, "error": "boss_attack_unavailable_in_phase"}
	if float(cooldowns.get(attack_id, 0.0)) > 0.0: return {"ok": false, "error": "boss_attack_on_cooldown"}
	var shape_data: Dictionary = {"shape": attack.shape, "range": attack.range, "radius": attack.radius, "half_angle_radians": attack.half_angle_radians, "half_width": attack.half_width}
	committed_attack = {"attack_id": attack_id, "sequence": next_attack_sequence, "origin": origin, "facing_yaw": facing_yaw, "shape": shape_data, "damage": attack.damage, "windup_seconds": attack.windup_seconds, "active_seconds": attack.active_seconds, "recovery_seconds": attack.recovery_seconds * _replay_recovery_multiplier, "cooldown_seconds": attack.cooldown_seconds, "resolved": false}
	next_attack_sequence += 1
	return {"ok": true, "attack": committed_attack.duplicate(true)}

func resolve_committed_attack() -> Dictionary:
	if committed_attack.is_empty(): return {"ok": false, "error": "boss_no_committed_attack"}
	if bool(committed_attack.get("resolved", false)): return {"ok": true, "attack": {}, "already_resolved": true}
	committed_attack["resolved"] = true
	return {"ok": true, "attack": committed_attack.duplicate(true), "already_resolved": false}

func finish_attack() -> Dictionary:
	if committed_attack.is_empty() or not bool(committed_attack.get("resolved", false)): return {"ok": false, "error": "boss_attack_not_resolved"}
	var attack_id: String = str(committed_attack["attack_id"])
	cooldowns[attack_id] = float(committed_attack["cooldown_seconds"])
	committed_attack.clear()
	return {"ok": true}

func tick_cooldowns(delta: float) -> Dictionary:
	if not is_finite(delta) or delta < 0.0: return {"ok": false, "error": "boss_invalid_delta"}
	for attack_id: String in cooldowns.keys().duplicate():
		var remaining: float = float(cooldowns[attack_id])
		if not is_finite(remaining) or remaining < 0.0: return {"ok": false, "error": "boss_invalid_cooldown_state"}
		remaining = maxf(remaining - delta, 0.0)
		if remaining <= 0.0: cooldowns.erase(attack_id)
		else: cooldowns[attack_id] = remaining
	return {"ok": true}

func _phase_key() -> String:
	match phase:
		Phase.PHASE_ONE: return "phase_one"
		Phase.PHASE_TWO: return "phase_two"
		Phase.PHASE_THREE: return "phase_three"
	return ""
