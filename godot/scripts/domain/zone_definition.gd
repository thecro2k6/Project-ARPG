class_name ZoneDefinitionResource
extends ContentDefinition

@export var recommended_level: int = 1
@export var default_entry: Vector2 = Vector2.ZERO
@export var navigation: ZoneNavigationDefinitionResource
@export var connected_zone_ids: Array[String] = []
@export var enemy_ids: Array[String] = []
@export var boss_ids: Array[String] = []
@export var encounter_ids: Array[String] = []
@export var objective_ids: Array[String] = []
@export var checkpoint_ids: Array[String] = []
@export var transition_ids: Array[String] = []
@export var location_trigger_ids: Array[String] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if recommended_level < 1 or recommended_level > 100: issues.append("zone_recommended_level_out_of_range:%s" % content_id)
	if not default_entry.is_finite(): issues.append("zone_default_entry_invalid:%s" % content_id)
	if navigation != null: issues.append_array(navigation.validate())
	_validate_refs(connected_zone_ids, "zone", "connected_zone", issues)
	_validate_refs(enemy_ids, "enemy", "enemy", issues)
	_validate_refs(boss_ids, "boss", "boss", issues)
	_validate_refs(encounter_ids, "enc", "encounter", issues)
	_validate_refs(objective_ids, "obj", "objective", issues)
	_validate_refs(checkpoint_ids, "chk", "checkpoint", issues)
	_validate_refs(transition_ids, "tr", "transition", issues)
	_validate_refs(location_trigger_ids, "loc", "location_trigger", issues)
	if connected_zone_ids.has(content_id): issues.append("zone_cannot_connect_to_itself:%s" % content_id)
	return issues

func _validate_refs(values: Array[String], namespace_key: String, label: String, issues: PackedStringArray) -> void:
	var seen: Dictionary = {}
	for value: String in values:
		if not bool(ContentId.parse_for_namespace(value, namespace_key).get("ok", false)): issues.append("invalid_%s_reference:%s:%s" % [label, content_id, value])
		if seen.has(value): issues.append("duplicate_%s_reference:%s:%s" % [label, content_id, value])
		seen[value] = true
