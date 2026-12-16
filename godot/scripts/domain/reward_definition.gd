class_name RewardDefinitionResource
extends ContentDefinition

@export var experience: int = 0
@export var item_ids: Array[String] = []
@export var item_quantities: Array[int] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if experience < 0: issues.append("reward_experience_negative:%s" % content_id)
	if item_ids.size() != item_quantities.size(): issues.append("reward_item_quantity_length_mismatch:%s" % content_id)
	for index: int in range(item_ids.size()):
		if not bool(ContentId.parse_for_namespace(item_ids[index], "item").get("ok", false)): issues.append("invalid_reward_item:%s:%s" % [content_id, item_ids[index]])
		if index < item_quantities.size() and item_quantities[index] < 1: issues.append("invalid_reward_item_quantity:%s:%d" % [content_id, index])
	return issues
