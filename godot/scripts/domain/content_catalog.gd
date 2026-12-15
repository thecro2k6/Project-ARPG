class_name ContentCatalog
extends RefCounted

## Immutable-after-build lookup catalog keyed by stable authored IDs.
## Construction is fail-closed: invalid or duplicate definitions produce no catalog.

const ValidatorScript = preload("res://scripts/domain/content_catalog_validator.gd")

var _definitions: Dictionary

func _init(definitions: Dictionary = {}) -> void:
	_definitions = definitions.duplicate()

func build(definitions: Array[Resource]) -> Dictionary:
	_definitions.clear()
	var issues: PackedStringArray = ValidatorScript.validate(definitions)
	if not issues.is_empty():
		return {"ok": false, "catalog": null, "issues": issues}
	for definition: Resource in definitions:
		_definitions[str(definition.get("content_id"))] = definition
	return {"ok": true, "catalog": self, "issues": PackedStringArray()}

func has_definition(content_id: String) -> bool:
	return _definitions.has(content_id)

func get_definition(content_id: String) -> Resource:
	return _definitions.get(content_id) as Resource

func get_ids() -> PackedStringArray:
	var ids: Array[String] = []
	for key: Variant in _definitions.keys():
		ids.append(str(key))
	ids.sort()
	return PackedStringArray(ids)
