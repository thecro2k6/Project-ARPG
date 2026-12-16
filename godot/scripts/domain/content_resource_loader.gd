class_name ContentResourceLoader
extends RefCounted

## Deterministic, fail-closed loader for inspector-authored Godot Resource definitions.
## Directory names are storage conventions; stable ContentIds remain the game identity.

const DIRECTORY_BY_NAMESPACE: Dictionary = {
	"item": "items", "mod": "modifiers", "skill": "skills", "passive": "passives",
	"enemy": "enemies", "zone": "zones", "enc": "encounters", "obj": "objectives",
	"rew": "rewards", "campaign": "campaigns", "loot": "loot_tables", "recipe": "recipes",
	"boss": "bosses", "boss_attack": "boss_attacks", "tr": "transitions",
	"chk": "checkpoints", "loc": "location_triggers",
}

func load_registry(root_path: String = "res://resources/definitions", required_namespaces: PackedStringArray = []) -> Dictionary:
	var root: DirAccess = DirAccess.open(root_path)
	if root == null:
		return _failure(["content_root_not_found:%s" % root_path])
	var required: Dictionary = {}
	var issues: Array[String] = []
	for namespace_key: String in required_namespaces:
		if not DIRECTORY_BY_NAMESPACE.has(namespace_key):
			issues.append("unknown_required_content_namespace:%s" % namespace_key)
		else:
			required[namespace_key] = true
	var groups: Dictionary = {}
	for namespace_key: String in DIRECTORY_BY_NAMESPACE.keys():
		var directory_path: String = root_path.path_join(str(DIRECTORY_BY_NAMESPACE[namespace_key]))
		var directory: DirAccess = DirAccess.open(directory_path)
		var resources: Array[Resource] = []
		if directory == null:
			if required.has(namespace_key): issues.append("required_content_directory_missing:%s" % directory_path)
			groups[namespace_key] = resources
			continue
		var filenames: PackedStringArray = directory.get_files()
		filenames.sort()
		for filename: String in filenames:
			if filename.begins_with("."): continue
			var extension: String = filename.get_extension().to_lower()
			if not ["tres", "res"].has(extension): continue
			var resource_path: String = directory_path.path_join(filename)
			var resource: Resource = ResourceLoader.load(resource_path) as Resource
			if resource == null:
				issues.append("content_resource_load_failed:%s" % resource_path)
			else:
				resources.append(resource)
		groups[namespace_key] = resources
	if not issues.is_empty(): return _failure(issues)
	var registry: ContentRegistry = ContentRegistry.new()
	var built: Dictionary = registry.build(
		groups["item"], groups["mod"], groups["skill"], groups["passive"], groups["enemy"],
		groups["zone"], groups["enc"], groups["obj"], groups["rew"], groups["campaign"],
		groups["loot"], groups["recipe"], groups["boss"], groups["boss_attack"],
		groups["tr"], groups["chk"], groups["loc"]
	)
	if not bool(built.get("ok", false)):
		return {"ok": false, "registry": null, "issues": built.get("issues", PackedStringArray())}
	return {"ok": true, "registry": registry, "issues": PackedStringArray()}

func _failure(values: Array[String]) -> Dictionary:
	values.sort()
	return {"ok": false, "registry": null, "issues": PackedStringArray(values)}
