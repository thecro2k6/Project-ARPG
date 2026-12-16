class_name SavedInventorySlot
extends RefCounted

var slot: int = -1
var item: SaveGameState.SavedItem

func validate() -> PackedStringArray:
	var issues: PackedStringArray = []
	if slot < 0 or slot >= SaveGameState.INVENTORY_CAPACITY: issues.append("inventory_slot_out_of_range:%d" % slot)
	if item == null: issues.append("inventory_slot_item_missing")
	else:
		for issue: String in item.validate(): issues.append("inventory:%s" % issue)
	return PackedStringArray(issues)

func to_dictionary() -> Dictionary:
	return {"slot": slot, "item": item.to_dictionary() if item != null else {}}

static func from_dictionary(data: Dictionary) -> SavedInventorySlot:
	var result := SavedInventorySlot.new()
	result.slot = int(data.get("slot", -1))
	var item_data: Variant = data.get("item", {})
	if item_data is Dictionary: result.item = SaveGameState.SavedItem.from_dictionary(item_data)
	return result

static func validate_shape(data: Dictionary, index: int) -> PackedStringArray:
	var issues: Array[String] = []
	for key: String in ["slot", "item"]:
		if not data.has(key): issues.append("inventory_slot_%d_missing_field:%s" % [index, key])
	for key: Variant in data.keys():
		if not ["slot", "item"].has(str(key)): issues.append("inventory_slot_%d_unknown_field:%s" % [index, str(key)])
	if typeof(data.get("slot", null)) != TYPE_INT: issues.append("inventory_slot_%d_slot_must_be_integer" % index)
	if not data.get("item", null) is Dictionary: issues.append("inventory_slot_%d_item_must_be_object" % index)
	else:
		for issue: String in SaveGameState.SavedItem.validate_shape(data["item"], "inventory_slot_%d_item" % index): issues.append(issue)
	return PackedStringArray(issues)
