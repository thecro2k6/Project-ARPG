class_name PassiveDefinitionResource
extends ContentDefinition

@export_multiline var description: String = ""
@export_range(1, 10, 1) var point_cost: int = 1
@export var prerequisite_ids: Array[String] = []
@export var modifiers: Array[Dictionary] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if description.strip_edges().is_empty(): issues.append("passive_description_empty:%s" % content_id)
	if point_cost < 1 or point_cost > 10: issues.append("passive_point_cost_out_of_range:%s" % content_id)
	if modifiers.is_empty(): issues.append("passive_requires_stat_modifier:%s" % content_id)
	_validate_ids(prerequisite_ids, "passive", "prerequisite", issues)
	if prerequisite_ids.has(content_id): issues.append("passive_self_prerequisite:%s" % content_id)
	for index: int in range(modifiers.size()):
		var modifier: Dictionary = modifiers[index]
		if modifier.size() != 2 or not modifier.has("stat") or not modifier.has("value"):
			issues.append("invalid_passive_modifier_shape:%s:%d" % [content_id, index])
			continue
		var stat_value: Variant = modifier["stat"]
		var value: Variant = modifier["value"]
		if not stat_value is String or not ModifierDefinition.is_valid_stat_key(stat_value):
			issues.append("invalid_passive_modifier_stat:%s:%d" % [content_id, index])
		if typeof(value) not in [TYPE_INT, TYPE_FLOAT] or not is_finite(float(value)):
			issues.append("invalid_passive_modifier_value:%s:%d" % [content_id, index])
	return issues

func _validate_ids(values: Array[String], namespace_key: String, label: String, issues: PackedStringArray) -> void:
	var seen: Dictionary = {}
	for value: String in values:
		if not bool(ContentId.parse_for_namespace(value, namespace_key).get("ok", false)): issues.append("invalid_%s_id:%s:%s" % [label, content_id, value])
		if seen.has(value): issues.append("duplicate_%s_id:%s:%s" % [label, content_id, value])
		seen[value] = true
