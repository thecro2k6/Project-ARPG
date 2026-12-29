class_name ItemInstance
extends RefCounted

## Concrete item ownership record. Rolled modifiers store stable IDs and concrete values.

enum Rarity { NORMAL, MAGIC, RARE }

var instance_id_u64: String = "0000000000000001"
var definition_id: String = ""
var rarity: Rarity = Rarity.NORMAL
var quantity: int = 1
var rolled_modifiers: Array[Dictionary] = []

static func create(instance_id: String, item_definition_id: String, item_rarity: Rarity, item_quantity: int, modifiers: Array[Dictionary], catalog: ItemCatalog) -> Dictionary:
	var item: ItemInstance = ItemInstance.new()
	item.instance_id_u64 = instance_id
	item.definition_id = item_definition_id
	item.rarity = item_rarity
	item.quantity = item_quantity
	item.rolled_modifiers = modifiers.duplicate(true)
	var issues: PackedStringArray = catalog.validate_instance(item) if catalog != null else PackedStringArray(["item_catalog_missing"])
	if not issues.is_empty():
		return {"ok": false, "item": null, "issues": issues}
	return {"ok": true, "item": item, "issues": PackedStringArray()}

func duplicate_instance() -> ItemInstance:
	var copy: ItemInstance = ItemInstance.new()
	copy.instance_id_u64 = instance_id_u64
	copy.definition_id = definition_id
	copy.rarity = rarity
	copy.quantity = quantity
	copy.rolled_modifiers = rolled_modifiers.duplicate(true)
	return copy

func can_stack_with(other: ItemInstance, definition: ItemDefinitionResource) -> bool:
	return other != null and definition != null and definition.category == ItemDefinitionResource.Category.SUPPLY and definition.max_stack > 1 and definition_id == other.definition_id and rarity == Rarity.NORMAL and other.rarity == Rarity.NORMAL and rolled_modifiers.is_empty() and other.rolled_modifiers.is_empty()

func display_name(definition: ItemDefinitionResource, catalog: ItemCatalog) -> String:
	if definition == null:
		return definition_id
	match rarity:
		Rarity.NORMAL:
			return definition.display_name
		Rarity.MAGIC:
			if not rolled_modifiers.is_empty():
				var modifier: ModifierDefinition = catalog.get_modifier(str(rolled_modifiers[0].get("modifier_id", "")))
				if modifier != null: return "%s %s" % [definition.display_name, modifier.display_name]
			return "Magic %s" % definition.display_name
		Rarity.RARE:
			return "Rare %s" % definition.display_name
	return definition.display_name

func to_saved_item() -> SaveGameState.SavedItem:
	var saved: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	saved.instance_id_u64 = instance_id_u64
	saved.definition_id = definition_id
	saved.rarity = ["Normal", "Magic", "Rare"][rarity]
	saved.quantity = quantity
	for modifier: Dictionary in rolled_modifiers:
		var entry: SaveGameState.SavedModifier = SaveGameState.SavedModifier.new()
		entry.modifier_id = str(modifier.get("modifier_id", ""))
		entry.value = float(modifier.get("value", 0.0))
		saved.modifiers.append(entry)
	return saved

static func from_saved_item(saved: SaveGameState.SavedItem, catalog: ItemCatalog) -> Dictionary:
	if saved == null:
		return {"ok": false, "item": null, "error": "saved_item_missing"}
	var saved_issues: PackedStringArray = saved.validate()
	if not saved_issues.is_empty(): return {"ok": false, "item": null, "error": "saved_item_invalid", "issues": saved_issues}
	var rarity_key: int = ["Normal", "Magic", "Rare"].find(saved.rarity)
	if rarity_key < 0:
		return {"ok": false, "item": null, "error": "invalid_saved_item_rarity"}
	var modifiers: Array[Dictionary] = []
	for modifier: SaveGameState.SavedModifier in saved.modifiers:
		modifiers.append({"modifier_id": modifier.modifier_id, "value": modifier.value})
	return create(saved.instance_id_u64, saved.definition_id, rarity_key, saved.quantity, modifiers, catalog)
