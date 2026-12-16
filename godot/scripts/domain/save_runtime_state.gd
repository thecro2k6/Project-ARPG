class_name SaveRuntimeState
extends RefCounted

## Domain-level live-state holder with an optimistic, all-or-nothing restore commit.
## Public reads return detached copies; mutations must pass through commit_candidate().
## Scene integration must project an accepted snapshot into Nodes as a separate step.

var _state: SaveGameState
var _revision: int = 0

var state: SaveGameState:
	get:
		return _clone_state(_state)

var revision: int:
	get:
		return _revision

func initialize(initial_state: SaveGameState, registry: ContentRegistry) -> Dictionary:
	if _state != null: return _failure("runtime_state_already_initialized")
	var issues: PackedStringArray = SaveGameStateValidator.validate(initial_state, registry)
	if not issues.is_empty(): return {"ok": false, "issues": issues}
	var cloned: Dictionary = SaveGameState.from_payload(initial_state.to_payload())
	if not bool(cloned.get("ok", false)): return {"ok": false, "issues": cloned.get("issues", PackedStringArray())}
	_state = cloned["state"] as SaveGameState
	_revision = 0
	return {"ok": true, "revision": _revision, "issues": PackedStringArray()}

func commit_candidate(candidate: SaveRestoreCandidate, registry: ContentRegistry, expected_revision: int) -> Dictionary:
	if _state == null: return _failure("runtime_state_not_initialized")
	if expected_revision != _revision: return _failure("runtime_state_revision_conflict")
	if candidate == null or not candidate.matches_registry(registry): return _failure("restore_candidate_registry_mismatch")
	var issues: PackedStringArray = SaveGameStateValidator.validate(candidate.state, registry)
	if not issues.is_empty(): return {"ok": false, "issues": issues}
	var cloned: Dictionary = SaveGameState.from_payload(candidate.state.to_payload())
	if not bool(cloned.get("ok", false)): return {"ok": false, "issues": cloned.get("issues", PackedStringArray())}
	# Single reference swap is the commit point. All validation and allocation happened above.
	_state = cloned["state"] as SaveGameState
	_revision += 1
	return {"ok": true, "revision": _revision, "issues": PackedStringArray()}

func _clone_state(source: SaveGameState) -> SaveGameState:
	if source == null: return null
	var decoded: Dictionary = SaveGameState.from_payload(source.to_payload())
	return decoded["state"] as SaveGameState if bool(decoded.get("ok", false)) else null

func _failure(code: String) -> Dictionary:
	return {"ok": false, "issues": PackedStringArray([code])}
