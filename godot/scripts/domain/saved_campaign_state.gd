class_name SavedCampaignState
extends RefCounted

## Typed, versioned campaign-progress DTO nested inside SaveGameState.
const CONTENT_ID_SCRIPT = preload("res://scripts/domain/content_id.gd")

var current_zone_id: String = "zone.starting_zone"
var active_checkpoint_id: String = ""
var visited_zone_ids: PackedStringArray = ["zone.starting_zone"]
var active_objective_ids: PackedStringArray = []
var completed_objective_ids: PackedStringArray = []
var cleared_encounter_ids: PackedStringArray = []
var consumed_reward_ids: PackedStringArray = []
var reached_location_ids: PackedStringArray = []
var boss_cleared_ids: PackedStringArray = []

func validate() -> PackedStringArray:
	var issues: Array[String] = []
	if not bool(CONTENT_ID_SCRIPT.parse_for_namespace(current_zone_id, "zone").get("ok", false)): issues.append("invalid_campaign_current_zone")
	_validate_ids(visited_zone_ids, "zone", "visited_zone_ids", issues)
	_validate_ids(active_objective_ids, "obj", "active_objective_ids", issues)
	_validate_ids(completed_objective_ids, "obj", "completed_objective_ids", issues)
	_validate_ids(cleared_encounter_ids, "enc", "cleared_encounter_ids", issues)
	_validate_ids(consumed_reward_ids, "rew", "consumed_reward_ids", issues)
	_validate_ids(reached_location_ids, "loc", "reached_location_ids", issues)
	_validate_ids(boss_cleared_ids, "boss", "boss_cleared_ids", issues)
	if not visited_zone_ids.has(current_zone_id): issues.append("current_zone_not_visited")
	if not active_checkpoint_id.is_empty() and not bool(CONTENT_ID_SCRIPT.parse_for_namespace(active_checkpoint_id, "chk").get("ok", false)): issues.append("invalid_campaign_checkpoint_id")
	for objective_id: String in active_objective_ids:
		if completed_objective_ids.has(objective_id): issues.append("objective_cannot_be_active_and_completed:%s" % objective_id)
	issues.sort()
	return PackedStringArray(issues)

func to_dictionary() -> Dictionary:
	return {"current_zone_id": current_zone_id, "active_checkpoint_id": active_checkpoint_id, "visited_zone_ids": _sorted(visited_zone_ids), "active_objective_ids": _sorted(active_objective_ids), "completed_objective_ids": _sorted(completed_objective_ids), "cleared_encounter_ids": _sorted(cleared_encounter_ids), "consumed_reward_ids": _sorted(consumed_reward_ids), "reached_location_ids": _sorted(reached_location_ids), "boss_cleared_ids": _sorted(boss_cleared_ids)}

static func from_dictionary(data: Dictionary) -> SavedCampaignState:
	var result := SavedCampaignState.new()
	result.current_zone_id = str(data.get("current_zone_id", ""))
	result.active_checkpoint_id = str(data.get("active_checkpoint_id", ""))
	for pair: Array in [["visited_zone_ids", "visited_zone_ids"], ["active_objective_ids", "active_objective_ids"], ["completed_objective_ids", "completed_objective_ids"], ["cleared_encounter_ids", "cleared_encounter_ids"], ["consumed_reward_ids", "consumed_reward_ids"], ["reached_location_ids", "reached_location_ids"], ["boss_cleared_ids", "boss_cleared_ids"]]:
		var values: Variant = data.get(str(pair[0]), [])
		if values is Array: result.set(str(pair[1]), PackedStringArray(values))
	return result

static func validate_shape(data: Dictionary) -> PackedStringArray:
	var required: Array[String] = ["current_zone_id", "active_checkpoint_id", "visited_zone_ids", "active_objective_ids", "completed_objective_ids", "cleared_encounter_ids", "consumed_reward_ids"]
	var allowed: Array[String] = required.duplicate()
	allowed.append("reached_location_ids")
	allowed.append("boss_cleared_ids")
	var issues: Array[String] = []
	for key: String in required:
		if not data.has(key): issues.append("campaign_missing_field:%s" % key)
	for key: Variant in data.keys():
		if not allowed.has(str(key)): issues.append("campaign_unknown_field:%s" % str(key))
	for key: String in ["current_zone_id", "active_checkpoint_id"]:
		if not data.get(key, null) is String: issues.append("campaign_%s_must_be_string" % key)
	for key: String in ["visited_zone_ids", "active_objective_ids", "completed_objective_ids", "cleared_encounter_ids", "consumed_reward_ids", "reached_location_ids", "boss_cleared_ids"]:
		if key in ["reached_location_ids", "boss_cleared_ids"] and not data.has(key): continue
		if not data.get(key, null) is Array: issues.append("campaign_%s_must_be_array" % key)
		else:
			for index: int in range(data[key].size()):
				if not data[key][index] is String: issues.append("campaign_%s_entry_%d_must_be_string" % [key, index])
	issues.sort()
	return PackedStringArray(issues)

func _validate_ids(values: PackedStringArray, namespace_key: String, label: String, issues: Array[String]) -> void:
	var seen: Dictionary = {}
	for value: String in values:
		if not bool(CONTENT_ID_SCRIPT.parse_for_namespace(value, namespace_key).get("ok", false)): issues.append("invalid_%s:%s" % [label, value])
		if seen.has(value): issues.append("duplicate_%s:%s" % [label, value])
		seen[value] = true

func _sorted(values: PackedStringArray) -> Array[String]:
	var result: Array[String] = []
	for value: String in values: result.append(value)
	result.sort()
	return result
