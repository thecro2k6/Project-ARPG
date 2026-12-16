class_name LootTableDefinitionResource
extends ContentDefinition

@export_range(0, 1000000, 1) var no_drop_weight: int = 0
@export_range(1, 20, 1) var minimum_rolls: int = 1
@export_range(1, 20, 1) var maximum_rolls: int = 1
@export var item_ids: Array[String] = []
@export var weights: Array[int] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if minimum_rolls < 1 or maximum_rolls < minimum_rolls: issues.append("invalid_loot_roll_bounds:%s" % content_id)
	if item_ids.size() != weights.size(): issues.append("loot_item_weight_length_mismatch:%s" % content_id)
	for index: int in range(item_ids.size()):
		if not bool(ContentId.parse_for_namespace(item_ids[index], "item").get("ok", false)): issues.append("invalid_loot_item:%s:%s" % [content_id, item_ids[index]])
		if index < weights.size() and weights[index] < 1: issues.append("invalid_loot_weight:%s:%d" % [content_id, index])
	return issues
