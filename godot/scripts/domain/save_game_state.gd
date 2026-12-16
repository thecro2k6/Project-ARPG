class_name SaveGameState
extends RefCounted

## Godot-native typed gameplay save payload. This is a new save lineage; Rust RON is not imported.
## All u64 bit patterns are canonical 16-character lowercase hexadecimal strings.

const U64 = preload("res://scripts/domain/unsigned_64_codec.gd")
const CONTENT_ID = preload("res://scripts/domain/content_id.gd")
const PAYLOAD_VERSION: int = 1
const INVENTORY_CAPACITY: int = 20
const ATTRIBUTE_BASE: int = 5
const ATTRIBUTE_MAX: int = 50
const MAX_LEVEL: int = 10

class SavedModifier extends RefCounted:
	var modifier_id: String = ""
	var value: float = 0.0
	func validate() -> PackedStringArray:
		var issues: PackedStringArray = []
		if not bool(CONTENT_ID.parse_for_namespace(modifier_id, "mod").get("ok", false)):
			issues.append("invalid_modifier_id:%s" % modifier_id)
		if not is_finite(value):
			issues.append("modifier_value_not_finite:%s" % modifier_id)
		return issues
	func to_dictionary() -> Dictionary:
		return {"modifier_id": modifier_id, "value": value}
	static func from_dictionary(data: Dictionary) -> SavedModifier:
		var result := SavedModifier.new()
		result.modifier_id = str(data.get("modifier_id", ""))
		result.value = float(data.get("value", NAN))
		return result

class SavedItem extends RefCounted:
	var instance_id_u64: String = "0000000000000001"
	var definition_id: String = ""
	var rarity: String = "Normal"
	var quantity: int = 1
	var modifiers: Array[SavedModifier] = []
	func validate() -> PackedStringArray:
		var issues: PackedStringArray = []
		if not bool(U64.decode(instance_id_u64).get("ok", false)) or instance_id_u64 == "0000000000000000":
			issues.append("invalid_item_instance_id")
		if not bool(CONTENT_ID.parse_for_namespace(definition_id, "item").get("ok", false)):
			issues.append("invalid_item_definition_id:%s" % definition_id)
		if not ["Normal", "Magic", "Rare"].has(rarity):
			issues.append("invalid_item_rarity:%s" % rarity)
		if quantity < 1:
			issues.append("invalid_item_quantity:%s" % definition_id)
		var expected_modifiers: int = {"Normal": 0, "Magic": 1, "Rare": 2}.get(rarity, -1)
		if modifiers.size() != expected_modifiers:
			issues.append("item_modifier_count_mismatch:%s" % definition_id)
		var seen: Dictionary = {}
		for modifier: SavedModifier in modifiers:
			for issue: String in modifier.validate():
				issues.append(issue)
			if seen.has(modifier.modifier_id):
				issues.append("duplicate_item_modifier:%s" % modifier.modifier_id)
			seen[modifier.modifier_id] = true
		return issues
	func to_dictionary() -> Dictionary:
		var encoded_modifiers: Array[Dictionary] = []
		for modifier: SavedModifier in modifiers:
			encoded_modifiers.append(modifier.to_dictionary())
		return {"instance_id_u64": instance_id_u64, "definition_id": definition_id, "rarity": rarity, "quantity": quantity, "modifiers": encoded_modifiers}
	static func from_dictionary(data: Dictionary) -> SavedItem:
		var result := SavedItem.new()
		result.instance_id_u64 = str(data.get("instance_id_u64", ""))
		result.definition_id = str(data.get("definition_id", ""))
		result.rarity = str(data.get("rarity", ""))
		result.quantity = int(data.get("quantity", 0))
		var modifier_values: Variant = data.get("modifiers", [])
		if modifier_values is Array:
			for entry: Variant in modifier_values:
				if entry is Dictionary:
					result.modifiers.append(SavedModifier.from_dictionary(entry))
		return result

class SavedProgression extends RefCounted:
	var level: int = 1
	var xp_u64: String = "0000000000000000"
	var might: int = ATTRIBUTE_BASE
	var vitality: int = ATTRIBUTE_BASE
	var agility: int = ATTRIBUTE_BASE
	var available_attribute_points: int = 0
	var allocated_passive_ids: PackedStringArray = []
	var available_passive_points: int = 0
	func validate() -> PackedStringArray:
		var issues: PackedStringArray = []
		if level < 1 or level > MAX_LEVEL: issues.append("progression_level_out_of_range")
		if not bool(U64.decode(xp_u64).get("ok", false)): issues.append("invalid_progression_xp_u64")
		for pair: Array in [["might", might], ["vitality", vitality], ["agility", agility]]:
			if int(pair[1]) < ATTRIBUTE_BASE or int(pair[1]) > ATTRIBUTE_MAX: issues.append("progression_%s_out_of_range" % pair[0])
		if available_attribute_points < 0 or available_passive_points < 0: issues.append("negative_progression_points")
		var seen: Dictionary = {}
		for passive_id: String in allocated_passive_ids:
			if not bool(CONTENT_ID.parse_for_namespace(passive_id, "passive").get("ok", false)): issues.append("invalid_passive_id:%s" % passive_id)
			if seen.has(passive_id): issues.append("duplicate_allocated_passive:%s" % passive_id)
			seen[passive_id] = true
		return issues
	func to_dictionary() -> Dictionary:
		var ids: Array[String] = []
		for id: String in allocated_passive_ids: ids.append(id)
		ids.sort()
		return {"level": level, "xp_u64": xp_u64, "attributes": {"might": might, "vitality": vitality, "agility": agility}, "available_attribute_points": available_attribute_points, "allocated_passive_ids": ids, "available_passive_points": available_passive_points}
	static func from_dictionary(data: Dictionary) -> SavedProgression:
		var result := SavedProgression.new()
		result.level = int(data.get("level", 0)); result.xp_u64 = str(data.get("xp_u64", ""))
		var attributes: Dictionary = data.get("attributes", {})
		result.might = int(attributes.get("might", 0)); result.vitality = int(attributes.get("vitality", 0)); result.agility = int(attributes.get("agility", 0))
		result.available_attribute_points = int(data.get("available_attribute_points", -1))
		var passive_values: Variant = data.get("allocated_passive_ids", [])
		if passive_values is Array: result.allocated_passive_ids = PackedStringArray(passive_values)
		result.available_passive_points = int(data.get("available_passive_points", -1))
		return result

var next_item_instance_id_u64: String = "0000000000000001"
var inventory_slots: Array[Dictionary] = []
var equipment: Dictionary = {"weapon": null, "armor": null, "trinket": null}
var progression: SavedProgression = SavedProgression.new()
var paid_enemy_xp_ids: PackedStringArray = []
var campaign: Dictionary = {"current_zone_id": "zone.starting_zone", "active_checkpoint_id": "", "visited_zone_ids": ["zone.starting_zone"], "active_objective_ids": [], "completed_objective_ids": [], "cleared_encounter_ids": [], "consumed_reward_ids": []}
var player_current_health: float = 100.0
var player_position: Vector2 = Vector2.ZERO
var crafting_sequence_u64: String = "0000000000000001"
var replay: Dictionary = {"next_run_id_u64": "0000000000000001", "completed_runs_u64": "0000000000000000", "active_run": null, "last_run": null, "rewarded_run_ids_u64": []}

func validate() -> PackedStringArray:
	var issues: Array[String] = []
	if not _valid_nonzero_u64(next_item_instance_id_u64): issues.append("invalid_next_item_instance_id_u64")
	if not _valid_nonzero_u64(crafting_sequence_u64): issues.append("invalid_crafting_sequence_u64")
	if inventory_slots.size() > INVENTORY_CAPACITY: issues.append("inventory_capacity_exceeded")
	var used_slots: Dictionary = {}
	var instance_ids: Dictionary = {}
	for entry: Dictionary in inventory_slots:
		var slot: int = int(entry.get("slot", -1))
		if slot < 0 or slot >= INVENTORY_CAPACITY: issues.append("inventory_slot_out_of_range:%d" % slot)
		if used_slots.has(slot): issues.append("duplicate_inventory_slot:%d" % slot)
		used_slots[slot] = true
		var item_data: Variant = entry.get("item", null)
		if not item_data is Dictionary:
			issues.append("inventory_slot_item_must_be_object")
			continue
		var item: SavedItem = SavedItem.from_dictionary(item_data)
		for issue: String in item.validate(): issues.append("inventory:%s" % issue)
		if instance_ids.has(item.instance_id_u64): issues.append("duplicate_item_instance_id:%s" % item.instance_id_u64)
		instance_ids[item.instance_id_u64] = true
	for equipment_key: Variant in equipment.keys():
		if not ["weapon", "armor", "trinket"].has(str(equipment_key)):
			issues.append("unknown_equipment_slot:%s" % str(equipment_key))
	for slot_name: String in ["weapon", "armor", "trinket"]:
		var equipped: Variant = equipment.get(slot_name, null)
		if equipped == null: continue
		if not equipped is Dictionary:
			issues.append("equipment_%s_must_be_object_or_null" % slot_name)
			continue
		var item: SavedItem = SavedItem.from_dictionary(equipped)
		for issue: String in item.validate(): issues.append("equipment:%s" % issue)
		if item.quantity != 1: issues.append("equipped_item_stack_must_be_one:%s" % slot_name)
		if instance_ids.has(item.instance_id_u64): issues.append("duplicate_item_instance_id:%s" % item.instance_id_u64)
		instance_ids[item.instance_id_u64] = true
	for item_id: String in instance_ids:
		if _valid_u64(item_id) and _valid_u64(next_item_instance_id_u64) and item_id >= next_item_instance_id_u64:
			issues.append("next_item_instance_id_not_above_existing:%s" % item_id)
	for issue: String in progression.validate(): issues.append("progression:%s" % issue)
	if not is_finite(player_current_health) or player_current_health < 0.0: issues.append("invalid_player_health")
	if not player_position.is_finite(): issues.append("invalid_player_position")
	_validate_id_array(paid_enemy_xp_ids, "spawn", "paid_enemy_xp_ids", issues)
	_validate_id_array(campaign.get("visited_zone_ids", []), "zone", "visited_zone_ids", issues)
	_validate_id_array(campaign.get("active_objective_ids", []), "obj", "active_objective_ids", issues)
	_validate_id_array(campaign.get("completed_objective_ids", []), "obj", "completed_objective_ids", issues)
	for objective_id: Variant in campaign.get("active_objective_ids", []):
		if campaign.get("completed_objective_ids", []).has(objective_id): issues.append("objective_cannot_be_active_and_completed:%s" % str(objective_id))
	_validate_id_array(campaign.get("cleared_encounter_ids", []), "enc", "cleared_encounter_ids", issues)
	_validate_id_array(campaign.get("consumed_reward_ids", []), "rew", "consumed_reward_ids", issues)
	var current_zone: String = str(campaign.get("current_zone_id", ""))
	if not bool(CONTENT_ID.parse_for_namespace(current_zone, "zone").get("ok", false)): issues.append("invalid_campaign_current_zone")
	elif not campaign.get("visited_zone_ids", []).has(current_zone): issues.append("current_zone_not_visited")
	var checkpoint: String = str(campaign.get("active_checkpoint_id", ""))
	if not checkpoint.is_empty() and not bool(CONTENT_ID.parse_for_namespace(checkpoint, "chk").get("ok", false)): issues.append("invalid_campaign_checkpoint_id")
	if not _valid_nonzero_u64(str(replay.get("next_run_id_u64", ""))): issues.append("invalid_replay_next_run_id")
	if not _valid_u64(str(replay.get("completed_runs_u64", ""))): issues.append("invalid_replay_completed_runs")
	var rewarded_ids: Array = replay.get("rewarded_run_ids_u64", [])
	_validate_id_array(rewarded_ids, "", "rewarded_run_ids_u64", issues, true)
	if _valid_u64(str(replay.get("completed_runs_u64", ""))) and str(replay.get("completed_runs_u64", "")) != U64.encode(rewarded_ids.size()):
		issues.append("replay_completed_reward_count_mismatch")
	for rewarded_id: Variant in rewarded_ids:
		var rewarded_text: String = str(rewarded_id)
		if _valid_u64(rewarded_text) and _valid_u64(str(replay.get("next_run_id_u64", ""))) and rewarded_text >= str(replay.get("next_run_id_u64", "")):
			issues.append("replay_rewarded_id_not_below_next_id:%s" % rewarded_text)
	_validate_replay_run(replay.get("active_run", null), "active", str(replay.get("next_run_id_u64", "")), rewarded_ids, issues)
	_validate_replay_run(replay.get("last_run", null), "last", str(replay.get("next_run_id_u64", "")), rewarded_ids, issues)
	issues.sort()
	return PackedStringArray(issues)

func to_payload() -> Dictionary:
	return {"payload_version": PAYLOAD_VERSION, "next_item_instance_id_u64": next_item_instance_id_u64, "inventory_slots": inventory_slots.duplicate(true), "equipment": equipment.duplicate(true), "progression": progression.to_dictionary(), "paid_enemy_xp_ids": _sorted_strings(paid_enemy_xp_ids), "campaign": campaign.duplicate(true), "player_current_health": player_current_health, "player_position": {"x": player_position.x, "z": player_position.y}, "crafting_sequence_u64": crafting_sequence_u64, "replay": replay.duplicate(true)}

static func _validate_payload_shape(data: Dictionary) -> PackedStringArray:
	var issues: Array[String] = []
	var required: Array[String] = ["payload_version", "next_item_instance_id_u64", "inventory_slots", "equipment", "progression", "paid_enemy_xp_ids", "campaign", "player_current_health", "player_position", "crafting_sequence_u64", "replay"]
	for key: String in required:
		if not data.has(key): issues.append("missing_gameplay_payload_field:%s" % key)
	for key: Variant in data.keys():
		if not required.has(str(key)): issues.append("unknown_gameplay_payload_field:%s" % str(key))
	if not data.get("inventory_slots", null) is Array: issues.append("inventory_slots_must_be_array")
	if not data.get("equipment", null) is Dictionary: issues.append("equipment_must_be_object")
	if not data.get("progression", null) is Dictionary: issues.append("progression_must_be_object")
	if not data.get("paid_enemy_xp_ids", null) is Array: issues.append("paid_enemy_xp_ids_must_be_array")
	if not data.get("campaign", null) is Dictionary: issues.append("campaign_must_be_object")
	if not data.get("player_position", null) is Dictionary: issues.append("player_position_must_be_object")
	if not data.get("replay", null) is Dictionary: issues.append("replay_must_be_object")
	if typeof(data.get("player_current_health", null)) not in [TYPE_INT, TYPE_FLOAT]: issues.append("player_current_health_must_be_numeric")
	if not data.get("next_item_instance_id_u64", null) is String: issues.append("next_item_instance_id_must_be_hex_string")
	if not data.get("crafting_sequence_u64", null) is String: issues.append("crafting_sequence_must_be_hex_string")
	if data.get("progression", null) is Dictionary:
		var progression_data: Dictionary = data["progression"]
		if not progression_data.get("attributes", null) is Dictionary: issues.append("progression_attributes_must_be_object")
		if not progression_data.get("allocated_passive_ids", null) is Array: issues.append("allocated_passive_ids_must_be_array")
	if data.get("campaign", null) is Dictionary:
		var campaign_data: Dictionary = data["campaign"]
		for key: String in ["visited_zone_ids", "active_objective_ids", "completed_objective_ids", "cleared_encounter_ids", "consumed_reward_ids"]:
			if not campaign_data.get(key, null) is Array: issues.append("campaign_%s_must_be_array" % key)
	if data.get("replay", null) is Dictionary:
		var replay_data: Dictionary = data["replay"]
		if not replay_data.get("rewarded_run_ids_u64", null) is Array: issues.append("replay_rewarded_run_ids_must_be_array")
		for key: String in ["active_run", "last_run"]:
			var run_value: Variant = replay_data.get(key, null)
			if run_value != null and not run_value is Dictionary: issues.append("replay_%s_must_be_object_or_null" % key)
	if data.get("inventory_slots", null) is Array:
		for index: int in range(data["inventory_slots"].size()):
			var slot_value: Variant = data["inventory_slots"][index]
			if not slot_value is Dictionary:
				issues.append("inventory_slot_%d_must_be_object" % index)
			elif not slot_value.get("item", null) is Dictionary:
				issues.append("inventory_slot_%d_item_must_be_object" % index)
			elif not slot_value["item"].get("modifiers", null) is Array:
				issues.append("inventory_slot_%d_modifiers_must_be_array" % index)
	if data.get("equipment", null) is Dictionary:
		for slot_key: Variant in data["equipment"].keys():
			var equipped: Variant = data["equipment"][slot_key]
			if equipped != null and (not equipped is Dictionary or not equipped.get("modifiers", null) is Array):
				issues.append("equipment_%s_item_shape_invalid" % str(slot_key))
	issues.sort()
	return PackedStringArray(issues)

static func from_payload(data: Dictionary) -> Dictionary:
	if int(data.get("payload_version", 0)) != PAYLOAD_VERSION:
		return {"ok": false, "state": null, "issues": PackedStringArray(["unsupported_gameplay_payload_version"])}
	var shape_issues: PackedStringArray = _validate_payload_shape(data)
	if not shape_issues.is_empty():
		return {"ok": false, "state": null, "issues": shape_issues}
	var result := SaveGameState.new()
	result.next_item_instance_id_u64 = str(data.get("next_item_instance_id_u64", ""))
	result.inventory_slots = []
	for entry: Variant in data.get("inventory_slots", []):
		if entry is Dictionary: result.inventory_slots.append(entry.duplicate(true))
	result.equipment = data.get("equipment", {}).duplicate(true)
	result.progression = SavedProgression.from_dictionary(data.get("progression", {}))
	result.paid_enemy_xp_ids = PackedStringArray(data.get("paid_enemy_xp_ids", []))
	result.campaign = data.get("campaign", {}).duplicate(true)
	result.player_current_health = float(data.get("player_current_health", NAN))
	var position: Dictionary = data.get("player_position", {})
	result.player_position = Vector2(float(position.get("x", NAN)), float(position.get("z", NAN)))
	result.crafting_sequence_u64 = str(data.get("crafting_sequence_u64", ""))
	result.replay = data.get("replay", {}).duplicate(true)
	var issues: PackedStringArray = result.validate()
	return {"ok": issues.is_empty(), "state": result if issues.is_empty() else null, "issues": issues}

func _validate_replay_run(run_value: Variant, kind: String, next_id: String, rewarded_ids: Array, issues: Array[String]) -> void:
	if run_value == null:
		return
	if not run_value is Dictionary:
		issues.append("replay_%s_run_must_be_object_or_null" % kind)
		return
	var run: Dictionary = run_value
	var run_id: String = str(run.get("id_u64", ""))
	var seed: String = str(run.get("seed_u64", ""))
	var status: String = str(run.get("status", ""))
	if not _valid_nonzero_u64(run_id): issues.append("invalid_replay_%s_run_id" % kind)
	if not _valid_u64(seed): issues.append("invalid_replay_%s_run_seed" % kind)
	if not ["Active", "Completed", "Failed", "Abandoned"].has(status): issues.append("invalid_replay_%s_run_status" % kind)
	if _valid_u64(run_id) and _valid_u64(next_id) and _u64_increment_hex(run_id) != next_id:
		issues.append("replay_%s_run_counter_mismatch" % kind)
	if kind == "active" and status != "Active": issues.append("replay_active_run_status_mismatch")
	if kind == "last" and status == "Active": issues.append("replay_last_run_cannot_be_active")
	if kind == "active" and rewarded_ids.has(run_id): issues.append("active_replay_run_already_rewarded")
	if kind == "last" and ((status == "Completed") != rewarded_ids.has(run_id)):
		issues.append("last_replay_reward_status_mismatch")

func _u64_increment_hex(value: String) -> String:
	const HEX_DIGITS: String = "0123456789abcdef"
	var result: String = value
	for index: int in range(15, -1, -1):
		var digit: int = HEX_DIGITS.find(result.substr(index, 1))
		if digit < 0: return ""
		if digit < 15:
			return result.substr(0, index) + HEX_DIGITS.substr(digit + 1, 1) + result.substr(index + 1)
		result = result.substr(0, index) + "0" + result.substr(index + 1)
	return ""

func _valid_u64(value: String) -> bool:
	return bool(U64.decode(value).get("ok", false))

func _valid_nonzero_u64(value: String) -> bool:
	return _valid_u64(value) and value != "0000000000000000"

func _validate_id_array(values: Array, id_namespace: String, label: String, issues: Array[String], hexadecimal: bool = false) -> void:
	var seen: Dictionary = {}
	for value: Variant in values:
		var item: String = str(value)
		var valid: bool = _valid_nonzero_u64(item) if hexadecimal else bool(CONTENT_ID.parse_for_namespace(item, id_namespace).get("ok", false))
		if not valid: issues.append("invalid_%s:%s" % [label, item])
		if seen.has(item): issues.append("duplicate_%s:%s" % [label, item])
		seen[item] = true

func _sorted_strings(values: PackedStringArray) -> Array[String]:
	var result: Array[String] = []
	for value: String in values: result.append(value)
	result.sort()
	return result
