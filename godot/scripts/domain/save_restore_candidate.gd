class_name SaveRestoreCandidate
extends RefCounted

## Validated, detached restore input. It contains no live Node/ECS references and cannot apply itself.

var state: SaveGameState
var metadata: Dictionary = {}
var registry_ids: Dictionary = {}

func _init(candidate_state: SaveGameState, save_metadata: Dictionary, registry: ContentRegistry) -> void:
	state = candidate_state
	metadata = save_metadata.duplicate(true)
	for namespace_key: String in registry.by_namespace.keys():
		registry_ids[namespace_key] = registry.get_ids(namespace_key)

func is_valid() -> bool:
	return state != null and not registry_ids.is_empty()
