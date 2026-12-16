class_name Unsigned64Codec
extends RefCounted

## Serializes u64 bit patterns as canonical 16-character lowercase hexadecimal strings.
## This avoids JSON number precision/range loss for values above signed i64 maximum.

static func encode(value: int) -> String:
	var high: int = (value >> 32) & 0xFFFFFFFF
	var low: int = value & 0xFFFFFFFF
	return "%08x%08x" % [high, low]

static func decode(value: String) -> Dictionary:
	if value.length() != 16:
		return {"ok": false, "value": 0, "error": "u64_hex_must_be_16_characters"}
	for index: int in range(value.length()):
		var codepoint: int = value.unicode_at(index)
		var valid_digit: bool = codepoint >= 48 and codepoint <= 57
		var valid_lower_hex: bool = codepoint >= 97 and codepoint <= 102
		if not valid_digit and not valid_lower_hex:
			return {"ok": false, "value": 0, "error": "u64_hex_must_be_lowercase_hex"}
	var high: int = value.substr(0, 8).hex_to_int()
	var low: int = value.substr(8, 8).hex_to_int()
	var decoded: int = (high << 32) | low
	if encode(decoded) != value:
		return {"ok": false, "value": 0, "error": "u64_hex_out_of_range"}
	return {"ok": true, "value": decoded, "error": ""}
