class_name ItemInstanceIdGenerator
extends RefCounted

## Monotonic unsigned 64-bit item ID generator backed by canonical hexadecimal strings.

var next_id_u64: String = "0000000000000001"

func initialize(next_id: String) -> bool:
	var decoded: Dictionary = Unsigned64Codec.decode(next_id)
	if not bool(decoded.get("ok", false)) or next_id == "0000000000000000":
		return false
	next_id_u64 = next_id
	return true

func allocate() -> Dictionary:
	var decoded: Dictionary = Unsigned64Codec.decode(next_id_u64)
	if not bool(decoded.get("ok", false)) or next_id_u64 == "0000000000000000":
		return {"ok": false, "error": "invalid_next_item_id"}
	var issued: String = next_id_u64
	var next_value: String = _increment_hex(next_id_u64)
	if next_value.is_empty():
		return {"ok": false, "error": "item_instance_id_exhausted"}
	next_id_u64 = next_value
	return {"ok": true, "instance_id_u64": issued}

func advance_past(existing_id: String) -> bool:
	var existing: Dictionary = Unsigned64Codec.decode(existing_id)
	var next: Dictionary = Unsigned64Codec.decode(next_id_u64)
	if not bool(existing.get("ok", false)) or not bool(next.get("ok", false)) or existing_id == "0000000000000000":
		return false
	# Fixed-width lowercase hexadecimal string ordering is unsigned u64 ordering.
	if next_id_u64 <= existing_id:
		var incremented: String = _increment_hex(existing_id)
		if incremented.is_empty():
			return false
		next_id_u64 = incremented
	return true

static func _increment_hex(value: String) -> String:
	if value.length() != 16:
		return ""
	var digits: PackedStringArray = []
	for index: int in range(value.length()): digits.append(value.substr(index, 1))
	var alphabet: String = "0123456789abcdef"
	for index: int in range(15, -1, -1):
		var digit: int = alphabet.find(digits[index])
		if digit < 0: return ""
		if digit < 15:
			digits[index] = alphabet.substr(digit + 1, 1)
			return "".join(digits)
		digits[index] = "0"
	return ""
