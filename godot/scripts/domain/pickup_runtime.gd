class_name PickupRuntime
extends RefCounted

## Deterministic world-drop placement, encounter roll-once semantics and pickup approach.

const PICKUP_INTERACT_RANGE: float = 2.5
const PICKUP_CLICK_RADIUS: float = 0.65

var _drops: Dictionary = {}
var _processed_spawn_ids: Dictionary = {}
var pending_target_id: String = ""

func spawn_drop(item: ItemInstance, origin: Vector2, grid: NavGrid2D, catalog: ItemCatalog, drop_index: int = 0, zone_id: String = "") -> Dictionary:
	if item == null or grid == null or catalog == null or not origin.is_finite(): return {"ok": false, "error": "pickup_spawn_input_invalid"}
	var issues: PackedStringArray = catalog.validate_instance(item)
	if not issues.is_empty(): return {"ok": false, "error": "pickup_item_invalid", "issues": issues}
	if _drops.has(item.instance_id_u64): return {"ok": false, "error": "duplicate_world_item_instance"}
	var desired: Vector2 = _drop_candidate(origin, drop_index)
	var resolved: Dictionary = grid.resolve_destination(origin, desired)
	if not bool(resolved.get("ok", false)):
		resolved = grid.resolve_destination(origin, origin)
	if not bool(resolved.get("ok", false)): return {"ok": false, "error": "no_walkable_drop_position"}
	var drop: WorldItemDrop = WorldItemDrop.new()
	drop.item = item.duplicate_instance()
	drop.position = resolved["point"]
	drop.zone_id = zone_id
	_drops[item.instance_id_u64] = drop
	return {"ok": true, "drop": drop.duplicate_drop()}

func roll_encounter_drops(spawn_id: String, encounter_seed: int, spawn_index: int, table: LootTableDefinitionResource, origin: Vector2, grid: NavGrid2D, catalog: ItemCatalog, id_generator: ItemInstanceIdGenerator, zone_id: String = "") -> Dictionary:
	if not bool(ContentId.parse_for_namespace(spawn_id, "spawn").get("ok", false)):
		return {"ok": false, "error": "invalid_spawn_id", "drops": []}
	if _processed_spawn_ids.has(spawn_id):
		return {"ok": true, "duplicate": true, "drops": []}
	var seed: int = LootRuntime.encounter_drop_seed(encounter_seed, spawn_index)
	var rolled: Dictionary = LootRuntime.roll_table(table, catalog, id_generator, seed)
	if not bool(rolled.get("ok", false)): return rolled
	var pending_drops: Array[WorldItemDrop] = []
	var pending_ids: Dictionary = {}
	for index: int in range(rolled["drops"].size()):
		var item: ItemInstance = rolled["drops"][index] as ItemInstance
		if item == null or not catalog.validate_instance(item).is_empty() or _drops.has(item.instance_id_u64) or pending_ids.has(item.instance_id_u64):
			return {"ok": false, "error": "generated_world_drop_invalid", "drops": []}
		var desired: Vector2 = _drop_candidate(origin, index)
		var resolved: Dictionary = grid.resolve_destination(origin, desired)
		if not bool(resolved.get("ok", false)): resolved = grid.resolve_destination(origin, origin)
		if not bool(resolved.get("ok", false)): return {"ok": false, "error": "no_walkable_drop_position", "drops": []}
		var drop: WorldItemDrop = WorldItemDrop.new()
		drop.item = item.duplicate_instance()
		drop.position = resolved["point"]
		drop.zone_id = zone_id
		pending_drops.append(drop)
		pending_ids[item.instance_id_u64] = true
	for drop: WorldItemDrop in pending_drops:
		_drops[drop.item.instance_id_u64] = drop
	_processed_spawn_ids[spawn_id] = true
	return {"ok": true, "duplicate": false, "drops": pending_drops}

func request_pickup(instance_id: String, player_position: Vector2, approach_if_far: bool = true, zone_id: String = "") -> Dictionary:
	if not player_position.is_finite(): return {"ok": false, "error": "invalid_player_position"}
	var drop: WorldItemDrop = _drops.get(instance_id) as WorldItemDrop
	if drop == null: return {"ok": false, "error": "world_drop_not_found"}
	if not zone_id.is_empty() and drop.zone_id != zone_id: return {"ok": false, "error": "world_drop_wrong_zone"}
	if player_position.distance_to(drop.position) <= PICKUP_INTERACT_RANGE:
		pending_target_id = instance_id
		return {"ok": true, "status": "ready"}
	if not approach_if_far: return {"ok": false, "error": "pickup_out_of_range"}
	pending_target_id = instance_id
	return {"ok": true, "status": "approaching", "destination": drop.position}

func request_nearest(player_position: Vector2, zone_id: String = "") -> Dictionary:
	if not player_position.is_finite(): return {"ok": false, "error": "invalid_player_position"}
	var best_id: String = ""
	var best_distance: float = INF
	for instance_id: String in _drops:
		var drop: WorldItemDrop = _drops[instance_id]
		if not zone_id.is_empty() and drop.zone_id != zone_id: continue
		var distance: float = player_position.distance_to(drop.position)
		if distance > PICKUP_INTERACT_RANGE: continue
		if distance + 0.0001 < best_distance or (absf(distance - best_distance) <= 0.0001 and (best_id.is_empty() or instance_id < best_id)):
			best_id = instance_id
			best_distance = distance
	if best_id.is_empty(): return {"ok": false, "error": "no_pickup_in_range"}
	pending_target_id = best_id
	return {"ok": true, "status": "ready", "instance_id_u64": best_id}

func request_click(world_position: Vector2, player_position: Vector2, approach_if_far: bool = true, zone_id: String = "") -> Dictionary:
	if not world_position.is_finite(): return {"ok": false, "error": "invalid_click_position"}
	var best_id: String = ""
	var best_distance: float = INF
	for instance_id: String in _drops:
		var drop: WorldItemDrop = _drops[instance_id]
		if not zone_id.is_empty() and drop.zone_id != zone_id: continue
		var distance: float = world_position.distance_to(drop.position)
		if distance > PICKUP_CLICK_RADIUS: continue
		if distance + 0.0001 < best_distance or (absf(distance - best_distance) <= 0.0001 and (best_id.is_empty() or instance_id < best_id)):
			best_id = instance_id
			best_distance = distance
	if best_id.is_empty(): return {"ok": false, "error": "no_drop_at_click_position"}
	return request_pickup(best_id, player_position, approach_if_far, zone_id)

func step(player_position: Vector2, inventory: InventoryState, catalog: ItemCatalog, zone_id: String = "") -> Dictionary:
	if pending_target_id.is_empty(): return {"ok": true, "status": "idle"}
	var drop: WorldItemDrop = _drops.get(pending_target_id) as WorldItemDrop
	if drop == null:
		pending_target_id = ""
		return {"ok": false, "error": "pending_drop_missing"}
	if not zone_id.is_empty() and drop.zone_id != zone_id:
		pending_target_id = ""
		return {"ok": false, "error": "pending_drop_wrong_zone"}
	if not player_position.is_finite() or player_position.distance_to(drop.position) > PICKUP_INTERACT_RANGE:
		return {"ok": true, "status": "approaching", "destination": drop.position}
	var added: Dictionary = inventory.add_item(drop.item, catalog)
	if not bool(added.get("ok", false)):
		return {"ok": false, "status": "inventory_rejected", "error": added.get("error", "inventory_rejected"), "drop_retained": true}
	var collected_id: String = pending_target_id
	_drops.erase(collected_id)
	pending_target_id = ""
	return {"ok": true, "status": "collected", "instance_id_u64": collected_id, "inventory_slot": added.get("slot", -1)}

func get_drop(instance_id: String) -> WorldItemDrop:
	var drop: WorldItemDrop = _drops.get(instance_id) as WorldItemDrop
	return drop.duplicate_drop() if drop != null else null

func get_drops_snapshot(zone_id: String = "") -> Array[WorldItemDrop]:
	var result: Array[WorldItemDrop] = []
	var ids: Array[String] = []
	for instance_id: Variant in _drops.keys(): ids.append(str(instance_id))
	ids.sort()
	for instance_id: String in ids:
		var drop: WorldItemDrop = _drops[instance_id] as WorldItemDrop
		if not zone_id.is_empty() and drop.zone_id != zone_id: continue
		result.append(drop.duplicate_drop())
	return result

func remove_drop(instance_id: String) -> bool:
	if not _drops.has(instance_id): return false
	_drops.erase(instance_id)
	if pending_target_id == instance_id: pending_target_id = ""
	return true

func clear_zone_drops() -> void:
	_drops.clear()
	pending_target_id = ""

func has_processed_spawn(spawn_id: String) -> bool:
	return _processed_spawn_ids.has(spawn_id)

func _drop_candidate(origin: Vector2, drop_index: int) -> Vector2:
	var angle: float = float(drop_index) * 2.1
	var radius: float = 0.55 + float(drop_index % 3) * 0.25
	return origin + Vector2(cos(angle), sin(angle)) * radius
