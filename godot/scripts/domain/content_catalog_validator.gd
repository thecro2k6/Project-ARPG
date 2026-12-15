class_name ContentCatalogValidator
extends RefCounted

## Deterministic validation for common authored-content headers.
## Domain-specific cross-reference checks belong to concrete catalog validators.

static func validate(definitions: Array[Resource]) -> PackedStringArray:
	var issues: Array[String] = []
	var seen_ids: Dictionary = {}
	for index: int in range(definitions.size()):
		var definition: Resource = definitions[index]
		if definition == null:
			issues.append("definition_at_index_%d_is_null" % index)
			continue
		if not (definition is ContentDefinition):
			issues.append("definition_at_index_%d_is_not_content_definition" % index)
			continue
		var content_definition: ContentDefinition = definition as ContentDefinition
		var content_id: String = content_definition.content_id
		var definition_issues: PackedStringArray = content_definition.validate()
		for issue: String in definition_issues:
			issues.append("%s:%s" % [content_id, issue])
		if not content_id.is_empty():
			if seen_ids.has(content_id):
				issues.append("duplicate_content_id:%s" % content_id)
			else:
				seen_ids[content_id] = index
	issues.sort()
	return PackedStringArray(issues)
