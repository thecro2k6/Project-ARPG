class_name ObjectiveDefinitionResource
extends ContentDefinition

@export_multiline var description: String = ""
@export var prerequisite_ids: Array[String] = []
@export var requirement_kind: String = "encounter_cleared"
@export var target_id: String = ""
@export var reward_id: String = ""

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if description.strip_edges().is_empty(): issues.append("objective_description_empty:%s" % content_id)
	if not ["encounter_cleared", "enemy_spawn_defeated", "checkpoint_activated", "item_acquired", "zone_reached", "boss_defeated", "location_reached"].has(requirement_kind): issues.append("invalid_objective_requirement:%s" % content_id)
	var expected_namespace: String = {"encounter_cleared": "enc", "enemy_spawn_defeated": "spawn", "checkpoint_activated": "chk", "item_acquired": "item", "zone_reached": "zone", "boss_defeated": "boss", "location_reached": "loc"}.get(requirement_kind, "")
	if not bool(ContentId.parse_for_namespace(target_id, expected_namespace).get("ok", false)): issues.append("invalid_objective_target:%s" % content_id)
	for prerequisite: String in prerequisite_ids:
		if not bool(ContentId.parse_for_namespace(prerequisite, "obj").get("ok", false)): issues.append("invalid_objective_prerequisite:%s:%s" % [content_id, prerequisite])
		if prerequisite == content_id: issues.append("objective_self_prerequisite:%s" % content_id)
	if not reward_id.is_empty() and not bool(ContentId.parse_for_namespace(reward_id, "rew").get("ok", false)): issues.append("invalid_objective_reward:%s" % content_id)
	return issues
