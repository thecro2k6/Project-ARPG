class_name ContentDefinition
extends Resource

## Shared authored-content header. Concrete definitions extend this Resource.
## Content IDs remain explicit strings; Godot Resource UIDs are not persistent game identity.

const CURRENT_CONTENT_VERSION: int = 1
const ContentIdScript = preload("res://scripts/domain/content_id.gd")

@export var content_version: int = CURRENT_CONTENT_VERSION
@export var content_id: String = ""
@export var display_name: String = ""

func validate() -> PackedStringArray:
	var issues: PackedStringArray = []
	if content_version != CURRENT_CONTENT_VERSION:
		issues.append("unsupported_content_version:%d:expected:%d" % [content_version, CURRENT_CONTENT_VERSION])
	var id_result: Dictionary = ContentIdScript.parse(content_id)
	if not bool(id_result["ok"]):
		issues.append("invalid_content_id:%s:%s" % [content_id, str(id_result["error"])])
	if display_name.strip_edges().is_empty():
		issues.append("empty_display_name:%s" % content_id)
	return issues
