class_name SaveCodec
extends RefCounted

## Strict JSON envelope codec. Gameplay DTOs must encode u64 values as fixed-width hex strings.

static func encode_document(document: SaveDocument) -> Dictionary:
	if document.schema_version != SaveDocument.CURRENT_SCHEMA_VERSION:
		return {"ok": false, "text": "", "issues": PackedStringArray(["save_schema_version_not_current:%d:%d" % [document.schema_version, SaveDocument.CURRENT_SCHEMA_VERSION]])}
	var issues: PackedStringArray = validate_dictionary(document.to_dictionary())
	if not issues.is_empty():
		return {"ok": false, "text": "", "issues": issues}
	return {"ok": true, "text": JSON.stringify(document.to_dictionary(), "\t"), "issues": PackedStringArray()}

static func decode_document(raw_text: String) -> Dictionary:
	var parser: JSON = JSON.new()
	var parse_error: Error = parser.parse(raw_text)
	if parse_error != OK:
		return {
			"ok": false,
			"document": null,
			"issues": PackedStringArray(["json_parse_error:%s:line:%d" % [parser.get_error_message(), parser.get_error_line()]]),
		}
	if not (parser.data is Dictionary):
		return {"ok": false, "document": null, "issues": PackedStringArray(["save_root_must_be_object"])}
	var data: Dictionary = _normalize_json_value(parser.data) as Dictionary
	var issues: PackedStringArray = validate_dictionary(data)
	if not issues.is_empty():
		return {"ok": false, "document": null, "issues": issues}
	return {"ok": true, "document": SaveDocument.from_dictionary(data), "data": data.duplicate(true), "issues": PackedStringArray()}

static func validate_dictionary(value: Dictionary) -> PackedStringArray:
	var issues: Array[String] = []
	for key: Variant in value.keys():
		if not ["format", "schema_version", "metadata", "payload"].has(str(key)):
			issues.append("unknown_save_envelope_field:%s" % str(key))
	if value.get("format", null) != SaveDocument.FORMAT_ID:
		issues.append("unsupported_save_format")
	var version_value: Variant = value.get("schema_version", null)
	if typeof(version_value) != TYPE_INT and typeof(version_value) != TYPE_FLOAT:
		issues.append("missing_or_invalid_schema_version")
	elif float(version_value) != floor(float(version_value)):
		issues.append("missing_or_invalid_schema_version")
	elif int(version_value) < 1:
		issues.append("invalid_schema_version")
	if not (value.get("payload", null) is Dictionary):
		issues.append("save_payload_must_be_object")
	if value.has("metadata") and not (value["metadata"] is Dictionary):
		issues.append("save_metadata_must_be_object")
	if (typeof(version_value) == TYPE_INT or typeof(version_value) == TYPE_FLOAT) and int(version_value) >= 2 and not (value.get("metadata", null) is Dictionary):
		issues.append("save_metadata_required_from_schema_2")
	issues.sort()
	return PackedStringArray(issues)


static func _normalize_json_value(value: Variant) -> Variant:
	if value is Dictionary:
		var normalized: Dictionary = {}
		for key: Variant in value.keys():
			normalized[key] = _normalize_json_value(value[key])
		return normalized
	if value is Array:
		var normalized_array: Array = []
		for entry: Variant in value:
			normalized_array.append(_normalize_json_value(entry))
		return normalized_array
	if typeof(value) == TYPE_FLOAT and is_finite(float(value)):
		var numeric_value: float = float(value)
		if floor(numeric_value) == numeric_value and absf(numeric_value) <= 9007199254740991.0:
			return int(numeric_value)
	return value
