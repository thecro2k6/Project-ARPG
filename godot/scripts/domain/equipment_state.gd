class_name EquipmentState
extends RefCounted

## Three-slot equipment state with atomic inventory swaps and unequip operations.

const SLOT_KEYS: PackedStringArray = ["weapon", "armor", "trinket"]
var _slots: Dictionary = {"weapon": null, "armor": null, "trinket": null}

func get_item(slot: String) -> ItemInstance:
	if not _slots.has(slot) or _slots[slot] == null: return null
	return (_slots[slot] as ItemInstance).duplicate_instance()

func replace_item(slot: String, expected_instance_id: String, replacement: ItemInstance, catalog: ItemCatalog) -> Dictionary:
	if not SLOT_KEYS.has(slot) or _slots[slot] == null: return {"ok": false, "error": "equipment_target_missing"}
	if (_slots[slot] as ItemInstance).instance_id_u64 != expected_instance_id or replacement == null or replacement.instance_id_u64 != expected_instance_id: return {"ok": false, "error": "equipment_target_identity_mismatch"}
	var issues: PackedStringArray = catalog.validate_instance(replacement)
	if not issues.is_empty(): return {"ok": false, "error": "replacement_item_invalid", "issues": issues}
	var definition: ItemDefinitionResource = catalog.get_item(replacement.definition_id)
	if replacement.quantity != 1 or _slot_for_category(definition.category) != slot: return {"ok": false, "error": "replacement_equipment_slot_invalid"}
	_slots[slot] = replacement.duplicate_instance()
	return {"ok": true}

func copy_state_from(other: EquipmentState) -> void:
	if other == null: return
	for slot: String in SLOT_KEYS:
		var item: ItemInstance = other.get_item(slot)
		_slots[slot] = item.duplicate_instance() if item != null else null

func contains_instance_id(instance_id: String) -> bool:
	for slot: String in SLOT_KEYS:
		var item: ItemInstance = _slots[slot]
		if item != null and item.instance_id_u64 == instance_id: return true
	return false

func equip_from_inventory(inventory: InventoryState, inventory_slot: int, catalog: ItemCatalog) -> Dictionary:
	if inventory == null or catalog == null: return {"ok": false, "error": "inventory_or_catalog_missing"}
	var candidate: ItemInstance = inventory.get_item(inventory_slot)
	if candidate == null: return {"ok": false, "error": "inventory_slot_empty"}
	var issues: PackedStringArray = catalog.validate_instance(candidate)
	if not issues.is_empty(): return {"ok": false, "error": "invalid_item", "issues": issues}
	if candidate.quantity != 1: return {"ok": false, "error": "equipped_item_stack_must_be_one"}
	var definition: ItemDefinitionResource = catalog.get_item(candidate.definition_id)
	var slot: String = _slot_for_category(definition.category)
	if slot.is_empty(): return {"ok": false, "error": "item_not_equippable"}
	if contains_instance_id(candidate.instance_id_u64): return {"ok": false, "error": "duplicate_equipped_instance_id"}
	var displaced: ItemInstance = _slots[slot]
	# All validation is complete; the two ownership changes below cannot fail.
	inventory._replace_slot_for_equipment(inventory_slot, displaced)
	_slots[slot] = candidate.duplicate_instance()
	return {"ok": true, "slot": slot, "equipped": candidate, "displaced": displaced.duplicate_instance() if displaced != null else null}

func unequip_to_inventory(inventory: InventoryState, slot: String, catalog: ItemCatalog) -> Dictionary:
	if inventory == null or not SLOT_KEYS.has(slot): return {"ok": false, "error": "invalid_equipment_slot"}
	var item: ItemInstance = _slots[slot]
	if item == null: return {"ok": false, "error": "equipment_slot_empty"}
	if inventory.contains_instance_id(item.instance_id_u64): return {"ok": false, "error": "duplicate_owned_instance_id"}
	var free_slot: int = inventory.first_empty_slot()
	if free_slot < 0: return {"ok": false, "error": "inventory_full"}
	var inserted: Dictionary = inventory.insert_at_empty(free_slot, item, catalog)
	if not bool(inserted.get("ok", false)): return inserted
	_slots[slot] = null
	return {"ok": true, "slot": free_slot, "item": item.duplicate_instance()}

func validate(catalog: ItemCatalog, inventory: InventoryState = null) -> PackedStringArray:
	var issues: PackedStringArray = []
	var seen: Dictionary = {}
	for slot: String in SLOT_KEYS:
		var item: ItemInstance = _slots[slot]
		if item == null: continue
		for issue: String in catalog.validate_instance(item): issues.append("%s:%s" % [slot, issue])
		if item.quantity != 1: issues.append("equipped_item_stack_must_be_one:%s" % slot)
		var definition: ItemDefinitionResource = catalog.get_item(item.definition_id)
		if definition == null or _slot_for_category(definition.category) != slot: issues.append("equipment_slot_incompatible:%s" % slot)
		if seen.has(item.instance_id_u64): issues.append("duplicate_equipment_instance_id:%s" % item.instance_id_u64)
		seen[item.instance_id_u64] = true
		if inventory != null and inventory.contains_instance_id(item.instance_id_u64): issues.append("duplicate_inventory_equipment_instance_id:%s" % item.instance_id_u64)
	issues.sort()
	return PackedStringArray(issues)

func snapshot() -> Dictionary:
	var result: Dictionary = {}
	for slot: String in SLOT_KEYS:
		var item: ItemInstance = _slots[slot]
		result[slot] = item.duplicate_instance() if item != null else null
	return result

static func compare_item_with_equipped(candidate: ItemInstance, equipment: EquipmentState, catalog: ItemCatalog) -> Dictionary:
	if candidate == null or equipment == null or catalog == null: return {"ok": false, "error": "missing_comparison_input"}
	var definition: ItemDefinitionResource = catalog.get_item(candidate.definition_id)
	if definition == null: return {"ok": false, "error": "missing_item_definition"}
	var slot: String = _slot_for_category(definition.category)
	if slot.is_empty(): return {"ok": true, "slot": "", "deltas": []}
	var equipped: ItemInstance = equipment.get_item(slot)
	var candidate_totals: Dictionary = _totals(catalog.combined_modifiers(candidate))
	var equipped_totals: Dictionary = _totals(catalog.combined_modifiers(equipped)) if equipped != null else {}
	var deltas: Array[Dictionary] = []
	for stat: int in range(5):
		var candidate_value: float = float(candidate_totals.get(stat, 0.0))
		var equipped_value: float = float(equipped_totals.get(stat, 0.0))
		if absf(candidate_value) > 0.00001 or absf(equipped_value) > 0.00001:
			deltas.append({"stat": stat, "candidate_value": candidate_value, "equipped_value": equipped_value, "delta": candidate_value - equipped_value})
	return {"ok": true, "slot": slot, "equipped_name": equipped.display_name(catalog.get_item(equipped.definition_id), catalog) if equipped != null else "", "deltas": deltas}

static func _slot_for_category(category: int) -> String:
	match category:
		ItemDefinitionResource.Category.WEAPON: return "weapon"
		ItemDefinitionResource.Category.ARMOR: return "armor"
		ItemDefinitionResource.Category.TRINKET: return "trinket"
	return ""

static func _totals(modifiers: Array[Dictionary]) -> Dictionary:
	var result: Dictionary = {}
	for modifier: Dictionary in modifiers:
		var stat: int = int(modifier.get("stat", -1))
		result[stat] = float(result.get(stat, 0.0)) + float(modifier.get("value", 0.0))
	return result


func to_saved_state() -> SavedEquipmentState:
	var saved: SavedEquipmentState = SavedEquipmentState.new()
	for slot: String in SLOT_KEYS:
		var item: ItemInstance = _slots[slot]
		if item != null: saved.set(slot, item.to_saved_item())
	return saved

func restore_from_saved_state(saved: SavedEquipmentState, catalog: ItemCatalog, inventory: InventoryState = null) -> Dictionary:
	if saved == null or catalog == null: return {"ok": false, "error": "saved_equipment_or_catalog_missing"}
	var saved_issues: PackedStringArray = saved.validate()
	if not saved_issues.is_empty(): return {"ok": false, "error": "saved_equipment_invalid", "issues": saved_issues}
	var restored: Dictionary = {"weapon": null, "armor": null, "trinket": null}
	var seen_ids: Dictionary = {}
	for slot: String in SLOT_KEYS:
		var saved_item: SaveGameState.SavedItem = saved.get(slot) as SaveGameState.SavedItem
		if saved_item == null: continue
		var converted: Dictionary = ItemInstance.from_saved_item(saved_item, catalog)
		if not bool(converted.get("ok", false)): return {"ok": false, "error": "saved_equipment_item_invalid", "details": converted}
		var item: ItemInstance = converted["item"] as ItemInstance
		var definition: ItemDefinitionResource = catalog.get_item(item.definition_id)
		if item.quantity != 1 or _slot_for_category(definition.category) != slot: return {"ok": false, "error": "saved_equipment_slot_incompatible:%s" % slot}
		if seen_ids.has(item.instance_id_u64) or (inventory != null and inventory.contains_instance_id(item.instance_id_u64)):
			return {"ok": false, "error": "duplicate_saved_equipment_instance_id"}
		seen_ids[item.instance_id_u64] = true
		restored[slot] = item
	_slots = restored
	return {"ok": true}
