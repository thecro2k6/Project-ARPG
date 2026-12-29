class_name InventoryPersistence
extends RefCounted

## Detached projection between runtime item ownership and the typed M2 save DTOs.

static func capture(inventory: InventoryState, equipment: EquipmentState, id_generator: ItemInstanceIdGenerator, catalog: ItemCatalog) -> Dictionary:
	if inventory == null or equipment == null or id_generator == null or catalog == null:
		return {"ok": false, "error": "inventory_save_input_missing"}
	var ownership_issues: PackedStringArray = inventory.validate(catalog)
	ownership_issues.append_array(equipment.validate(catalog, inventory))
	if not ownership_issues.is_empty(): return {"ok": false, "error": "live_item_ownership_invalid", "issues": ownership_issues}
	var generator_copy: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	if not generator_copy.initialize(id_generator.next_id_u64): return {"ok": false, "error": "invalid_next_item_id"}
	for item: ItemInstance in inventory.get_slots_snapshot():
		if item != null and not generator_copy.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	for slot: String in EquipmentState.SLOT_KEYS:
		var item: ItemInstance = equipment.get_item(slot)
		if item != null and not generator_copy.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	var state: SaveGameState = SaveGameState.new()
	state.next_item_instance_id_u64 = generator_copy.next_id_u64
	state.inventory_slots = inventory.to_saved_slots()
	state.equipment = equipment.to_saved_state()
	var issues: PackedStringArray = state.validate()
	if not issues.is_empty(): return {"ok": false, "error": "captured_save_state_invalid", "issues": issues}
	return {"ok": true, "state": state}

static func restore(state: SaveGameState, catalog: ItemCatalog, capacity: int = SaveGameState.INVENTORY_CAPACITY) -> Dictionary:
	if state == null or catalog == null: return {"ok": false, "error": "save_state_or_catalog_missing"}
	var issues: PackedStringArray = state.validate()
	if not issues.is_empty(): return {"ok": false, "error": "save_state_invalid", "issues": issues}
	var inventory: InventoryState = InventoryState.new()
	if not inventory.initialize(capacity): return {"ok": false, "error": "inventory_capacity_invalid"}
	var inventory_result: Dictionary = inventory.restore_from_saved_slots(state.inventory_slots, catalog)
	if not bool(inventory_result.get("ok", false)): return {"ok": false, "error": "inventory_restore_failed", "details": inventory_result}
	var equipment: EquipmentState = EquipmentState.new()
	var equipment_result: Dictionary = equipment.restore_from_saved_state(state.equipment, catalog, inventory)
	if not bool(equipment_result.get("ok", false)): return {"ok": false, "error": "equipment_restore_failed", "details": equipment_result}
	var generator: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	if not generator.initialize(state.next_item_instance_id_u64): return {"ok": false, "error": "save_next_item_id_invalid"}
	for item: ItemInstance in inventory.get_slots_snapshot():
		if item != null and not generator.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	for slot: String in EquipmentState.SLOT_KEYS:
		var item: ItemInstance = equipment.get_item(slot)
		if item != null and not generator.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	var final_issues: PackedStringArray = inventory.validate(catalog)
	final_issues.append_array(equipment.validate(catalog, inventory))
	if not final_issues.is_empty(): return {"ok": false, "error": "restored_item_ownership_invalid", "issues": final_issues}
	return {"ok": true, "inventory": inventory, "equipment": equipment, "id_generator": generator}
