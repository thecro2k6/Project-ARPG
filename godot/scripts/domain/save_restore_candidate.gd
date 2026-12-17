class_name SaveRestoreCandidate
extends RefCounted

## Validated detached restore input. It owns a snapshot and never references live Nodes.

var state: SaveGameState
var metadata: Dictionary = {}
var registry_ids: Dictionary = {}

func _init(candidate_state: SaveGameState, save_metadata: Dictionary, registry: ContentRegistry) -> void:
	if candidate_state != null and candidate_state.validate().is_empty():
		var decoded: Dictionary = SaveGameState.from_payload(candidate_state.to_payload())
		if bool(decoded.get("ok", false)):
			state = decoded["state"] as SaveGameState
	metadata = save_metadata.duplicate(true)
	if registry != null:
		for namespace_key: String in registry.get_namespace_keys():
			registry_ids[namespace_key] = registry.get_ids(namespace_key)

func is_valid() -> bool:
	return state != null and not registry_ids.is_empty()

func matches_registry(registry: ContentRegistry) -> bool:
	if not is_valid() or registry == null: return false
	if registry_ids.size() != registry.get_namespace_count(): return false
	for namespace_key: String in registry_ids.keys():
		if not registry.get_namespace_keys().has(namespace_key): return false
		if registry_ids[namespace_key] != registry.get_ids(namespace_key): return false
	return true
