class_name ModifierDefinition
extends ContentDefinition

## Authored item modifier definition. Numeric bounds are validated before catalog publication.

enum Stat { FLAT_STRIKE_DAMAGE, PERCENT_STRIKE_DAMAGE, MAX_HEALTH_BONUS, MOVEMENT_SPEED_PERCENT, ACTION_SPEED_PERCENT }

const STAT_KEYS: PackedStringArray = ["flat_strike_damage", "percent_strike_damage", "max_health_bonus", "movement_speed_percent", "action_speed_percent"]

static func is_valid_stat_key(value: String) -> bool:
	return STAT_KEYS.has(value)

@export var stat: Stat = Stat.FLAT_STRIKE_DAMAGE
@export var minimum_value: float = 0.0
@export var maximum_value: float = 0.0
@export_range(1, 100000, 1) var weight: int = 1
@export var allowed_categories: Array[String] = ["weapon", "armor", "trinket"]

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not is_finite(minimum_value) or not is_finite(maximum_value) or minimum_value > maximum_value:
		issues.append("invalid_modifier_value_bounds:%s" % content_id)
	if weight < 1: issues.append("modifier_weight_must_be_positive:%s" % content_id)
	if stat == Stat.FLAT_STRIKE_DAMAGE or stat == Stat.MAX_HEALTH_BONUS:
		if minimum_value < 0.0 or maximum_value > 10000.0: issues.append("flat_modifier_bounds_out_of_range:%s" % content_id)
	else:
		if minimum_value < -0.75 or maximum_value > 5.0: issues.append("percentage_modifier_bounds_out_of_range:%s" % content_id)
	if allowed_categories.is_empty():
		issues.append("modifier_has_no_allowed_categories:%s" % content_id)
	var seen: Dictionary = {}
	for category: String in allowed_categories:
		if not ["weapon", "armor", "trinket"].has(category):
			issues.append("invalid_modifier_category:%s:%s" % [content_id, category])
		if seen.has(category):
			issues.append("duplicate_modifier_category:%s:%s" % [content_id, category])
		seen[category] = true
	return issues
