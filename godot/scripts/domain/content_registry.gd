class_name ContentRegistry
extends RefCounted

## Validated content snapshot. Internal indexes are encapsulated; callers only receive deep copies.

var _by_namespace: Dictionary = {}
var _issues: PackedStringArray = []

func build(items: Array[Resource], modifiers: Array[Resource], skills: Array[Resource], passives: Array[Resource], enemies: Array[Resource], zones: Array[Resource], encounters: Array[Resource], objectives: Array[Resource], rewards: Array[Resource], campaigns: Array[Resource], loot_tables: Array[Resource], recipes: Array[Resource], bosses: Array[Resource] = [], boss_attacks: Array[Resource] = [], transitions: Array[Resource] = [], checkpoints: Array[Resource] = [], location_triggers: Array[Resource] = []) -> Dictionary:
	_by_namespace.clear()
	_issues = ContentGraphValidator.validate(items, modifiers, skills, passives, enemies, zones, encounters, objectives, rewards, campaigns, loot_tables, recipes, bosses, boss_attacks, transitions, checkpoints, location_triggers)
	if not _issues.is_empty():
		return {"ok": false, "registry": null, "issues": get_issues()}
	var groups: Dictionary = {"item": items, "mod": modifiers, "skill": skills, "passive": passives, "enemy": enemies, "zone": zones, "enc": encounters, "obj": objectives, "rew": rewards, "campaign": campaigns, "loot": loot_tables, "recipe": recipes, "boss": bosses, "boss_attack": boss_attacks, "tr": transitions, "chk": checkpoints, "loc": location_triggers}
	for namespace_key: String in groups.keys():
		var lookup: Dictionary = {}
		for resource: Resource in groups[namespace_key]:
			var definition: ContentDefinition = resource as ContentDefinition
			lookup[definition.content_id] = definition.duplicate(true)
		_by_namespace[namespace_key] = lookup
	return {"ok": true, "registry": self, "issues": PackedStringArray()}

func get_definition(content_id: String) -> Resource:
	var parsed: Dictionary = ContentId.parse(content_id)
	if not bool(parsed.get("ok", false)): return null
	var namespace_key: String = (parsed["id"] as ContentId).get_namespace()
	var definition: Resource = (_by_namespace.get(namespace_key, {}) as Dictionary).get(content_id) as Resource
	return definition.duplicate(true) if definition != null else null

func has_definition(content_id: String) -> bool:
	var parsed: Dictionary = ContentId.parse(content_id)
	if not bool(parsed.get("ok", false)): return false
	var namespace_key: String = (parsed["id"] as ContentId).get_namespace()
	return (_by_namespace.get(namespace_key, {}) as Dictionary).has(content_id)

func get_ids(namespace_key: String) -> PackedStringArray:
	var ids: Array[String] = []
	for content_id: Variant in _by_namespace.get(namespace_key, {}).keys(): ids.append(str(content_id))
	ids.sort()
	return PackedStringArray(ids)

func get_namespace_keys() -> PackedStringArray:
	var keys: Array[String] = []
	for namespace_key: Variant in _by_namespace.keys(): keys.append(str(namespace_key))
	keys.sort()
	return PackedStringArray(keys)

func get_namespace_count() -> int:
	return _by_namespace.size()

func get_issues() -> PackedStringArray:
	return _issues.duplicate()
