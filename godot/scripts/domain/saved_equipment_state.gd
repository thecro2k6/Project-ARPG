class_name SavedEquipmentState
extends RefCounted

var weapon: SaveGameState.SavedItem
var armor: SaveGameState.SavedItem
var trinket: SaveGameState.SavedItem

func validate() -> PackedStringArray:
	var issues: PackedStringArray = []
	for pair: Array in [["weapon", weapon], ["armor", armor], ["trinket", trinket]]:
		var item: SaveGameState.SavedItem = pair[1] as SaveGameState.SavedItem
		if item == null: continue
		for issue: String in item.validate(): issues.append("equipment:%s" % issue)
		if item.quantity != 1: issues.append("equipped_item_stack_must_be_one:%s" % pair[0])
	return PackedStringArray(issues)

func to_dictionary() -> Dictionary:
	return {"weapon": weapon.to_dictionary() if weapon != null else null, "armor": armor.to_dictionary() if armor != null else null, "trinket": trinket.to_dictionary() if trinket != null else null}

static func from_dictionary(data: Dictionary) -> SavedEquipmentState:
	var result := SavedEquipmentState.new()
	for slot: String in ["weapon", "armor", "trinket"]:
		var item_data: Variant = data.get(slot, null)
		if item_data is Dictionary: result.set(slot, SaveGameState.SavedItem.from_dictionary(item_data))
	return result

static func validate_shape(data: Dictionary) -> PackedStringArray:
	var required: Array[String] = ["weapon", "armor", "trinket"]
	var issues: Array[String] = []
	for slot: String in required:
		if not data.has(slot): issues.append("equipment_missing_slot:%s" % slot)
	for key: Variant in data.keys():
		if not required.has(str(key)): issues.append("unknown_equipment_slot:%s" % str(key))
	for slot: String in required:
		var value: Variant = data.get(slot, null)
		if value != null:
			if not value is Dictionary: issues.append("equipment_%s_item_shape_invalid" % slot)
			else:
				for issue: String in SaveGameState.SavedItem.validate_shape(value, "equipment_%s_item" % slot): issues.append(issue)
	issues.sort()
	return PackedStringArray(issues)
