class_name ItemDefinitionResource
extends ContentDefinition

## Authored item template. Cross-references to modifiers are checked by ItemCatalogValidator.

enum Category { WEAPON, ARMOR, TRINKET, SUPPLY }

@export var category: Category = Category.SUPPLY
@export_range(1, 999, 1) var max_stack: int = 1
@export var allowed_modifier_ids: Array[String] = []
@export var implicit_modifiers: Array[StatModifierResource] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if max_stack < 1:
		issues.append("item_max_stack_must_be_positive:%s" % content_id)
	if category != Category.SUPPLY and max_stack != 1:
		issues.append("equippable_item_stack_must_be_one:%s" % content_id)
	if category == Category.SUPPLY and (not allowed_modifier_ids.is_empty() or not implicit_modifiers.is_empty()):
		issues.append("supply_item_cannot_have_modifiers:%s" % content_id)
	for modifier: StatModifierResource in implicit_modifiers:
		if modifier == null: issues.append("item_implicit_modifier_missing:%s" % content_id)
		else: issues.append_array(modifier.validate())
	var seen: Dictionary = {}
	for modifier_id: String in allowed_modifier_ids:
		if not bool(ContentId.parse_for_namespace(modifier_id, "mod").get("ok", false)):
			issues.append("invalid_item_modifier_id:%s:%s" % [content_id, modifier_id])
		if seen.has(modifier_id):
			issues.append("duplicate_item_modifier_reference:%s:%s" % [content_id, modifier_id])
		seen[modifier_id] = true
	return issues

func category_key() -> String:
	return ["weapon", "armor", "trinket", "supply"][category]
