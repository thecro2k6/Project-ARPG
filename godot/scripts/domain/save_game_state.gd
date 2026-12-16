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
	static func validate_shape(data: Dictionary, label: String) -> PackedStringArray:
		var issues: Array[String] = []
		for key: String in ["modifier_id", "value"]:
			if not data.has(key): issues.append("%s_missing_field:%s" % [label, key])
		for key: Variant in data.keys():
			if not ["modifier_id", "value"].has(str(key)): issues.append("%s_unknown_field:%s" % [label, str(key)])
		if not data.get("modifier_id", null) is String: issues.append("%s_modifier_id_must_be_string" % label)
		if typeof(data.get("value", null)) not in [TYPE_INT, TYPE_FLOAT]: issues.append("%s_value_must_be_numeric" % label)
		return PackedStringArray(issues)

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
	static func validate_shape(data: Dictionary, label: String) -> PackedStringArray:
		var required: Array[String] = ["instance_id_u64", "definition_id", "rarity", "quantity", "modifiers"]
		var issues: Array[String] = []
		for key: String in required:
			if not data.has(key): issues.append("%s_missing_field:%s" % [label, key])
		for key: Variant in data.keys():
			if not required.has(str(key)): issues.append("%s_unknown_field:%s" % [label, str(key)])
		for key: String in ["instance_id_u64", "definition_id", "rarity"]:
			if not data.get(key, null) is String: issues.append("%s_%s_must_be_string" % [label, key])
		if typeof(data.get("quantity", null)) != TYPE_INT: issues.append("%s_quantity_must_be_integer" % label)
		if not data.get("modifiers", null) is Array: issues.append("%s_modifiers_must_be_array" % label)
		elif data["modifiers"] is Array:
			for index: int in range(data["modifiers"].size()):
				var modifier_value: Variant = data["modifiers"][index]
				if not modifier_value is Dictionary: issues.append("%s_modifier_%d_must_be_object" % [label, index])
				else:
					for issue: String in SavedModifier.validate_shape(modifier_value, "%s_modifier_%d" % [label, index]): issues.append(issue)
		return PackedStringArray(issues)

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
	static func validate_shape(data: Dictionary) -> PackedStringArray:
		var required: Array[String] = ["level", "xp_u64", "attributes", "available_attribute_points", "allocated_passive_ids", "available_passive_points"]
		var issues: Array[String] = []
		for key: String in required:
			if not data.has(key): issues.append("progression_missing_field:%s" % key)
		for key: Variant in data.keys():
			if not required.has(str(key)): issues.append("progression_unknown_field:%s" % str(key))
		for key: String in ["level", "available_attribute_points", "available_passive_points"]:
			if typeof(data.get(key, null)) != TYPE_INT: issues.append("progression_%s_must_be_integer" % key)
		if not data.get("xp_u64", null) is String: issues.append("progression_xp_u64_must_be_string")
		if not data.get("attributes", null) is Dictionary: issues.append("progression_attributes_must_be_object")
		else:
			var attributes: Dictionary = data["attributes"]
			for key: String in ["might", "vitality", "agility"]:
				if typeof(attributes.get(key, null)) != TYPE_INT: issues.append("progression_attribute_%s_must_be_integer" % key)
			for key: Variant in attributes.keys():
				if not ["might", "vitality", "agility"].has(str(key)): issues.append("progression_unknown_attribute:%s" % str(key))
		if not data.get("allocated_passive_ids", null) is Array: issues.append("allocated_passive_ids_must_be_array")
		else:
			for index: int in range(data["allocated_passive_ids"].size()):
				if not data["allocated_passive_ids"][index] is String: issues.append("allocated_passive_id_%d_must_be_string" % index)
		return PackedStringArray(issues)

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
var inventory_slots: Array[SavedInventorySlot] = []
var equipment: SavedEquipmentState = SavedEquipmentState.new()
var progression: SavedProgression = SavedProgression.new()
var paid_enemy_xp_ids: PackedStringArray = []
var campaign: SavedCampaignState = SavedCampaignState.new()
var player_current_health: float = 100.0
var player_position: Vector2 = Vector2.ZERO
var crafting_sequence_u64: String = "0000000000000001"
var replay: SavedReplayState = SavedReplayState.new()

func validate() -> PackedStringArray:
	var issues: Array[String] = []
	if not _valid_nonzero_u64(next_item_instance_id_u64): issues.append("invalid_next_item_instance_id_u64")
	if not _valid_nonzero_u64(crafting_sequence_u64): issues.append("invalid_crafting_sequence_u64")
	if inventory_slots.size() > INVENTORY_CAPACITY: issues.append("inventory_capacity_exceeded")
	var used_slots: Dictionary = {}
	var instance_ids: Dictionary = {}
	for entry: SavedInventorySlot in inventory_slots:
		if entry == null:
			issues.append("inventory_slot_entry_is_null")
			continue
		for issue: String in entry.validate(): issues.append(issue)
		if used_slots.has(entry.slot): issues.append("duplicate_inventory_slot:%d" % entry.slot)
		used_slots[entry.slot] = true
		if entry.item == null: continue
		if instance_ids.has(entry.item.instance_id_u64): issues.append("duplicate_item_instance_id:%s" % entry.item.instance_id_u64)
		instance_ids[entry.item.instance_id_u64] = true
	if equipment == null:
		issues.append("equipment_state_is_null")
	else:
		for issue: String in equipment.validate(): issues.append(issue)
	for pair: Array in [["weapon", equipment.weapon if equipment != null else null], ["armor", equipment.armor if equipment != null else null], ["trinket", equipment.trinket if equipment != null else null]]:
		var equipped: SavedItem = pair[1] as SavedItem
		if equipped == null: continue
		if instance_ids.has(equipped.instance_id_u64): issues.append("duplicate_item_instance_id:%s" % equipped.instance_id_u64)
		instance_ids[equipped.instance_id_u64] = true
	for item_id: String in instance_ids:
		if _valid_u64(item_id) and _valid_u64(next_item_instance_id_u64) and item_id >= next_item_instance_id_u64:
			issues.append("next_item_instance_id_not_above_existing:%s" % item_id)
	if progression == null: issues.append("progression_state_is_null")
	else:
		for issue: String in progression.validate(): issues.append("progression:%s" % issue)
	if not is_finite(player_current_health) or player_current_health < 0.0: issues.append("invalid_player_health")
	if not player_position.is_finite(): issues.append("invalid_player_position")
	_validate_id_array(paid_enemy_xp_ids, "spawn", "paid_enemy_xp_ids", issues)
	if campaign == null: issues.append("campaign_state_is_null")
	else:
		for issue: String in campaign.validate(): issues.append("campaign:%s" % issue)
	if replay == null: issues.append("replay_state_is_null")
	else:
		for issue: String in replay.validate(): issues.append("replay:%s" % issue)
	issues.sort()
	return PackedStringArray(issues)

func to_payload() -> Dictionary:
	return {"payload_version": PAYLOAD_VERSION, "next_item_instance_id_u64": next_item_instance_id_u64, "inventory_slots": _inventory_to_dictionaries(), "equipment": equipment.to_dictionary() if equipment != null else {}, "progression": progression.to_dictionary() if progression != null else {}, "paid_enemy_xp_ids": _sorted_strings(paid_enemy_xp_ids), "campaign": campaign.to_dictionary() if campaign != null else {}, "player_current_health": player_current_health, "player_position": {"x": player_position.x, "z": player_position.y}, "crafting_sequence_u64": crafting_sequence_u64, "replay": replay.to_dictionary() if replay != null else {}}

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
	else:
		for index: int in range(data["paid_enemy_xp_ids"].size()):
			if not data["paid_enemy_xp_ids"][index] is String: issues.append("paid_enemy_xp_id_%d_must_be_string" % index)
	if not data.get("campaign", null) is Dictionary: issues.append("campaign_must_be_object")
	if not data.get("player_position", null) is Dictionary: issues.append("player_position_must_be_object")
	else:
		var position_data: Dictionary = data["player_position"]
		for key: String in ["x", "z"]:
			if typeof(position_data.get(key, null)) not in [TYPE_INT, TYPE_FLOAT]: issues.append("player_position_%s_must_be_numeric" % key)
		for key: Variant in position_data.keys():
			if not ["x", "z"].has(str(key)): issues.append("player_position_unknown_field:%s" % str(key))
	if not data.get("replay", null) is Dictionary: issues.append("replay_must_be_object")
	if typeof(data.get("player_current_health", null)) not in [TYPE_INT, TYPE_FLOAT]: issues.append("player_current_health_must_be_numeric")
	if not data.get("next_item_instance_id_u64", null) is String: issues.append("next_item_instance_id_must_be_hex_string")
	if not data.get("crafting_sequence_u64", null) is String: issues.append("crafting_sequence_must_be_hex_string")
	if data.get("progression", null) is Dictionary:
		for issue: String in SavedProgression.validate_shape(data["progression"]): issues.append(issue)
	if data.get("campaign", null) is Dictionary:
		for issue: String in SavedCampaignState.validate_shape(data["campaign"]): issues.append(issue)
	if data.get("replay", null) is Dictionary:
		for issue: String in SavedReplayState.validate_shape(data["replay"]): issues.append(issue)
	if data.get("inventory_slots", null) is Array:
		for index: int in range(data["inventory_slots"].size()):
			var slot_value: Variant = data["inventory_slots"][index]
			if not slot_value is Dictionary: issues.append("inventory_slot_%d_must_be_object" % index)
			else:
				for issue: String in SavedInventorySlot.validate_shape(slot_value, index): issues.append(issue)
	if data.get("equipment", null) is Dictionary:
		for issue: String in SavedEquipmentState.validate_shape(data["equipment"]): issues.append(issue)
	issues.sort()
	return PackedStringArray(issues)

static func from_payload(data: Dictionary) -> Dictionary:
	if typeof(data.get("payload_version", null)) != TYPE_INT or int(data.get("payload_version", 0)) != PAYLOAD_VERSION:
		return {"ok": false, "state": null, "issues": PackedStringArray(["unsupported_gameplay_payload_version"])}
	var shape_issues: PackedStringArray = _validate_payload_shape(data)
	if not shape_issues.is_empty():
		return {"ok": false, "state": null, "issues": shape_issues}
	var result := SaveGameState.new()
	result.next_item_instance_id_u64 = str(data.get("next_item_instance_id_u64", ""))
	result.inventory_slots = []
	for entry: Variant in data.get("inventory_slots", []):
		if entry is Dictionary: result.inventory_slots.append(SavedInventorySlot.from_dictionary(entry))
	result.equipment = SavedEquipmentState.from_dictionary(data.get("equipment", {}))
	result.progression = SavedProgression.from_dictionary(data.get("progression", {}))
	result.paid_enemy_xp_ids = PackedStringArray(data.get("paid_enemy_xp_ids", []))
	result.campaign = SavedCampaignState.from_dictionary(data.get("campaign", {}))
	result.player_current_health = float(data.get("player_current_health", NAN))
	var position: Dictionary = data.get("player_position", {})
	result.player_position = Vector2(float(position.get("x", NAN)), float(position.get("z", NAN)))
	result.crafting_sequence_u64 = str(data.get("crafting_sequence_u64", ""))
	result.replay = SavedReplayState.from_dictionary(data.get("replay", {}))
	var issues: PackedStringArray = result.validate()
	return {"ok": issues.is_empty(), "state": result if issues.is_empty() else null, "issues": issues}

func _inventory_to_dictionaries() -> Array[Dictionary]:
	var result: Array[Dictionary] = []
	for entry: SavedInventorySlot in inventory_slots:
		result.append(entry.to_dictionary() if entry != null else {})
	return result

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
