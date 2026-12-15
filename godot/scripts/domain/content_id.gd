class_name ContentId
extends RefCounted

## Stable, engine-independent content identity using the `namespace.name` format.
## Mirrors the legacy domain contract; Node instance IDs and Resource UIDs are not game identity.

const VALID_NAMESPACES: Array[String] = [
	"zone", "skill", "spawn", "enemy", "item", "mod", "loot", "passive",
	"campaign", "tr", "chk", "loc", "obj", "enc", "rew", "boss",
	"boss_attack", "recipe",
]

var _value: String

func _init(value: String) -> void:
	_value = value

static func parse(raw: String) -> Dictionary:
	var error_code: String = _validate(raw)
	if not error_code.is_empty():
		return {"ok": false, "id": null, "error": error_code}
	return {"ok": true, "id": ContentId.new(raw), "error": ""}

static func parse_for_namespace(raw: String, expected_namespace: String) -> Dictionary:
	var result: Dictionary = parse(raw)
	if not bool(result["ok"]):
		return result
	var parsed: ContentId = result["id"] as ContentId
	if parsed.get_namespace() != expected_namespace:
		return {
			"ok": false,
			"id": null,
			"error": "unexpected_namespace:%s:%s" % [expected_namespace, parsed.get_namespace()],
		}
	return result

static func is_known_namespace(value: String) -> bool:
	return VALID_NAMESPACES.has(value)

func as_string() -> String:
	return _value

func get_namespace() -> String:
	return _value.get_slice(".", 0)

func get_name() -> String:
	return _value.get_slice(".", 1)

func _to_string() -> String:
	return _value

static func _validate(raw: String) -> String:
	if raw.is_empty():
		return "empty"
	var separator: int = raw.find(".")
	if separator < 0:
		return "missing_namespace_separator"
	if separator == 0 or separator == raw.length() - 1:
		return "empty_segment"
	var namespace_segment: String = raw.substr(0, separator)
	var local_name: String = raw.substr(separator + 1)
	if not _is_valid_segment(namespace_segment) or not _is_valid_segment(local_name):
		return "invalid_characters"
	return ""

static func _is_valid_segment(segment: String) -> bool:
	if segment.is_empty():
		return false
	for index: int in range(segment.length()):
		var codepoint: int = segment.unicode_at(index)
		var is_lowercase: bool = codepoint >= 97 and codepoint <= 122
		var is_digit: bool = codepoint >= 48 and codepoint <= 57
		if not is_lowercase and not is_digit and codepoint != 95:
			return false
	return true
