class_name ItemCatalogValidator
extends RefCounted

## Validates item/modifier definitions and all item-to-modifier references before publication.

static func validate(items: Array[Resource], modifiers: Array[Resource]) -> PackedStringArray:
	var issues: Array[String] = []
	var modifier_by_id: Dictionary = {}
	for index: int in range(modifiers.size()):
		var resource: Resource = modifiers[index]
		if not resource is ModifierDefinition:
			issues.append("modifier_at_index_%d_is_not_modifier_definition" % index)
			continue
		var modifier: ModifierDefinition = resource as ModifierDefinition
		for issue: String in modifier.validate(): issues.append(issue)
		if modifier_by_id.has(modifier.content_id): issues.append("duplicate_modifier_id:%s" % modifier.content_id)
		modifier_by_id[modifier.content_id] = modifier
	var item_ids: Dictionary = {}
	for index: int in range(items.size()):
		var resource: Resource = items[index]
		if not resource is ItemDefinitionResource:
			issues.append("item_at_index_%d_is_not_item_definition" % index)
			continue
		var item: ItemDefinitionResource = resource as ItemDefinitionResource
		for issue: String in item.validate(): issues.append(issue)
		if item_ids.has(item.content_id): issues.append("duplicate_item_id:%s" % item.content_id)
		item_ids[item.content_id] = true
		for modifier_id: String in item.allowed_modifier_ids:
			if not modifier_by_id.has(modifier_id):
				issues.append("item_references_missing_modifier:%s:%s" % [item.content_id, modifier_id])
				continue
			var modifier: ModifierDefinition = modifier_by_id[modifier_id] as ModifierDefinition
			if not modifier.allowed_categories.has(item.category_key()):
				issues.append("item_modifier_category_incompatible:%s:%s" % [item.content_id, modifier_id])
	issues.sort()
	return PackedStringArray(issues)
