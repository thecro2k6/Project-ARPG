class_name SkillDefinitionResource
extends ContentDefinition

## Authored combat/action definition. Runtime lifecycle behavior is implemented in gameplay systems.

enum Targeting { DIRECTIONAL, GROUND_TARGETED, AREA_RADIUS, OPTIONAL_ENTITY }
@export var targeting: Targeting = Targeting.DIRECTIONAL
@export var damage: float = 1.0
@export var max_cast_range: float = 2.0
@export var resource_cost: float = 0.0
@export var windup_seconds: float = 0.1
@export var active_seconds: float = 0.1
@export var recovery_seconds: float = 0.2
@export var cooldown_seconds: float = 0.0
@export var scales_with_action_speed: bool = true
@export var produces_evade_movement: bool = false
@export var evade_distance: float = 0.0

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	for pair: Array in [["damage", damage, 0.0], ["max_cast_range", max_cast_range, 0.0], ["resource_cost", resource_cost, 0.0], ["windup_seconds", windup_seconds, 0.0], ["active_seconds", active_seconds, 0.0], ["recovery_seconds", recovery_seconds, 0.0], ["cooldown_seconds", cooldown_seconds, 0.0], ["evade_distance", evade_distance, 0.0]]:
		if not is_finite(float(pair[1])) or float(pair[1]) < float(pair[2]): issues.append("invalid_skill_%s:%s" % [pair[0], content_id])
	if active_seconds <= 0.0: issues.append("skill_active_window_must_be_positive:%s" % content_id)
	if targeting == Targeting.GROUND_TARGETED and max_cast_range <= 0.0: issues.append("ground_skill_requires_positive_range:%s" % content_id)
	if produces_evade_movement and evade_distance <= 0.0: issues.append("evade_skill_requires_positive_distance:%s" % content_id)
	if not produces_evade_movement and damage <= 0.0: issues.append("offensive_skill_requires_positive_damage:%s" % content_id)
	return issues
