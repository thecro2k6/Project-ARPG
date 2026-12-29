class_name CombatHealth
extends RefCounted

## Validated health pool with explicit damage outcomes and a single death edge.

const STATUS_APPLIED: StringName = &"applied"
const STATUS_ZERO_DAMAGE: StringName = &"zero_damage"
const STATUS_ALREADY_DEAD: StringName = &"already_dead"
const STATUS_INVALID_AMOUNT: StringName = &"invalid_amount"

var current: float = 0.0
var maximum: float = 1.0

static func create(maximum_health: float) -> Dictionary:
	if not is_finite(maximum_health) or maximum_health <= 0.0:
		return {"ok": false, "error": "invalid_max_health"}
	var health: CombatHealth = CombatHealth.new()
	health.current = maximum_health
	health.maximum = maximum_health
	return {"ok": true, "health": health}

static func from_parts(current_health: float, maximum_health: float) -> Dictionary:
	if not is_finite(maximum_health) or maximum_health <= 0.0:
		return {"ok": false, "error": "invalid_max_health"}
	if not is_finite(current_health) or current_health < 0.0 or current_health > maximum_health:
		return {"ok": false, "error": "invalid_current_health"}
	var health: CombatHealth = CombatHealth.new()
	health.current = current_health
	health.maximum = maximum_health
	return {"ok": true, "health": health}

func fraction() -> float:
	if not is_finite(maximum) or maximum <= 0.0:
		return 0.0
	return clampf(current / maximum, 0.0, 1.0)

func is_alive() -> bool:
	return current > 0.0

func is_dead() -> bool:
	return current <= 0.0

## Changes maximum health without silently healing on equipment changes.
func reconcile_maximum(new_maximum: float) -> bool:
	if not is_finite(new_maximum) or new_maximum <= 0.0:
		return false
	maximum = new_maximum
	current = 0.0 if current <= 0.0 or not is_finite(current) else minf(current, maximum)
	return true

func restore_full() -> void:
	if is_finite(maximum) and maximum > 0.0:
		current = maximum

func apply_damage(amount: float) -> Dictionary:
	if not is_finite(amount) or amount < 0.0:
		return _outcome(STATUS_INVALID_AMOUNT, 0.0, false)
	if is_dead():
		current = 0.0
		return _outcome(STATUS_ALREADY_DEAD, 0.0, false)
	if amount == 0.0:
		return _outcome(STATUS_ZERO_DAMAGE, 0.0, false)
	var previous: float = current
	var next_health: float = maxf(previous - amount, 0.0)
	current = next_health if is_finite(next_health) else 0.0
	var became_dead: bool = current <= 0.0
	if became_dead:
		current = 0.0
	return _outcome(STATUS_APPLIED, maxf(previous - current, 0.0), became_dead)

func _outcome(status: StringName, applied_amount: float, became_dead: bool) -> Dictionary:
	return {
		"status": status,
		"applied_amount": applied_amount,
		"remaining_health": current,
		"became_dead": became_dead,
	}
