class_name StatModifierResource
extends Resource

## Base implicit stat modifier authored directly on an item definition.

enum Stat { FLAT_STRIKE_DAMAGE, PERCENT_STRIKE_DAMAGE, MAX_HEALTH_BONUS, MOVEMENT_SPEED_PERCENT, ACTION_SPEED_PERCENT }

@export var stat: Stat = Stat.FLAT_STRIKE_DAMAGE
@export var value: float = 0.0

func validate() -> PackedStringArray:
	var issues: PackedStringArray = []
	if not is_finite(value):
		issues.append("stat_modifier_value_not_finite")
	elif stat == Stat.FLAT_STRIKE_DAMAGE or stat == Stat.MAX_HEALTH_BONUS:
		if value < 0.0 or value > 10000.0: issues.append("flat_stat_modifier_out_of_range")
	else:
		if value < -0.75 or value > 5.0: issues.append("percentage_stat_modifier_out_of_range")
	return issues
