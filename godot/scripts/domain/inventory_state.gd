class_name InventoryState
extends RefCounted

## Fixed-capacity slot inventory with atomic add/move/split/consume operations.

const DEFAULT_CAPACITY: int = SaveGameState.INVENTORY_CAPACITY
var _slots: Array[ItemInstance] = []

func initialize(capacity: int = DEFAULT_CAPACITY) -> bool:
	if capacity < 1 or capacity > 200:
		return false
	_slots.clear()
	_slots.resize(capacity)
	return true

func capacity() -> int:
	return _slots.size()

func used_slots() -> int:
	var count: int = 0
	for item: ItemInstance in _slots:
		if item != null: count += 1
	return count

func free_slots() -> int:
	return maxi(capacity() - used_slots(), 0)

func first_empty_slot() -> int:
	for index: int in range(_slots.size()):
		if _slots[index] == null: return index
	return -1

func get_item(slot: int) -> ItemInstance:
	if slot < 0 or slot >= _slots.size() or _slots[slot] == null:
		return null
	return _slots[slot].duplicate_instance()

func get_slots_snapshot() -> Array[ItemInstance]:
	var snapshot: Array[ItemInstance] = []
	for item: ItemInstance in _slots:
		snapshot.append(item.duplicate_instance() if item != null else null)
	return snapshot

func contains_instance_id(instance_id: String) -> bool:
	for item: ItemInstance in _slots:
		if item != null and item.instance_id_u64 == instance_id: return true
	return false

func quantity_of(definition_id: String) -> int:
	var total: int = 0
	for item: ItemInstance in _slots:
		if item != null and item.definition_id == definition_id: total += item.quantity
	return total

func can_accept(item: ItemInstance, catalog: ItemCatalog) -> Dictionary:
	if item == null or catalog == null:
		return {"ok": false, "error": "item_or_catalog_missing"}
	var issues: PackedStringArray = catalog.validate_instance(item)
	if not issues.is_empty(): return {"ok": false, "error": "invalid_item", "issues": issues}
	if contains_instance_id(item.instance_id_u64): return {"ok": false, "error": "duplicate_instance_id"}
	var definition: ItemDefinitionResource = catalog.get_item(item.definition_id)
	var remaining: int = item.quantity
	if definition.max_stack > 1:
		for existing: ItemInstance in _slots:
			if existing != null and existing.can_stack_with(item, definition):
				remaining = maxi(remaining - (definition.max_stack - existing.quantity), 0)
				if remaining == 0: return {"ok": true}
	return {"ok": first_empty_slot() >= 0, "error": "inventory_full" if first_empty_slot() < 0 else ""}

func add_item(item: ItemInstance, catalog: ItemCatalog) -> Dictionary:
	var capacity_check: Dictionary = can_accept(item, catalog)
	if not bool(capacity_check.get("ok", false)): return capacity_check
	var incoming: ItemInstance = item.duplicate_instance()
	var definition: ItemDefinitionResource = catalog.get_item(incoming.definition_id)
	var first_touched: int = -1
	if definition.max_stack > 1:
		for index: int in range(_slots.size()):
			var existing: ItemInstance = _slots[index]
			if existing == null or not existing.can_stack_with(incoming, definition) or existing.quantity >= definition.max_stack:
				continue
			var writable: ItemInstance = existing.duplicate_instance()
			var transfer: int = mini(definition.max_stack - writable.quantity, incoming.quantity)
			writable.quantity += transfer
			incoming.quantity -= transfer
			_slots[index] = writable
			if first_touched < 0: first_touched = index
			if incoming.quantity == 0: return {"ok": true, "slot": first_touched}
	var empty_slot: int = first_empty_slot()
	if empty_slot < 0: return {"ok": false, "error": "inventory_full"}
	_slots[empty_slot] = incoming
	return {"ok": true, "slot": first_touched if first_touched >= 0 else empty_slot}

func insert_at_empty(slot: int, item: ItemInstance, catalog: ItemCatalog) -> Dictionary:
	if slot < 0 or slot >= _slots.size(): return {"ok": false, "error": "slot_out_of_bounds"}
	if _slots[slot] != null: return {"ok": false, "error": "slot_occupied"}
	if item == null or catalog == null: return {"ok": false, "error": "item_or_catalog_missing"}
	if contains_instance_id(item.instance_id_u64): return {"ok": false, "error": "duplicate_instance_id"}
	var issues: PackedStringArray = catalog.validate_instance(item)
	if not issues.is_empty(): return {"ok": false, "error": "invalid_item", "issues": issues}
	_slots[slot] = item.duplicate_instance()
	return {"ok": true}

func remove_at(slot: int) -> Dictionary:
	if slot < 0 or slot >= _slots.size(): return {"ok": false, "error": "slot_out_of_bounds"}
	if _slots[slot] == null: return {"ok": false, "error": "slot_empty"}
	var removed: ItemInstance = _slots[slot].duplicate_instance()
	_slots[slot] = null
	return {"ok": true, "item": removed}

func move_or_merge(from_slot: int, to_slot: int, catalog: ItemCatalog) -> Dictionary:
	if from_slot < 0 or from_slot >= _slots.size() or to_slot < 0 or to_slot >= _slots.size(): return {"ok": false, "error": "slot_out_of_bounds"}
	if _slots[from_slot] == null: return {"ok": false, "error": "source_slot_empty"}
	if from_slot == to_slot: return {"ok": true}
	var source: ItemInstance = _slots[from_slot]
	var target: ItemInstance = _slots[to_slot]
	var definition: ItemDefinitionResource = catalog.get_item(source.definition_id)
	if target != null and definition != null and target.can_stack_with(source, definition) and target.quantity < definition.max_stack:
		var target_copy: ItemInstance = target.duplicate_instance()
		var source_copy: ItemInstance = source.duplicate_instance()
		var transfer: int = mini(definition.max_stack - target_copy.quantity, source_copy.quantity)
		target_copy.quantity += transfer
		source_copy.quantity -= transfer
		_slots[to_slot] = target_copy
		_slots[from_slot] = source_copy if source_copy.quantity > 0 else null
		return {"ok": true, "merged": true}
	var swap: ItemInstance = _slots[to_slot]
	_slots[to_slot] = source.duplicate_instance()
	_slots[from_slot] = swap.duplicate_instance() if swap != null else null
	return {"ok": true, "merged": false}

func split_stack(from_slot: int, to_slot: int, split_quantity: int, new_instance_id: String, catalog: ItemCatalog) -> Dictionary:
	if from_slot < 0 or from_slot >= _slots.size() or to_slot < 0 or to_slot >= _slots.size(): return {"ok": false, "error": "slot_out_of_bounds"}
	if _slots[from_slot] == null: return {"ok": false, "error": "source_slot_empty"}
	if _slots[to_slot] != null: return {"ok": false, "error": "target_slot_occupied"}
	var source: ItemInstance = _slots[from_slot]
	var definition: ItemDefinitionResource = catalog.get_item(source.definition_id)
	if definition == null or definition.max_stack <= 1 or split_quantity <= 0 or split_quantity >= source.quantity: return {"ok": false, "error": "invalid_split_count"}
	if contains_instance_id(new_instance_id): return {"ok": false, "error": "duplicate_instance_id"}
	var split: ItemInstance = source.duplicate_instance()
	split.instance_id_u64 = new_instance_id
	split.quantity = split_quantity
	var issues: PackedStringArray = catalog.validate_instance(split)
	if not issues.is_empty(): return {"ok": false, "error": "invalid_split_item", "issues": issues}
	var remainder: ItemInstance = source.duplicate_instance()
	remainder.quantity -= split_quantity
	_slots[from_slot] = remainder
	_slots[to_slot] = split
	return {"ok": true}

func consume_definition_quantity(definition_id: String, quantity: int) -> Dictionary:
	var available: int = quantity_of(definition_id)
	if quantity <= 0 or available < quantity: return {"ok": false, "error": "insufficient_quantity", "available": available}
	var remaining: int = quantity
	for index: int in range(_slots.size()):
		var item: ItemInstance = _slots[index]
		if item == null or item.definition_id != definition_id: continue
		var writable: ItemInstance = item.duplicate_instance()
		var consumed: int = mini(writable.quantity, remaining)
		writable.quantity -= consumed
		remaining -= consumed
		_slots[index] = writable if writable.quantity > 0 else null
		if remaining == 0: return {"ok": true}
	return {"ok": false, "error": "insufficient_quantity", "available": available}

func validate(catalog: ItemCatalog) -> PackedStringArray:
	var issues: PackedStringArray = []
	var seen: Dictionary = {}
	for index: int in range(_slots.size()):
		var item: ItemInstance = _slots[index]
		if item == null: continue
		for issue: String in catalog.validate_instance(item): issues.append("slot_%d:%s" % [index, issue])
		if seen.has(item.instance_id_u64): issues.append("duplicate_inventory_instance_id:%s" % item.instance_id_u64)
		seen[item.instance_id_u64] = true
	issues.sort()
	return issues

func _replace_slot_for_equipment(slot: int, item: ItemInstance) -> void:
	if slot >= 0 and slot < _slots.size():
		_slots[slot] = item.duplicate_instance() if item != null else null

func replace_item_at(slot: int, expected_instance_id: String, replacement: ItemInstance, catalog: ItemCatalog) -> Dictionary:
	if slot < 0 or slot >= _slots.size() or _slots[slot] == null: return {"ok": false, "error": "inventory_target_missing"}
	if _slots[slot].instance_id_u64 != expected_instance_id or replacement == null or replacement.instance_id_u64 != expected_instance_id: return {"ok": false, "error": "inventory_target_identity_mismatch"}
	var issues: PackedStringArray = catalog.validate_instance(replacement)
	if not issues.is_empty(): return {"ok": false, "error": "replacement_item_invalid", "issues": issues}
	_slots[slot] = replacement.duplicate_instance()
	return {"ok": true}

func copy_state_from(other: InventoryState) -> void:
	if other == null: return
	_slots = other.get_slots_snapshot()


func to_saved_slots() -> Array[SavedInventorySlot]:
	var saved: Array[SavedInventorySlot] = []
	for index: int in range(_slots.size()):
		var item: ItemInstance = _slots[index]
		if item == null: continue
		var entry: SavedInventorySlot = SavedInventorySlot.new()
		entry.slot = index
		entry.item = item.to_saved_item()
		saved.append(entry)
	return saved

func restore_from_saved_slots(saved_slots: Array[SavedInventorySlot], catalog: ItemCatalog) -> Dictionary:
	if catalog == null: return {"ok": false, "error": "item_catalog_missing"}
	var restored: Array[ItemInstance] = []
	restored.resize(_slots.size())
	var seen_slots: Dictionary = {}
	var seen_ids: Dictionary = {}
	for entry: SavedInventorySlot in saved_slots:
		if entry == null or entry.slot < 0 or entry.slot >= _slots.size(): return {"ok": false, "error": "saved_inventory_slot_out_of_bounds"}
		if seen_slots.has(entry.slot): return {"ok": false, "error": "duplicate_saved_inventory_slot"}
		seen_slots[entry.slot] = true
		var converted: Dictionary = ItemInstance.from_saved_item(entry.item, catalog)
		if not bool(converted.get("ok", false)): return {"ok": false, "error": "saved_inventory_item_invalid", "details": converted}
		var item: ItemInstance = converted["item"] as ItemInstance
		if seen_ids.has(item.instance_id_u64): return {"ok": false, "error": "duplicate_saved_item_instance_id"}
		seen_ids[item.instance_id_u64] = true
		restored[entry.slot] = item
	_slots = restored
	return {"ok": true}
