class_name CombatTargetSelection
extends RefCounted

## Explicit target selection state. Selection never dispatches or starts an attack.

var selected_target_id: String = ""

func select(target_id: String, target_alive: bool, targetable: bool = true) -> bool:
	var valid_target: bool = bool(ContentId.parse_for_namespace(target_id, "enemy").get("ok", false)) or bool(ContentId.parse_for_namespace(target_id, "boss").get("ok", false)) or bool(ContentId.parse_for_namespace(target_id, "spawn").get("ok", false))
	if not target_alive or not targetable or not valid_target:
		return false
	selected_target_id = target_id
	return true

func clear() -> void:
	selected_target_id = ""

func has_selection() -> bool:
	return not selected_target_id.is_empty()

func is_selected(target_id: String) -> bool:
	return has_selection() and selected_target_id == target_id
