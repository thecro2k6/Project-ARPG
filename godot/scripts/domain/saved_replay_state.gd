class_name SavedReplayState
extends RefCounted

const U64 = preload("res://scripts/domain/unsigned_64_codec.gd")

var next_run_id_u64: String = "0000000000000001"
var completed_runs_u64: String = "0000000000000000"
var active_run: SavedReplayRun
var last_run: SavedReplayRun
var rewarded_run_ids_u64: PackedStringArray = []

func validate() -> PackedStringArray:
	var issues: Array[String] = []
	if not _valid_nonzero_u64(next_run_id_u64): issues.append("invalid_replay_next_run_id")
	if not _valid_u64(completed_runs_u64): issues.append("invalid_replay_completed_runs")
	var seen: Dictionary = {}
	for run_id: String in rewarded_run_ids_u64:
		if not _valid_nonzero_u64(run_id): issues.append("invalid_rewarded_run_ids_u64:%s" % run_id)
		if seen.has(run_id): issues.append("duplicate_rewarded_run_ids_u64:%s" % run_id)
		seen[run_id] = true
	if _valid_u64(completed_runs_u64) and completed_runs_u64 != U64.encode(rewarded_run_ids_u64.size()): issues.append("replay_completed_reward_count_mismatch")
	for run_id: String in rewarded_run_ids_u64:
		if _valid_u64(run_id) and _valid_u64(next_run_id_u64) and run_id >= next_run_id_u64: issues.append("replay_rewarded_id_not_below_next_id:%s" % run_id)
	if active_run != null:
		for issue: String in active_run.validate("active"): issues.append(issue)
		if active_run.status != "Active": issues.append("replay_active_run_status_mismatch")
		if not active_run.immediately_precedes(next_run_id_u64): issues.append("replay_active_run_counter_mismatch")
		if rewarded_run_ids_u64.has(active_run.id_u64): issues.append("active_replay_run_already_rewarded")
	if last_run != null:
		for issue: String in last_run.validate("last"): issues.append(issue)
		if last_run.status == "Active": issues.append("replay_last_run_cannot_be_active")
		if active_run == null and not last_run.immediately_precedes(next_run_id_u64): issues.append("replay_last_run_counter_mismatch")
		if active_run != null and _valid_nonzero_u64(active_run.id_u64) and _valid_nonzero_u64(last_run.id_u64) and active_run.id_u64 <= last_run.id_u64: issues.append("replay_active_run_not_after_last_run")
		if (last_run.status == "Completed") != rewarded_run_ids_u64.has(last_run.id_u64): issues.append("last_replay_reward_status_mismatch")
		for run_id: String in rewarded_run_ids_u64:
			if _valid_nonzero_u64(run_id) and _valid_nonzero_u64(last_run.id_u64) and run_id > last_run.id_u64: issues.append("replay_rewarded_id_after_last_run:%s" % run_id)
	if active_run == null and last_run == null and (next_run_id_u64 != "0000000000000001" or completed_runs_u64 != "0000000000000000" or not rewarded_run_ids_u64.is_empty()): issues.append("replay_empty_state_has_history")
	issues.sort()
	return PackedStringArray(issues)

func to_dictionary() -> Dictionary:
	var rewarded: Array[String] = []
	for run_id: String in rewarded_run_ids_u64: rewarded.append(run_id)
	rewarded.sort()
	return {"next_run_id_u64": next_run_id_u64, "completed_runs_u64": completed_runs_u64, "active_run": active_run.to_dictionary() if active_run != null else null, "last_run": last_run.to_dictionary() if last_run != null else null, "rewarded_run_ids_u64": rewarded}

static func from_dictionary(data: Dictionary) -> SavedReplayState:
	var result := SavedReplayState.new()
	result.next_run_id_u64 = str(data.get("next_run_id_u64", "")); result.completed_runs_u64 = str(data.get("completed_runs_u64", ""))
	var active: Variant = data.get("active_run", null)
	var last: Variant = data.get("last_run", null)
	if active is Dictionary: result.active_run = SavedReplayRun.from_dictionary(active)
	if last is Dictionary: result.last_run = SavedReplayRun.from_dictionary(last)
	var rewarded: Variant = data.get("rewarded_run_ids_u64", [])
	if rewarded is Array: result.rewarded_run_ids_u64 = PackedStringArray(rewarded)
	return result

static func validate_shape(data: Dictionary) -> PackedStringArray:
	var required: Array[String] = ["next_run_id_u64", "completed_runs_u64", "active_run", "last_run", "rewarded_run_ids_u64"]
	var issues: Array[String] = []
	for key: String in required:
		if not data.has(key): issues.append("replay_missing_field:%s" % key)
	for key: Variant in data.keys():
		if not required.has(str(key)): issues.append("replay_unknown_field:%s" % str(key))
	for key: String in ["next_run_id_u64", "completed_runs_u64"]:
		if not data.get(key, null) is String: issues.append("replay_%s_must_be_string" % key)
	if not data.get("rewarded_run_ids_u64", null) is Array: issues.append("replay_rewarded_run_ids_must_be_array")
	else:
		for index: int in range(data["rewarded_run_ids_u64"].size()):
			if not data["rewarded_run_ids_u64"][index] is String: issues.append("replay_rewarded_run_id_%d_must_be_string" % index)
	for key: String in ["active_run", "last_run"]:
		var value: Variant = data.get(key, null)
		if value != null:
			if not value is Dictionary: issues.append("replay_%s_must_be_object_or_null" % key)
			else:
				for issue: String in SavedReplayRun.validate_shape(value, key): issues.append(issue)
	issues.sort()
	return PackedStringArray(issues)

func _valid_u64(value: String) -> bool:
	return bool(U64.decode(value).get("ok", false))

func _valid_nonzero_u64(value: String) -> bool:
	return _valid_u64(value) and value != "0000000000000000"
