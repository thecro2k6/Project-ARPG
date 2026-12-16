class_name SaveRestoreBuilder
extends RefCounted

## Two-phase boundary: decode + validate into a detached candidate; live runtime commit is a later explicit operation.

static func prepare_payload(payload: Dictionary, metadata: Dictionary, registry: ContentRegistry) -> Dictionary:
	var decoded: Dictionary = SaveGameState.from_payload(payload)
	if not bool(decoded.get("ok", false)):
		return {"ok": false, "candidate": null, "issues": decoded.get("issues", PackedStringArray())}
	var state: SaveGameState = decoded["state"] as SaveGameState
	var issues: PackedStringArray = SaveGameStateValidator.validate(state, registry)
	if not issues.is_empty():
		return {"ok": false, "candidate": null, "issues": issues}
	var candidate: SaveRestoreCandidate = SaveRestoreCandidate.new(state, metadata, registry)
	return {"ok": true, "candidate": candidate, "issues": PackedStringArray()}

static func prepare_from_store(path: String, store: SaveStore, registry: ContentRegistry, migrations: Dictionary = {}) -> Dictionary:
	if store == null: return {"ok": false, "candidate": null, "issues": PackedStringArray(["save_store_is_null"])}
	var loaded: Dictionary = store.load_game_state(path, migrations)
	if not bool(loaded.get("ok", false)):
		return {"ok": false, "candidate": null, "issues": loaded.get("issues", PackedStringArray())}
	return prepare_payload((loaded["state"] as SaveGameState).to_payload(), loaded.get("metadata", {}), registry)
