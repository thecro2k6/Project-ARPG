class_name ReplayRuntime
extends RefCounted

## Persistent Echo run economy. Active runs resume with the same identity/seed and no second charge.

var next_run_id_u64: String = "0000000000000001"
var completed_runs_u64: String = "0000000000000000"
var active_run: SavedReplayRun
var last_run: SavedReplayRun
var rewarded_run_ids_u64: PackedStringArray = []

func validate() -> PackedStringArray:
	var saved: SavedReplayState = to_saved_state()
	return saved.validate()

func start_run(inventory: InventoryState, catalog: ItemCatalog, material_id: String, entry_cost: int, campaign_seed_u64: String) -> Dictionary:
	var issues: PackedStringArray = validate()
	if not issues.is_empty(): return {"ok": false, "error": "replay_state_invalid", "issues": issues}
	if active_run != null: return {"ok": false, "error": "replay_run_already_active"}
	if inventory == null or catalog == null: return {"ok": false, "error": "replay_entry_dependency_missing"}
	if entry_cost <= 0: return {"ok": false, "error": "replay_entry_cost_invalid"}
	var material: ItemDefinitionResource = catalog.get_item(material_id)
	if material == null or material.category != ItemDefinitionResource.Category.SUPPLY: return {"ok": false, "error": "replay_entry_material_invalid"}
	if inventory.quantity_of(material_id) < entry_cost: return {"ok": false, "error": "replay_insufficient_entry_material"}
	var seed_result: Dictionary = Unsigned64Codec.decode(campaign_seed_u64)
	var id_result: Dictionary = Unsigned64Codec.decode(next_run_id_u64)
	if not bool(seed_result.get("ok", false)) or not bool(id_result.get("ok", false)) or next_run_id_u64 == "0000000000000000": return {"ok": false, "error": "replay_counter_invalid"}
	var next_id: String = _increment_hex(next_run_id_u64)
	if next_id.is_empty(): return {"ok": false, "error": "replay_run_id_exhausted"}
	var run: SavedReplayRun = SavedReplayRun.new()
	run.id_u64 = next_run_id_u64
	run.seed_u64 = Unsigned64Codec.encode(_mix_seed(int(seed_result["value"]), int(id_result["value"])))
	run.status = "Active"
	run.entry_cost = entry_cost
	var staged_inventory: InventoryState = InventoryState.new()
	staged_inventory.initialize(inventory.capacity())
	staged_inventory.copy_state_from(inventory)
	var consumed: Dictionary = staged_inventory.consume_definition_quantity(material_id, entry_cost)
	if not bool(consumed.get("ok", false)): return {"ok": false, "error": "replay_insufficient_entry_material"}
	inventory.copy_state_from(staged_inventory)
	next_run_id_u64 = next_id
	active_run = run
	return {"ok": true, "run": active_run.to_dictionary(), "inventory_charged": entry_cost}

func complete_run_transactionally(run_id_u64: String, prepare_reward: Callable) -> Dictionary:
	var issues: PackedStringArray = validate()
	if not issues.is_empty(): return {"ok": false, "error": "replay_state_invalid", "issues": issues}
	if active_run == null:
		if last_run != null and last_run.id_u64 == run_id_u64 and last_run.status == "Completed" and rewarded_run_ids_u64.has(run_id_u64): return {"ok": true, "granted": false, "reward_plan": {}, "run": last_run.to_dictionary()}
		return {"ok": false, "error": "replay_no_active_run"}
	if active_run.id_u64 != run_id_u64: return {"ok": false, "error": "replay_run_identity_mismatch"}
	if rewarded_run_ids_u64.has(run_id_u64): return {"ok": false, "error": "replay_run_already_rewarded"}
	if not prepare_reward.is_valid(): return {"ok": false, "error": "replay_reward_preparer_missing"}
	var prepared: Variant = prepare_reward.call()
	if not prepared is Dictionary or not bool(prepared.get("ok", false)):
		return {"ok": false, "error": "replay_reward_preparation_failed", "details": prepared}
	var next_completed_count: String = _increment_hex(completed_runs_u64)
	if next_completed_count.is_empty(): return {"ok": false, "error": "replay_completed_counter_exhausted"}
	var completed: SavedReplayRun = active_run.copy_run()
	completed.status = "Completed"
	last_run = completed
	active_run = null
	completed_runs_u64 = next_completed_count
	rewarded_run_ids_u64.append(run_id_u64)
	rewarded_run_ids_u64.sort()
	return {"ok": true, "granted": true, "reward_plan": prepared.get("reward_plan", {}), "run": completed.to_dictionary()}

func fail_run(run_id_u64: String) -> Dictionary:
	return _resolve_without_reward(run_id_u64, "Failed")

func abandon_run(run_id_u64: String) -> Dictionary:
	return _resolve_without_reward(run_id_u64, "Abandoned")

func _resolve_without_reward(run_id_u64: String, status: String) -> Dictionary:
	var issues: PackedStringArray = validate()
	if not issues.is_empty(): return {"ok": false, "error": "replay_state_invalid", "issues": issues}
	if active_run == null: return {"ok": false, "error": "replay_no_active_run"}
	if active_run.id_u64 != run_id_u64: return {"ok": false, "error": "replay_run_identity_mismatch"}
	if active_run.status != "Active": return {"ok": false, "error": "replay_run_already_resolved"}
	var resolved: SavedReplayRun = active_run.copy_run()
	resolved.status = status
	last_run = resolved
	active_run = null
	return {"ok": true, "run": resolved.to_dictionary()}

func to_saved_state() -> SavedReplayState:
	var saved: SavedReplayState = SavedReplayState.new()
	saved.next_run_id_u64 = next_run_id_u64
	saved.completed_runs_u64 = completed_runs_u64
	saved.active_run = active_run.copy_run() if active_run != null else null
	saved.last_run = last_run.copy_run() if last_run != null else null
	saved.rewarded_run_ids_u64 = rewarded_run_ids_u64.duplicate()
	return saved

func restore_from_saved_state(saved: SavedReplayState) -> Dictionary:
	if saved == null: return {"ok": false, "error": "saved_replay_missing"}
	var issues: PackedStringArray = saved.validate()
	if not issues.is_empty(): return {"ok": false, "error": "saved_replay_invalid", "issues": issues}
	next_run_id_u64 = saved.next_run_id_u64
	completed_runs_u64 = saved.completed_runs_u64
	active_run = saved.active_run.copy_run() if saved.active_run != null else null
	last_run = saved.last_run.copy_run() if saved.last_run != null else null
	rewarded_run_ids_u64 = saved.rewarded_run_ids_u64.duplicate()
	return {"ok": true, "active_run_reconstructed": active_run != null, "run": active_run.to_dictionary() if active_run != null else {}}

static func build_active_boss(authored: BossDefinitionResource, run: SavedReplayRun, health_multiplier: float, recovery_multiplier: float, registry: ContentRegistry) -> Dictionary:
	if run == null or run.status != "Active": return {"ok": false, "error": "replay_active_run_missing"}
	var boss: BossRuntime = BossRuntime.new()
	var initialized: Dictionary = boss.initialize(authored, health_multiplier, recovery_multiplier, run.seed_u64)
	if not bool(initialized.get("ok", false)): return initialized
	var engaged: Dictionary = boss.engage()
	if not bool(engaged.get("ok", false)): return engaged
	return {"ok": true, "boss": boss, "run_id_u64": run.id_u64, "seed_u64": run.seed_u64}

static func _mix_seed(campaign_seed: int, sequence: int) -> int:
	var mixed: int = campaign_seed ^ (sequence * DeterministicRng.GOLDEN_GAMMA)
	return DeterministicRng.ZERO_SEED_FALLBACK if mixed == 0 else mixed

static func expected_seed_u64(campaign_seed_u64: String, run_id_u64: String) -> String:
	var campaign_seed: Dictionary = Unsigned64Codec.decode(campaign_seed_u64)
	var run_id: Dictionary = Unsigned64Codec.decode(run_id_u64)
	if not bool(campaign_seed.get("ok", false)) or not bool(run_id.get("ok", false)) or int(run_id.get("value", 0)) == 0: return ""
	return Unsigned64Codec.encode(_mix_seed(int(campaign_seed["value"]), int(run_id["value"])))

static func _increment_hex(value: String) -> String:
	const DIGITS: String = "0123456789abcdef"
	if value.length() != 16: return ""
	var result: String = value
	for index: int in range(15, -1, -1):
		var digit: int = DIGITS.find(result.substr(index, 1))
		if digit < 0: return ""
		if digit < 15: return result.substr(0, index) + DIGITS.substr(digit + 1, 1) + result.substr(index + 1)
		result = result.substr(0, index) + "0" + result.substr(index + 1)
	return ""
