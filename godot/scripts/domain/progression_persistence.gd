class_name ProgressionPersistence
extends RefCounted

## Typed M2 progression DTO projection and detached restore.

static func capture(runtime: ProgressionRuntime, catalog: PassiveCatalog) -> Dictionary:
	if runtime == null or catalog == null: return {"ok": false, "error": "progression_runtime_or_catalog_missing"}
	var issues: PackedStringArray = runtime.progression.validate(catalog)
	issues.append_array(_validate_paid_ids(runtime.paid_enemy_xp_ids))
	if not issues.is_empty(): return {"ok": false, "error": "progression_invalid", "issues": issues}
	return {"ok": true, "progression": runtime.progression.to_saved_state(), "paid_enemy_xp_ids": runtime.paid_enemy_xp_ids.duplicate()}

static func restore(saved: SaveGameState.SavedProgression, paid_ids: PackedStringArray, catalog: PassiveCatalog) -> Dictionary:
	var progression_result: Dictionary = CharacterProgression.from_saved_state(saved, catalog)
	if not bool(progression_result.get("ok", false)): return progression_result
	var issues: PackedStringArray = _validate_paid_ids(paid_ids)
	if not issues.is_empty(): return {"ok": false, "error": "paid_enemy_xp_ids_invalid", "issues": issues}
	var runtime: ProgressionRuntime = ProgressionRuntime.new()
	runtime.progression = progression_result["progression"] as CharacterProgression
	runtime.paid_enemy_xp_ids = paid_ids.duplicate()
	return {"ok": true, "runtime": runtime}

static func _validate_paid_ids(values: PackedStringArray) -> PackedStringArray:
	var issues: PackedStringArray = []
	var seen: Dictionary = {}
	var sorted_values: PackedStringArray = values.duplicate()
	sorted_values.sort()
	if sorted_values != values: issues.append("paid_enemy_xp_ids_not_canonical_sorted")
	for spawn_id: String in values:
		if not bool(ContentId.parse_for_namespace(spawn_id, "spawn").get("ok", false)): issues.append("invalid_paid_enemy_xp_spawn_id:%s" % spawn_id)
		if seen.has(spawn_id): issues.append("duplicate_paid_enemy_xp_spawn_id:%s" % spawn_id)
		seen[spawn_id] = true
	issues.sort()
	return issues
