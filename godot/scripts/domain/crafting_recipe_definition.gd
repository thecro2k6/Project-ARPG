class_name CraftingRecipeDefinitionResource
extends ContentDefinition

@export var material_item_id: String = ""
@export_range(1, 100000, 1) var normal_to_magic_cost: int = 1
@export_range(1, 100000, 1) var magic_to_rare_cost: int = 1
@export var allowed_categories: Array[String] = ["weapon", "armor", "trinket"]

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not bool(ContentId.parse_for_namespace(material_item_id, "item").get("ok", false)): issues.append("invalid_recipe_material:%s" % content_id)
	if normal_to_magic_cost < 1 or magic_to_rare_cost < 1: issues.append("recipe_cost_must_be_positive:%s" % content_id)
	if allowed_categories.is_empty(): issues.append("recipe_requires_item_category:%s" % content_id)
	var seen_categories: Dictionary = {}
	for category: String in allowed_categories:
		if not ["weapon", "armor", "trinket"].has(category): issues.append("invalid_recipe_category:%s:%s" % [content_id, category])
		if seen_categories.has(category): issues.append("duplicate_recipe_category:%s:%s" % [content_id, category])
		seen_categories[category] = true
	return issues
