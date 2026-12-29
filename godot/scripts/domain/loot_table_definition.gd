class_name LootTableDefinitionResource
extends ContentDefinition

@export_range(0, 1000000, 1) var no_drop_weight: int = 0
@export_range(1, 20, 1) var minimum_rolls: int = 1
@export_range(1, 20, 1) var maximum_rolls: int = 1
@export var item_ids: Array[String] = []
@export var weights: Array[int] = []
@export var minimum_quantities: Array[int] = []
@export var maximum_quantities: Array[int] = []
@export var normal_rarity_weights: Array[int] = []
@export var magic_rarity_weights: Array[int] = []
@export var rare_rarity_weights: Array[int] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if minimum_rolls < 1 or maximum_rolls < minimum_rolls: issues.append("invalid_loot_roll_bounds:%s" % content_id)
	if item_ids.size() != weights.size(): issues.append("loot_item_weight_length_mismatch:%s" % content_id)
	for pair: Array in [["minimum_quantities", minimum_quantities], ["maximum_quantities", maximum_quantities], ["normal_rarity_weights", normal_rarity_weights], ["magic_rarity_weights", magic_rarity_weights], ["rare_rarity_weights", rare_rarity_weights]]:
		if not pair[1].is_empty() and pair[1].size() != item_ids.size(): issues.append("loot_%s_length_mismatch:%s" % [pair[0], content_id])
	for index: int in range(item_ids.size()):
		if not bool(ContentId.parse_for_namespace(item_ids[index], "item").get("ok", false)): issues.append("invalid_loot_item:%s:%s" % [content_id, item_ids[index]])
		if index < weights.size() and weights[index] < 1: issues.append("invalid_loot_weight:%s:%d" % [content_id, index])
		var min_quantity: int = minimum_quantities[index] if index < minimum_quantities.size() else 1
		var max_quantity: int = maximum_quantities[index] if index < maximum_quantities.size() else min_quantity
		if min_quantity < 1 or max_quantity < min_quantity: issues.append("invalid_loot_quantity_range:%s:%d" % [content_id, index])
		var rarity_total: int = (normal_rarity_weights[index] if index < normal_rarity_weights.size() else 100) + (magic_rarity_weights[index] if index < magic_rarity_weights.size() else 0) + (rare_rarity_weights[index] if index < rare_rarity_weights.size() else 0)
		if rarity_total <= 0: issues.append("invalid_loot_rarity_weights:%s:%d" % [content_id, index])
	return issues
