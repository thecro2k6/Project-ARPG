class_name CheckpointDefinitionResource
extends ContentDefinition

@export var zone_id: String = ""
@export var position: Vector2 = Vector2.ZERO
@export var interact_radius: float = 2.0

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not bool(ContentId.parse_for_namespace(zone_id, "zone").get("ok", false)): issues.append("invalid_checkpoint_zone:%s" % content_id)
	if not position.is_finite(): issues.append("invalid_checkpoint_position:%s" % content_id)
	if not is_finite(interact_radius) or interact_radius <= 0.0: issues.append("invalid_checkpoint_radius:%s" % content_id)
	return issues
