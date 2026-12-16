class_name ZoneTransitionDefinitionResource
extends ContentDefinition

@export var source_zone_id: String = ""
@export var position: Vector2 = Vector2.ZERO
@export var interact_radius: float = 2.0
@export var destination_zone_id: String = ""
@export var arrival_point: Vector2 = Vector2.ZERO
@export var required_objective_id: String = ""

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not bool(ContentId.parse_for_namespace(source_zone_id, "zone").get("ok", false)): issues.append("invalid_transition_source_zone:%s" % content_id)
	if not bool(ContentId.parse_for_namespace(destination_zone_id, "zone").get("ok", false)): issues.append("invalid_transition_destination_zone:%s" % content_id)
	if not position.is_finite() or not arrival_point.is_finite(): issues.append("invalid_transition_position:%s" % content_id)
	if not is_finite(interact_radius) or interact_radius <= 0.0: issues.append("invalid_transition_interact_radius:%s" % content_id)
	if not required_objective_id.is_empty() and not bool(ContentId.parse_for_namespace(required_objective_id, "obj").get("ok", false)): issues.append("invalid_transition_required_objective:%s" % content_id)
	if source_zone_id == destination_zone_id: issues.append("transition_source_equals_destination:%s" % content_id)
	return issues
