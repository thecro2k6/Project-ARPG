class_name ContentRegistry
extends RefCounted

## Fully validated, read-only lookup snapshot for all currently authored gameplay definitions.

var by_namespace: Dictionary = {}
var issues: PackedStringArray = []

func build(items: Array[Resource], modifiers: Array[Resource], skills: Array[Resource], passives: Array[Resource], enemies: Array[Resource], zones: Array[Resource], encounters: Array[Resource], objectives: Array[Resource], rewards: Array[Resource], campaigns: Array[Resource], loot_tables: Array[Resource], recipes: Array[Resource], bosses: Array[Resource] = [], boss_attacks: Array[Resource] = [], transitions: Array[Resource] = [], checkpoints: Array[Resource] = [], location_triggers: Array[Resource] = []) -> Dictionary:
	by_namespace.clear()
	issues = ContentGraphValidator.validate(items, modifiers, skills, passives, enemies, zones, encounters, objectives, rewards, campaigns, loot_tables, recipes, bosses, boss_attacks, transitions, checkpoints, location_triggers)
	if not issues.is_empty():
		return {"ok": false, "registry": null, "issues": issues}
	var groups: Dictionary = {"item": items, "mod": modifiers, "skill": skills, "passive": passives, "enemy": enemies, "zone": zones, "enc": encounters, "obj": objectives, "rew": rewards, "campaign": campaigns, "loot": loot_tables, "recipe": recipes, "boss": bosses, "boss_attack": boss_attacks, "tr": transitions, "chk": checkpoints, "loc": location_triggers}
	for namespace_key: String in groups.keys():
		var lookup: Dictionary = {}
		for resource: Resource in groups[namespace_key]:
			lookup[(resource as ContentDefinition).content_id] = resource
		by_namespace[namespace_key] = lookup
	return {"ok": true, "registry": self, "issues": PackedStringArray()}

func get_definition(content_id: String) -> Resource:
	var parsed: Dictionary = ContentId.parse(content_id)
	if not bool(parsed.get("ok", false)): return null
	var namespace_key: String = (parsed["id"] as ContentId).get_namespace()
	return (by_namespace.get(namespace_key, {}) as Dictionary).get(content_id) as Resource

func has_definition(content_id: String) -> bool:
	return get_definition(content_id) != null

func get_ids(namespace_key: String) -> PackedStringArray:
	var ids: Array[String] = []
	for content_id: Variant in by_namespace.get(namespace_key, {}).keys(): ids.append(str(content_id))
	ids.sort()
	return PackedStringArray(ids)
