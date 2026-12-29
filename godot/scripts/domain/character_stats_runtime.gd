class_name CharacterStatsRuntime
extends RefCounted

## Single stat aggregation path: base + progression + external effects + equipped item modifiers.

const STAT_KEYS: PackedStringArray = ["flat_strike_damage", "percent_strike_damage", "max_health_bonus", "movement_speed_percent", "action_speed_percent"]

static func aggregate(progression_modifiers: Dictionary, external_modifiers: Dictionary, equipment: EquipmentState, item_catalog: ItemCatalog, base: Dictionary = {}) -> Dictionary:
	var totals: Dictionary = {}
	for stat: String in STAT_KEYS:
		totals[stat] = _finite(float(base.get(stat, 0.0))) + _finite(float(progression_modifiers.get(stat, 0.0))) + _finite(float(external_modifiers.get(stat, 0.0)))
	if equipment != null and item_catalog != null:
		for slot: String in EquipmentState.SLOT_KEYS:
			var item: ItemInstance = equipment.get_item(slot)
			if item == null: continue
			for modifier: Dictionary in item_catalog.combined_modifiers(item):
				var stat_index: int = int(modifier.get("stat", -1))
				if stat_index < 0 or stat_index >= STAT_KEYS.size(): continue
				var stat_key: String = STAT_KEYS[stat_index]
				var value: float = float(modifier.get("value", 0.0))
				if is_finite(value): totals[stat_key] += value
	var base_health: float = float(base.get("base_max_health", 100.0))
	var base_move: float = float(base.get("base_movement_speed_multiplier", 1.0))
	var base_action: float = float(base.get("base_action_speed_multiplier", 1.0))
	return {
		"max_health": clampf((base_health if is_finite(base_health) else 100.0) + totals["max_health_bonus"], 1.0, 100000.0),
		"flat_strike_damage": maxf(totals["flat_strike_damage"], 0.0),
		"damage_multiplier": clampf(1.0 + totals["percent_strike_damage"], 0.1, 10.0),
		"movement_speed_multiplier": clampf((base_move if is_finite(base_move) else 1.0) + totals["movement_speed_percent"], 0.1, 5.0),
		"action_speed_multiplier": clampf((base_action if is_finite(base_action) else 1.0) + totals["action_speed_percent"], 0.1, 10.0),
		"modifiers": totals,
	}

static func compute_effective_skill_damage(base_damage: float, stats: Dictionary) -> float:
	if not is_finite(base_damage) or base_damage <= 0.0: return 0.0
	var flat: float = maxf(float(stats.get("flat_strike_damage", 0.0)), 0.0)
	var multiplier: float = clampf(float(stats.get("damage_multiplier", 1.0)), 0.1, 10.0)
	return maxf((base_damage + flat) * multiplier, 0.0)

static func _finite(value: float) -> float:
	return value if is_finite(value) else 0.0
