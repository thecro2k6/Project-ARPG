class_name SavedReplayRun
extends RefCounted

const U64 = preload("res://scripts/domain/unsigned_64_codec.gd")

var id_u64: String = ""
var seed_u64: String = ""
var status: String = ""
var entry_cost: int = 1

func validate(kind: String) -> PackedStringArray:
	var issues: PackedStringArray = []
	if not _valid_nonzero_u64(id_u64): issues.append("invalid_replay_%s_run_id" % kind)
	if not _valid_u64(seed_u64): issues.append("invalid_replay_%s_run_seed" % kind)
	if not ["Active", "Completed", "Failed", "Abandoned"].has(status): issues.append("invalid_replay_%s_run_status" % kind)
	if entry_cost < 1 or entry_cost > 100000: issues.append("invalid_replay_%s_entry_cost" % kind)
	return issues

func immediately_precedes(next_id: String) -> bool:
	return _valid_nonzero_u64(id_u64) and _valid_nonzero_u64(next_id) and _increment_hex(id_u64) == next_id

func is_valid_u64(value: String) -> bool:
	return _valid_u64(value)

func copy_run() -> SavedReplayRun:
	var copy := SavedReplayRun.new()
	copy.id_u64 = id_u64
	copy.seed_u64 = seed_u64
	copy.status = status
	copy.entry_cost = entry_cost
	return copy

func to_dictionary() -> Dictionary:
	return {"id_u64": id_u64, "seed_u64": seed_u64, "status": status, "entry_cost": entry_cost}

static func from_dictionary(data: Dictionary) -> SavedReplayRun:
	var result := SavedReplayRun.new()
	result.id_u64 = str(data.get("id_u64", "")); result.seed_u64 = str(data.get("seed_u64", "")); result.status = str(data.get("status", "")); result.entry_cost = int(data.get("entry_cost", 1))
	return result

static func validate_shape(data: Dictionary, label: String) -> PackedStringArray:
	var required: Array[String] = ["id_u64", "seed_u64", "status"]
	var allowed: Array[String] = required.duplicate(); allowed.append("entry_cost")
	var issues: Array[String] = []
	for key: String in required:
		if not data.has(key): issues.append("replay_%s_run_missing_field:%s" % [label, key])
	for key: Variant in data.keys():
		if not allowed.has(str(key)): issues.append("replay_%s_run_unknown_field:%s" % [label, str(key)])
	for key: String in required:
		if not data.get(key, null) is String: issues.append("replay_%s_run_%s_must_be_string" % [label, key])
	if data.has("entry_cost") and typeof(data["entry_cost"]) != TYPE_INT: issues.append("replay_%s_run_entry_cost_must_be_integer" % label)
	return PackedStringArray(issues)

func _valid_u64(value: String) -> bool:
	return bool(U64.decode(value).get("ok", false))

func _valid_nonzero_u64(value: String) -> bool:
	return _valid_u64(value) and value != "0000000000000000"

func _increment_hex(value: String) -> String:
	const DIGITS: String = "0123456789abcdef"
	var result: String = value
	for index: int in range(15, -1, -1):
		var digit: int = DIGITS.find(result.substr(index, 1))
		if digit < 0: return ""
		if digit < 15: return result.substr(0, index) + DIGITS.substr(digit + 1, 1) + result.substr(index + 1)
		result = result.substr(0, index) + "0" + result.substr(index + 1)
	return ""
