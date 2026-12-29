extends SceneTree

const BossRuntimeScript = preload("res://scripts/domain/boss_runtime.gd")
const CraftingRuntimeScript = preload("res://scripts/domain/crafting_runtime.gd")
const ReplayRuntimeScript = preload("res://scripts/domain/replay_runtime.gd")

var _assertions: int = 0
var _failures: int = 0
var _registry: ContentRegistry
var _item_catalog: ItemCatalog
var _boss: BossDefinitionResource
var _recipe: CraftingRecipeDefinitionResource

func _initialize() -> void:
	_test_load_authored_m9_content()
	if _registry != null:
		_test_boss_state_machine()
		_test_atomic_deterministic_crafting()
		_test_replay_lifecycle_and_resume()
		_test_boss_first_clear_campaign_reward()
	print("Godot M9 boss/crafting/replay tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_load_authored_m9_content() -> void:
	var loaded: Dictionary = ContentResourceLoader.new().load_registry("res://resources/definitions", PackedStringArray(["item", "mod", "loot", "recipe", "boss", "boss_attack", "campaign", "zone", "obj", "rew", "loc", "chk", "tr", "enc", "enemy"]))
	_check(bool(loaded.get("ok", false)), "all authored M9 resources should load and validate fail-closed")
	if not bool(loaded.get("ok", false)):
		print("M9 content issues: %s" % str(loaded.get("issues", [])))
		return
	_registry = loaded["registry"] as ContentRegistry
	_item_catalog = ItemCatalog.new()
	var item_result: Dictionary = _item_catalog.build_from_registry(_registry)
	_check(bool(item_result.get("ok", false)), "M9 item catalog should build from authored items and modifiers")
	_boss = _registry.get_definition("boss.obsidian_warden") as BossDefinitionResource
	_recipe = _registry.get_definition("recipe.temper_equipment") as CraftingRecipeDefinitionResource
	_check(_boss != null and _boss.attack_ids.size() == 3, "Obsidian Warden should reference three authored attacks")
	_check(_recipe != null and _recipe.material_item_id == "item.ashen_shard", "Temper Equipment should use authored Ashen Shards")
	var campaign_catalog: CampaignCatalog = CampaignCatalog.new()
	var campaign_result: Dictionary = campaign_catalog.build_from_registry(_registry)
	_check(bool(campaign_result.get("ok", false)), "four-zone campaign topology should include a reachable authored boss zone")

func _test_boss_state_machine() -> void:
	var boss: BossRuntime = BossRuntimeScript.new()
	_check(bool(boss.initialize(_boss).get("ok", false)), "boss runtime should initialize from validated content")
	_check(boss.phase == BossRuntimeScript.Phase.DORMANT and is_equal_approx(boss.current_health, 4200.0), "boss should begin dormant at authored health")
	_check(bool(boss.engage().get("ok", false)) and boss.phase == BossRuntimeScript.Phase.PHASE_ONE, "boss should enter phase one on explicit engagement")
	var crossing: Dictionary = boss.apply_damage(3300.0)
	_check(bool(crossing.get("ok", false)) and boss.phase == BossRuntimeScript.Phase.PHASE_TRANSITION, "phase-one damage should cap at the 70 percent threshold")
	_check(is_equal_approx(boss.current_health, 2940.0) and is_equal_approx(boss.pending_damage, 2040.0), "overkill should be deferred across the phase boundary")
	_check(is_equal_approx(float(boss.apply_damage(1000.0).get("applied", -1.0)), 0.0), "boss should ignore additional damage during a transition")
	boss.complete_phase_transition()
	_check(boss.phase == BossRuntimeScript.Phase.PHASE_TRANSITION and boss.pending_phase == BossRuntimeScript.Phase.PHASE_THREE, "deferred overkill must require a second distinct transition")
	boss.complete_phase_transition()
	_check(boss.phase == BossRuntimeScript.Phase.PHASE_THREE and is_equal_approx(boss.current_health, 900.0), "second transition should enter phase three without skipping the cue")
	var attack_id: String = boss.select_next_attack(_registry)
	_check(attack_id == "boss_attack.cinder_arc", "attack selection should be stable in authored order")
	var committed: Dictionary = boss.commit_attack(_registry, attack_id, Vector2(4, 2), 0.75)
	_check(bool(committed.get("ok", false)), "boss should commit a phase-valid attack")
	var locked: Dictionary = committed.get("attack", {})
	_check(locked.get("origin", Vector2.ZERO) == Vector2(4, 2) and is_equal_approx(float(locked.get("facing_yaw", 0.0)), 0.75), "committed telegraph should lock origin and orientation")
	_check(bool(boss.resolve_committed_attack().get("ok", false)), "committed attack should resolve once")
	_check(bool(boss.resolve_committed_attack().get("already_resolved", false)), "second resolution should be rejected idempotently")
	_check(bool(boss.finish_attack().get("ok", false)), "resolved attack should finish and start cooldown")
	_check(boss.select_next_attack(_registry) == "boss_attack.shardfall", "cooldown should remove the previous attack from the ready sequence")
	boss.tick_cooldowns(5.0)
	_check(boss.select_next_attack(_registry) == "boss_attack.rupture", "expired cooldown should restore deterministic attack readiness")
	var replay_boss: BossRuntime = BossRuntimeScript.new()
	replay_boss.initialize(_boss, 1.5, 0.8, "9e3779b97f4a7c15")
	replay_boss.engage()
	_check(is_equal_approx(replay_boss.current_health, 6300.0), "Echo replay should apply bounded health scaling")
	var replay_attack: Dictionary = replay_boss.commit_attack(_registry, "boss_attack.cinder_arc", Vector2.ZERO, 0.0)
	_check(is_equal_approx(float(replay_attack.get("attack", {}).get("recovery_seconds", 0.0)), 0.96), "Echo replay should apply authored recovery scaling")
	_check(not bool(replay_boss.apply_damage(-1.0).get("ok", true)), "negative boss damage should fail closed")

func _test_atomic_deterministic_crafting() -> void:
	var inventory: InventoryState = _new_inventory_with_shards(5)
	var equipment: EquipmentState = EquipmentState.new()
	var target: ItemInstance = inventory.get_item(0)
	var first: Dictionary = CraftingRuntimeScript.temper_equipment(inventory, equipment, _item_catalog, _recipe, "inventory", 0, target.instance_id_u64, "0000000000000001")
	_check(bool(first.get("ok", false)), "Normal equipment should temper to Magic")
	var magic: ItemInstance = inventory.get_item(0)
	_check(magic.instance_id_u64 == target.instance_id_u64 and magic.rarity == ItemInstance.Rarity.MAGIC and magic.rolled_modifiers.size() == 1, "tempering should preserve item identity and add exactly one affix")
	_check(inventory.quantity_of("item.ashen_shard") == 3, "Normal-to-Magic temper should consume two shards")
	var second: Dictionary = CraftingRuntimeScript.temper_equipment(inventory, equipment, _item_catalog, _recipe, "inventory", 0, magic.instance_id_u64, "0000000000000002")
	_check(bool(second.get("ok", false)), "Magic equipment should temper to Rare")
	var rare: ItemInstance = inventory.get_item(0)
	_check(rare.rarity == ItemInstance.Rarity.RARE and rare.rolled_modifiers.size() == 2, "Magic-to-Rare temper should add exactly one distinct affix")
	_check(rare.rolled_modifiers[0].modifier_id != rare.rolled_modifiers[1].modifier_id, "tempering must never duplicate an affix")
	_check(inventory.quantity_of("item.ashen_shard") == 0, "Magic-to-Rare temper should consume three shards")
	var before: String = JSON.stringify(rare.to_saved_item().to_dictionary()) if rare.to_saved_item().has_method("to_dictionary") else JSON.stringify(rare.rolled_modifiers)
	var max_rarity: Dictionary = CraftingRuntimeScript.temper_equipment(inventory, equipment, _item_catalog, _recipe, "inventory", 0, rare.instance_id_u64, "0000000000000003")
	_check(not bool(max_rarity.get("ok", false)) and max_rarity.get("error", "") == "crafting_maximum_rarity", "Rare equipment should reject further tempering")
	_check(JSON.stringify(inventory.get_item(0).rolled_modifiers) == JSON.stringify(rare.rolled_modifiers), "failed temper should leave target item unchanged")
	var deterministic_a: InventoryState = _new_inventory_with_shards(2)
	var deterministic_b: InventoryState = _new_inventory_with_shards(2)
	var a_item: ItemInstance = deterministic_a.get_item(0)
	var b_item: ItemInstance = deterministic_b.get_item(0)
	var a: Dictionary = CraftingRuntimeScript.temper_equipment(deterministic_a, EquipmentState.new(), _item_catalog, _recipe, "inventory", 0, a_item.instance_id_u64, "0000000000000042")
	var b: Dictionary = CraftingRuntimeScript.temper_equipment(deterministic_b, EquipmentState.new(), _item_catalog, _recipe, "inventory", 0, b_item.instance_id_u64, "0000000000000042")
	_check(bool(a.get("ok", false)) and bool(b.get("ok", false)), "deterministic temper fixtures should both succeed")
	_check(a.get("added_modifier", {}) == b.get("added_modifier", {}), "identical item, catalog and sequence should produce identical affix output")
	var equipped_inventory: InventoryState = _new_inventory_with_shards(2)
	var equipped: EquipmentState = EquipmentState.new()
	equipped.equip_from_inventory(equipped_inventory, 0, _item_catalog)
	var equipped_item: ItemInstance = equipped.get_item("weapon")
	var equipped_result: Dictionary = CraftingRuntimeScript.temper_equipment(equipped_inventory, equipped, _item_catalog, _recipe, "equipment", 0, equipped_item.instance_id_u64, "0000000000000009")
	_check(bool(equipped_result.get("ok", false)), "equipped items should temper without unequip/re-equip")
	_check(equipped.get_item("weapon").instance_id_u64 == equipped_item.instance_id_u64 and equipped_inventory.quantity_of("item.ashen_shard") == 0, "equipped temper should preserve ownership identity and consume materials")
	var mismatch: Dictionary = CraftingRuntimeScript.temper_equipment(deterministic_a, EquipmentState.new(), _item_catalog, _recipe, "inventory", 0, "000000000000ffff", "0000000000000001")
	_check(not bool(mismatch.get("ok", false)), "stale target identity should be rejected")

func _test_replay_lifecycle_and_resume() -> void:
	var inventory: InventoryState = _new_inventory_with_shards(3)
	var replay: ReplayRuntime = ReplayRuntimeScript.new()
	var start: Dictionary = replay.start_run(inventory, _item_catalog, "item.ashen_shard", 1, "9e3779b97f4a7c15")
	_check(bool(start.get("ok", false)), "Echo entry should consume one shard and create a run")
	var run: SavedReplayRun = replay.active_run
	_check(run.id_u64 == "0000000000000001" and run.status == "Active" and run.entry_cost == 1, "Echo run should have a monotonic stable identity and persisted entry cost")
	_check(run.seed_u64 == ReplayRuntimeScript.expected_seed_u64("9e3779b97f4a7c15", run.id_u64), "Echo seed should match the Rust campaign-seed/sequence mixing contract")
	_check(inventory.quantity_of("item.ashen_shard") == 2, "Echo entry should charge exactly one shard")
	var second_start: Dictionary = replay.start_run(inventory, _item_catalog, "item.ashen_shard", 1, "9e3779b97f4a7c15")
	_check(not bool(second_start.get("ok", false)) and inventory.quantity_of("item.ashen_shard") == 2, "a second concurrent run must not consume another shard")
	var restored: ReplayRuntime = ReplayRuntimeScript.new()
	var restore_result: Dictionary = restored.restore_from_saved_state(replay.to_saved_state())
	_check(bool(restore_result.get("ok", false)) and restored.active_run.id_u64 == run.id_u64, "active Echo run should restore with the same identity")
	var boss_restore: Dictionary = ReplayRuntimeScript.build_active_boss(_boss, restored.active_run, _boss.replay_health_multiplier, _boss.replay_recovery_multiplier, _registry)
	_check(bool(boss_restore.get("ok", false)) and is_equal_approx((boss_restore["boss"] as BossRuntime).current_health, 6300.0), "active Echo restore should reconstruct the authored boss without charging again")
	var before_failed_completion: String = replay.active_run.id_u64
	var failed_prepare: Dictionary = replay.complete_run_transactionally(before_failed_completion, func() -> Dictionary: return {"ok": false, "error": "simulated_loot_failure"})
	_check(not bool(failed_prepare.get("ok", false)) and replay.active_run != null, "failed reward preparation must leave the active run unchanged")
	var completion: Dictionary = replay.complete_run_transactionally(before_failed_completion, func() -> Dictionary: return {"ok": true, "reward_plan": {"loot_table_id": "loot.obsidian_echo", "seed_u64": run.seed_u64}})
	_check(bool(completion.get("ok", false)) and bool(completion.get("granted", false)), "successful replay completion should grant exactly once")
	_check(replay.active_run == null and replay.completed_runs_u64 == "0000000000000001" and replay.rewarded_run_ids_u64.has(run.id_u64), "completion should persist the completed count and idempotency ledger")
	var duplicate: Dictionary = replay.complete_run_transactionally(run.id_u64, func() -> Dictionary: return {"ok": true, "reward_plan": {}})
	_check(bool(duplicate.get("ok", false)) and not bool(duplicate.get("granted", true)), "duplicate completion should be idempotent and grant no second reward")
	var failed_run: ReplayRuntime = ReplayRuntimeScript.new()
	var failed_inventory: InventoryState = _new_inventory_with_shards(1)
	var failed_start: Dictionary = failed_run.start_run(failed_inventory, _item_catalog, "item.ashen_shard", 1, "9e3779b97f4a7c15")
	var failed_id: String = failed_run.active_run.id_u64
	_check(bool(failed_run.fail_run(failed_id).get("ok", false)), "failed replay should resolve explicitly")
	_check(not bool(failed_run.complete_run_transactionally(failed_id, func() -> Dictionary: return {"ok": true, "reward_plan": {}}).get("ok", false)), "failed replay must never pay loot")
	var insufficient: ReplayRuntime = ReplayRuntimeScript.new()
	var empty_inventory: InventoryState = _new_inventory_with_shards(0)
	var no_entry: Dictionary = insufficient.start_run(empty_inventory, _item_catalog, "item.ashen_shard", 1, "9e3779b97f4a7c15")
	_check(not bool(no_entry.get("ok", false)) and insufficient.next_run_id_u64 == "0000000000000001", "insufficient entry material must not allocate a run ID")


func _test_boss_first_clear_campaign_reward() -> void:
	var catalog: CampaignCatalog = CampaignCatalog.new()
	var built: Dictionary = catalog.build_from_registry(_registry)
	_check(bool(built.get("ok", false)), "boss reward campaign catalog should build")
	var campaign: CampaignRuntime = CampaignRuntime.new()
	campaign.initialize(catalog)
	campaign.current_zone_id = "zone.crystal_sanctuary"
	campaign.visited_zone_ids.append("zone.crystal_sanctuary")
	campaign.visited_zone_ids.sort()
	campaign.completed_objective_ids = catalog.campaign_objective_ids()
	campaign.active_objective_ids.clear()
	var passage: Dictionary = campaign.try_use_transition("tr.sanctuary_to_obsidian_sanctum", Vector2(12, 0))
	_check(bool(passage.get("ok", false)) and campaign.current_zone_id == "zone.obsidian_sanctum", "campaign graph should unlock the Obsidian Sanctum passage after sanctuary restoration")
	_check(campaign.completed_objective_ids.has("obj.enter_obsidian_sanctum"), "entering the boss zone should complete its authored zone objective")
	var first: Dictionary = campaign.apply_event("boss_defeated", "boss.obsidian_warden")
	_check(bool(first.get("ok", false)) and campaign.is_boss_cleared("boss.obsidian_warden"), "first boss defeat should persist the stable boss clear ID")
	_check(int(first.get("granted_xp", 0)) == 500 and first.get("claimed_rewards", []).has("rew.obsidian_warden_first_clear"), "first clear should claim its authored XP/item reward exactly once")
	var second: Dictionary = campaign.apply_event("boss_defeated", "boss.obsidian_warden")
	_check(bool(second.get("ok", false)) and int(second.get("granted_xp", 0)) == 0 and second.get("granted_items", []).is_empty(), "repeat boss defeat must not duplicate campaign rewards")
	var saved: SavedCampaignState = campaign.to_saved_state()
	_check(saved.boss_cleared_ids == PackedStringArray(["boss.obsidian_warden"]), "boss clear IDs should be included in the typed campaign save DTO")
	var legacy_campaign_data: Dictionary = saved.to_dictionary()
	legacy_campaign_data.erase("boss_cleared_ids")
	_check(SavedCampaignState.validate_shape(legacy_campaign_data).is_empty(), "pre-M9 campaign save payloads should remain backward-compatible without boss clear IDs")
	var legacy_campaign: SavedCampaignState = SavedCampaignState.from_dictionary(legacy_campaign_data)
	_check(legacy_campaign.boss_cleared_ids.is_empty(), "pre-M9 campaign saves should default to no boss clears")
	var legacy_run_data: Dictionary = {"id_u64": "0000000000000001", "seed_u64": "0000000000000002", "status": "Active"}
	_check(SavedReplayRun.validate_shape(legacy_run_data, "legacy").is_empty() and SavedReplayRun.from_dictionary(legacy_run_data).entry_cost == 1, "pre-M9 replay run payloads should default to one entry shard")
	var restored: CampaignRuntime = CampaignRuntime.new()
	var restore_result: Dictionary = restored.restore_from_saved_state(saved, catalog)
	_check(bool(restore_result.get("ok", false)) and restored.is_boss_cleared("boss.obsidian_warden"), "boss clear should survive campaign save restoration")

func _new_inventory_with_shards(shards: int) -> InventoryState:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize()
	var weapon: Dictionary = ItemInstance.create("0000000000000001", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [], _item_catalog)
	var material: Dictionary = ItemInstance.create("0000000000000002", "item.ashen_shard", ItemInstance.Rarity.NORMAL, shards, [], _item_catalog)
	inventory.insert_at_empty(0, weapon["item"], _item_catalog)
	if shards > 0: inventory.insert_at_empty(1, material["item"], _item_catalog)
	return inventory

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
