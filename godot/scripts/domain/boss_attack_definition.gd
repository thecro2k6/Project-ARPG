class_name BossAttackDefinitionResource
extends ContentDefinition

## Authored boss attack geometry and timing. Geometry is resolved by gameplay systems.

enum Shape { CIRCLE, MELEE_SECTOR, MELEE_CAPSULE }
@export var phases: Array[String] = ["phase_one"]
@export var shape: Shape = Shape.CIRCLE
@export var range: float = 1.0
@export var radius: float = 1.0
@export var half_angle_radians: float = 0.5
@export var half_width: float = 0.5
@export var damage: float = 1.0
@export var windup_seconds: float = 0.1
@export var active_seconds: float = 0.1
@export var recovery_seconds: float = 0.0
@export var cooldown_seconds: float = 0.0

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if phases.is_empty(): issues.append("boss_attack_requires_phase:%s" % content_id)
	var seen: Dictionary = {}
	for phase: String in phases:
		if not ["phase_one", "phase_two", "phase_three"].has(phase): issues.append("invalid_boss_attack_phase:%s:%s" % [content_id, phase])
		if seen.has(phase): issues.append("duplicate_boss_attack_phase:%s:%s" % [content_id, phase])
		seen[phase] = true
	if not is_finite(damage) or damage < 0.0: issues.append("invalid_boss_attack_damage:%s" % content_id)
	for pair: Array in [["windup", windup_seconds, true], ["active", active_seconds, true], ["recovery", recovery_seconds, false], ["cooldown", cooldown_seconds, false]]:
		var value: float = float(pair[1])
		if not is_finite(value) or (value <= 0.0 if bool(pair[2]) else value < 0.0): issues.append("invalid_boss_attack_%s:%s" % [pair[0], content_id])
	match shape:
		Shape.CIRCLE:
			if not is_finite(radius) or radius <= 0.0: issues.append("invalid_boss_attack_radius:%s" % content_id)
		Shape.MELEE_SECTOR:
			if not is_finite(range) or range <= 0.0 or not is_finite(half_angle_radians) or half_angle_radians <= 0.0 or half_angle_radians > PI: issues.append("invalid_boss_attack_sector:%s" % content_id)
		Shape.MELEE_CAPSULE:
			if not is_finite(range) or range <= 0.0 or not is_finite(half_width) or half_width <= 0.0: issues.append("invalid_boss_attack_capsule:%s" % content_id)
	return issues
