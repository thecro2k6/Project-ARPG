class_name SkillDefinitionResource
extends ContentDefinition

## Authored combat/action definition. Action phases and cancellation are executed by ActionRuntime.

enum Targeting { DIRECTIONAL, GROUND_TARGETED, AREA_RADIUS, OPTIONAL_ENTITY }
enum Shape { CIRCLE, MELEE_SECTOR, MELEE_CAPSULE }
enum MovementPolicy { FULLY_MOBILE, MOVEMENT_REDUCED, STATIONARY_COMMITTED, MOVEMENT_PRODUCING }
@export var targeting: Targeting = Targeting.DIRECTIONAL
@export var shape: Shape = Shape.MELEE_SECTOR
@export var shape_range: float = 2.1
@export var shape_secondary: float = deg_to_rad(55.0)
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
@export var evade_grants_invulnerability: bool = false
@export var windup_movement: MovementPolicy = MovementPolicy.STATIONARY_COMMITTED
@export var active_movement: MovementPolicy = MovementPolicy.STATIONARY_COMMITTED
@export var recovery_movement: MovementPolicy = MovementPolicy.MOVEMENT_REDUCED
@export_range(0.0, 1.0) var windup_speed_multiplier: float = 1.0
@export_range(0.0, 1.0) var active_speed_multiplier: float = 1.0
@export_range(0.0, 1.0) var recovery_speed_multiplier: float = 0.55
@export var cooldown_starts_on_begin: bool = false
@export var move_cancels_windup: bool = false
@export var move_cancels_active: bool = false
@export var move_cancels_recovery: bool = true
@export var evade_cancels_windup: bool = true
@export var evade_cancels_active: bool = false
@export var evade_cancels_recovery: bool = true
@export var skill_cancels_windup: bool = false
@export var skill_cancels_active: bool = false
@export var skill_cancels_recovery: bool = true
@export var damage_cancels_windup: bool = false

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not bool(ContentId.parse_for_namespace(content_id, "skill").get("ok", false)): issues.append("invalid_skill_content_id:%s" % content_id)
	for pair: Array in [["damage", damage, 0.0], ["max_cast_range", max_cast_range, 0.0], ["resource_cost", resource_cost, 0.0], ["windup_seconds", windup_seconds, 0.0], ["active_seconds", active_seconds, 0.0], ["recovery_seconds", recovery_seconds, 0.0], ["cooldown_seconds", cooldown_seconds, 0.0], ["evade_distance", evade_distance, 0.0]]:
		if not is_finite(float(pair[1])) or float(pair[1]) < float(pair[2]): issues.append("invalid_skill_%s:%s" % [pair[0], content_id])
	if active_seconds <= 0.0: issues.append("skill_active_window_must_be_positive:%s" % content_id)
	if targeting == Targeting.GROUND_TARGETED and max_cast_range <= 0.0: issues.append("ground_skill_requires_positive_range:%s" % content_id)
	if not CombatTargeting.validate_shape(shape, shape_range, shape_secondary): issues.append("invalid_skill_shape:%s" % content_id)
	for pair: Array in [["windup", windup_speed_multiplier], ["active", active_speed_multiplier], ["recovery", recovery_speed_multiplier]]:
		if not is_finite(float(pair[1])) or float(pair[1]) < 0.0 or float(pair[1]) > 1.0: issues.append("invalid_skill_%s_speed_multiplier:%s" % [pair[0], content_id])
	if windup_movement == MovementPolicy.MOVEMENT_PRODUCING or recovery_movement == MovementPolicy.MOVEMENT_PRODUCING: issues.append("movement_producing_only_allowed_during_active:%s" % content_id)
	if produces_evade_movement != (active_movement == MovementPolicy.MOVEMENT_PRODUCING): issues.append("skill_evade_movement_policy_mismatch:%s" % content_id)
	if produces_evade_movement and evade_distance <= 0.0: issues.append("evade_skill_requires_positive_distance:%s" % content_id)
	if not produces_evade_movement and damage <= 0.0: issues.append("offensive_skill_requires_positive_damage:%s" % content_id)
	return issues
