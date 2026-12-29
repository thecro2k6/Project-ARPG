class_name CharacterProgression
extends RefCounted

## Pure character XP, level, core attribute and passive allocation aggregate.

enum Attribute { MIGHT, VITALITY, AGILITY }

const MAX_LEVEL: int = 10
const ATTRIBUTE_POINTS_PER_LEVEL: int = 2
const PASSIVE_POINTS_PER_LEVEL: int = 1
const MAX_XP_AWARD: int = 1000000
const ATTRIBUTE_BASE: int = 5
const ATTRIBUTE_MAX: int = 50

var level: int = 1
var xp: int = 0
var might: int = ATTRIBUTE_BASE
var vitality: int = ATTRIBUTE_BASE
var agility: int = ATTRIBUTE_BASE
var available_attribute_points: int = 0
var allocated_passive_ids: PackedStringArray = []
var available_passive_points: int = 0

func xp_required_for_next_level() -> int:
	return 100 * level if level >= 1 and level < MAX_LEVEL else 0

func xp_fraction() -> float:
	var threshold: int = xp_required_for_next_level()
	return 1.0 if threshold <= 0 else clampf(float(xp) / float(threshold), 0.0, 1.0)

func attribute_value(attribute: Attribute) -> int:
	match attribute:
		Attribute.MIGHT: return might
		Attribute.VITALITY: return vitality
		Attribute.AGILITY: return agility
	return ATTRIBUTE_BASE

func award_xp(amount: int) -> Dictionary:
	if amount < 1 or amount > MAX_XP_AWARD: return {"ok": false, "error": "invalid_xp_award"}
	var previous_level: int = level
	if level >= MAX_LEVEL:
		level = MAX_LEVEL
		xp = 0
		return {"ok": true, "awarded_xp": amount, "previous_level": previous_level, "new_level": level, "levels_gained": 0, "current_xp": 0, "next_level_xp": 0, "clamped_at_max": true}
	xp += amount
	var levels_gained: int = 0
	var clamped_at_max: bool = false
	while level < MAX_LEVEL:
		var threshold: int = 100 * level
		if xp < threshold: break
		xp -= threshold
		level += 1
		levels_gained += 1
		available_attribute_points += ATTRIBUTE_POINTS_PER_LEVEL
		available_passive_points += PASSIVE_POINTS_PER_LEVEL
		if level >= MAX_LEVEL:
			xp = 0
			clamped_at_max = true
			break
	return {"ok": true, "awarded_xp": amount, "previous_level": previous_level, "new_level": level, "levels_gained": levels_gained, "current_xp": xp, "next_level_xp": xp_required_for_next_level(), "clamped_at_max": clamped_at_max}

func allocate_attribute(attribute: Attribute) -> Dictionary:
	if available_attribute_points <= 0: return {"ok": false, "error": "no_attribute_points_available"}
	var current: int = attribute_value(attribute)
	if current >= ATTRIBUTE_MAX: return {"ok": false, "error": "attribute_at_maximum"}
	_set_attribute(attribute, current + 1)
	available_attribute_points -= 1
	return {"ok": true, "attribute": attribute, "value": current + 1}

func refund_attribute(attribute: Attribute) -> Dictionary:
	var current: int = attribute_value(attribute)
	if current <= ATTRIBUTE_BASE: return {"ok": false, "error": "attribute_at_base_minimum"}
	_set_attribute(attribute, current - 1)
	available_attribute_points += 1
	return {"ok": true, "attribute": attribute, "value": current - 1}

func can_allocate_passive(passive_id: String, catalog: PassiveCatalog) -> Dictionary:
	var definition: PassiveDefinitionResource = catalog.get_definition(passive_id) if catalog != null else null
	if definition == null: return {"ok": false, "error": "unknown_passive"}
	if allocated_passive_ids.has(passive_id): return {"ok": false, "error": "passive_already_allocated"}
	for prerequisite: String in definition.prerequisite_ids:
		if not allocated_passive_ids.has(prerequisite): return {"ok": false, "error": "passive_prerequisite_not_met", "prerequisite": prerequisite}
	if available_passive_points < definition.point_cost: return {"ok": false, "error": "insufficient_passive_points", "needed": definition.point_cost}
	return {"ok": true}

func allocate_passive(passive_id: String, catalog: PassiveCatalog) -> Dictionary:
	var can_allocate: Dictionary = can_allocate_passive(passive_id, catalog)
	if not bool(can_allocate.get("ok", false)): return can_allocate
	var definition: PassiveDefinitionResource = catalog.get_definition(passive_id)
	available_passive_points -= definition.point_cost
	allocated_passive_ids.append(passive_id)
	allocated_passive_ids.sort()
	return {"ok": true}

func can_refund_passive(passive_id: String, catalog: PassiveCatalog) -> Dictionary:
	var definition: PassiveDefinitionResource = catalog.get_definition(passive_id) if catalog != null else null
	if definition == null: return {"ok": false, "error": "unknown_passive"}
	if not allocated_passive_ids.has(passive_id): return {"ok": false, "error": "passive_not_allocated"}
	for dependent: String in catalog.dependents_of(passive_id):
		if allocated_passive_ids.has(dependent): return {"ok": false, "error": "dependent_passive_allocated", "dependent": dependent}
	return {"ok": true}

func refund_passive(passive_id: String, catalog: PassiveCatalog) -> Dictionary:
	var can_refund: Dictionary = can_refund_passive(passive_id, catalog)
	if not bool(can_refund.get("ok", false)): return can_refund
	var definition: PassiveDefinitionResource = catalog.get_definition(passive_id)
	allocated_passive_ids.remove_at(allocated_passive_ids.find(passive_id))
	available_passive_points += definition.point_cost
	return {"ok": true}

func respec_all() -> void:
	might = ATTRIBUTE_BASE
	vitality = ATTRIBUTE_BASE
	agility = ATTRIBUTE_BASE
	allocated_passive_ids.clear()
	available_attribute_points = (level - 1) * ATTRIBUTE_POINTS_PER_LEVEL
	available_passive_points = (level - 1) * PASSIVE_POINTS_PER_LEVEL

func stat_modifiers(catalog: PassiveCatalog) -> Dictionary:
	var might_points: float = float(might - ATTRIBUTE_BASE)
	var vitality_points: float = float(vitality - ATTRIBUTE_BASE)
	var agility_points: float = float(agility - ATTRIBUTE_BASE)
	var result: Dictionary = {
		"flat_strike_damage": might_points * 1.5,
		"percent_strike_damage": might_points * 0.03,
		"max_health_bonus": vitality_points * 8.0,
		"movement_speed_percent": agility_points * 0.015,
		"action_speed_percent": agility_points * 0.02,
	}
	if catalog != null:
		var passive_modifiers: Dictionary = catalog.aggregate_modifiers(allocated_passive_ids)
		for stat: String in passive_modifiers:
			result[stat] = float(result.get(stat, 0.0)) + float(passive_modifiers[stat])
	return result

func validate(catalog: PassiveCatalog) -> PackedStringArray:
	var issues: PackedStringArray = []
	if level < 1 or level > MAX_LEVEL: issues.append("progression_level_out_of_range")
	if xp < 0 or (level < MAX_LEVEL and xp >= xp_required_for_next_level()) or (level == MAX_LEVEL and xp != 0): issues.append("progression_xp_inconsistent_with_level")
	for pair: Array in [["might", might], ["vitality", vitality], ["agility", agility]]:
		if int(pair[1]) < ATTRIBUTE_BASE or int(pair[1]) > ATTRIBUTE_MAX: issues.append("progression_%s_out_of_range" % pair[0])
	var spent_attributes: int = might + vitality + agility - ATTRIBUTE_BASE * 3
	if spent_attributes + available_attribute_points != (level - 1) * ATTRIBUTE_POINTS_PER_LEVEL: issues.append("attribute_point_conservation_mismatch")
	if available_attribute_points < 0 or available_passive_points < 0: issues.append("negative_progression_points")
	var seen: Dictionary = {}
	var sorted_passive_ids: PackedStringArray = allocated_passive_ids.duplicate()
	sorted_passive_ids.sort()
	if sorted_passive_ids != allocated_passive_ids: issues.append("allocated_passive_ids_not_canonical_sorted")
	var spent_passives: int = 0
	for passive_id: String in allocated_passive_ids:
		if seen.has(passive_id): issues.append("duplicate_allocated_passive:%s" % passive_id)
		seen[passive_id] = true
		var definition: PassiveDefinitionResource = catalog.get_definition(passive_id) if catalog != null else null
		if definition == null:
			issues.append("unknown_allocated_passive:%s" % passive_id)
			continue
		spent_passives += definition.point_cost
		for prerequisite: String in definition.prerequisite_ids:
			if not allocated_passive_ids.has(prerequisite): issues.append("allocated_passive_prerequisite_missing:%s:%s" % [passive_id, prerequisite])
	if spent_passives + available_passive_points != (level - 1) * PASSIVE_POINTS_PER_LEVEL: issues.append("passive_point_conservation_mismatch")
	issues.sort()
	return issues

func to_saved_state() -> SaveGameState.SavedProgression:
	var saved: SaveGameState.SavedProgression = SaveGameState.SavedProgression.new()
	saved.level = level
	saved.xp_u64 = Unsigned64Codec.encode(xp)
	saved.might = might
	saved.vitality = vitality
	saved.agility = agility
	saved.available_attribute_points = available_attribute_points
	saved.allocated_passive_ids = allocated_passive_ids.duplicate()
	saved.available_passive_points = available_passive_points
	return saved

static func from_saved_state(saved: SaveGameState.SavedProgression, catalog: PassiveCatalog) -> Dictionary:
	if saved == null: return {"ok": false, "error": "saved_progression_missing"}
	var saved_issues: PackedStringArray = saved.validate()
	if not saved_issues.is_empty(): return {"ok": false, "error": "saved_progression_invalid", "issues": saved_issues}
	var decoded: Dictionary = Unsigned64Codec.decode(saved.xp_u64)
	if not bool(decoded.get("ok", false)): return {"ok": false, "error": "saved_xp_invalid"}
	var progression: CharacterProgression = CharacterProgression.new()
	progression.level = saved.level
	progression.xp = int(decoded["value"])
	progression.might = saved.might
	progression.vitality = saved.vitality
	progression.agility = saved.agility
	progression.available_attribute_points = saved.available_attribute_points
	progression.allocated_passive_ids = saved.allocated_passive_ids.duplicate()
	progression.available_passive_points = saved.available_passive_points
	var issues: PackedStringArray = progression.validate(catalog)
	if not issues.is_empty(): return {"ok": false, "error": "progression_invariants_invalid", "issues": issues}
	return {"ok": true, "progression": progression}

func _set_attribute(attribute: Attribute, value: int) -> void:
	match attribute:
		Attribute.MIGHT: might = value
		Attribute.VITALITY: vitality = value
		Attribute.AGILITY: agility = value
