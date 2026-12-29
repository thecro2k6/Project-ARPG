extends SceneTree

var _assertions: int = 0
var _failures: int = 0
var _item_catalog: ItemCatalog
var _passive_catalog: PassiveCatalog
var _campaign_catalog: CampaignCatalog

func _initialize() -> void:
	var loaded: Dictionary = ContentResourceLoader.new().load_registry("res://resources/definitions", PackedStringArray(["campaign"]))
	_check(bool(loaded.get("ok", false)), "full authored content should load for integrated save tests")
	var registry: ContentRegistry = loaded["registry"] as ContentRegistry
	_item_catalog = ItemCatalog.new()
	_passive_catalog = PassiveCatalog.new()
	_campaign_catalog = CampaignCatalog.new()
	_check(bool(_item_catalog.build_from_registry(registry).get("ok", false)), "item catalog should build")
	_check(bool(_passive_catalog.build_from_registry(registry).get("ok", false)), "passive catalog should build")
	_check(bool(_campaign_catalog.build_from_registry(registry).get("ok", false)), "campaign catalog should build")
	_test_complete_projection_roundtrip()
	_test_active_replay_save_resume()
	_test_save_store_atomic_slot()
	_test_restore_fail_closed()
	print("Godot M8 complete save/runtime tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_complete_projection_roundtrip() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(SaveGameState.INVENTORY_CAPACITY)
	var equipment: EquipmentState = EquipmentState.new()
	var ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var generated: Dictionary = ids.allocate()
	var sword: Dictionary = ItemInstance.create(generated["instance_id_u64"], "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}], _item_catalog)
	inventory.add_item(sword["item"], _item_catalog)
	equipment.equip_from_inventory(inventory, 0, _item_catalog)
	var progression: ProgressionRuntime = ProgressionRuntime.new()
	progression.award_enemy_xp("spawn.meadow_vanguard_01", 100)
	progression.progression.allocate_attribute(CharacterProgression.Attribute.MIGHT)
	progression.progression.allocate_passive("passive.battle_origin", _passive_catalog)
	var campaign: CampaignRuntime = CampaignRuntime.new()
	campaign.initialize(_campaign_catalog)
	campaign.activate_checkpoint("chk.meadow_waygate", Vector2(-2, 2))
	campaign.apply_event("location_reached", "loc.meadow_spring")
	var paid: PackedStringArray = progression.paid_enemy_xp_ids
	campaign.apply_event("enemy_spawn_defeated", "spawn.meadow_vanguard_01", paid)
	var stats: Dictionary = CharacterStatsRuntime.aggregate(progression.progression.stat_modifiers(_passive_catalog), {}, equipment, _item_catalog)
	var health_result: Dictionary = CombatHealth.from_parts(float(stats["max_health"]) - 17.0, float(stats["max_health"]))
	var captured: Dictionary = GameSaveProjection.capture(inventory, equipment, ids, _item_catalog, progression, _passive_catalog, campaign, health_result["health"], Vector2(1.0, 0.5))
	_check(bool(captured.get("ok", false)), "complete live state should capture into the typed M2 save payload")
	var state: SaveGameState = captured["state"] as SaveGameState
	_check(state.validate().is_empty(), "complete save payload should pass all nested DTO validation")
	var document: SaveDocument = SaveDocument.new(state.to_payload(), {"test": "m8"})
	var encoded: Dictionary = SaveCodec.encode_document(document)
	_check(bool(encoded.get("ok", false)), "complete save payload should encode into the versioned JSON envelope")
	var decoded: Dictionary = SaveCodec.decode_document(encoded["text"])
	_check(bool(decoded.get("ok", false)), "complete save envelope should decode")
	var payload: Dictionary = decoded["document"].payload
	var restored_state: Dictionary = SaveGameState.from_payload(payload)
	_check(bool(restored_state.get("ok", false)), "complete gameplay payload should reconstruct typed DTOs")
	var restored: Dictionary = GameSaveProjection.restore(restored_state["state"], _item_catalog, _passive_catalog, _campaign_catalog)
	_check(bool(restored.get("ok", false)), "complete detached runtime projection should restore successfully")
	_check(restored["inventory"].used_slots() == 0 and restored["equipment"].get_item("weapon") != null, "equipped item identity should restore without duplicate inventory ownership")
	_check(restored["progression_runtime"].progression.level == 2 and restored["progression_runtime"].progression.might == 6, "progression level and attributes should restore")
	_check(restored["campaign_runtime"].current_zone_id == "zone.benchmark_meadow" and restored["campaign_runtime"].reached_location_ids.has("loc.meadow_spring"), "campaign zone and location progress should restore")
	_check(restored["campaign_runtime"].cleared_encounter_ids.has("enc.meadow_vanguard"), "paid enemy XP should reconcile encounter completion during restore")
	_check(is_equal_approx(restored["player_health"].current, health_result["health"].current), "player current health should restore against derived maximum")
	_check(restored["player_position"] == Vector2(1.0, 0.5), "player world position should restore")


func _test_active_replay_save_resume() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(SaveGameState.INVENTORY_CAPACITY)
	var ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var shard: Dictionary = ItemInstance.create("0000000000000001", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 2, [], _item_catalog)
	inventory.add_item(shard["item"], _item_catalog)
	var replay: ReplayRuntime = ReplayRuntime.new()
	var start: Dictionary = replay.start_run(inventory, _item_catalog, "item.ashen_shard", 1, _campaign_catalog.replay_seed_u64())
	_check(bool(start.get("ok", false)), "save fixture should start an Echo run")
	var campaign: CampaignRuntime = CampaignRuntime.new()
	campaign.initialize(_campaign_catalog)
	campaign.current_zone_id = "zone.obsidian_sanctum"
	campaign.visited_zone_ids.append("zone.obsidian_sanctum")
	campaign.visited_zone_ids.sort()
	var health: CombatHealth = CombatHealth.create(100.0)["health"]
	var captured: Dictionary = GameSaveProjection.capture(inventory, EquipmentState.new(), ids, _item_catalog, ProgressionRuntime.new(), _passive_catalog, campaign, health, Vector2(-12, 0), "0000000000000007", replay)
	_check(bool(captured.get("ok", false)), "active replay and crafting sequence should capture in the boss zone")
	var state: SaveGameState = captured["state"]
	var restored: Dictionary = GameSaveProjection.restore(state, _item_catalog, _passive_catalog, _campaign_catalog)
	_check(bool(restored.get("ok", false)), "active replay should restore into a detached gameplay projection")
	_check(restored["replay_runtime"].active_run.id_u64 == replay.active_run.id_u64 and restored["replay_runtime"].active_run.seed_u64 == replay.active_run.seed_u64, "active replay identity and seed should survive save/load unchanged")
	_check(restored["replay_runtime"].active_run.entry_cost == 1 and restored["crafting_sequence_u64"] == "0000000000000007", "entry cost and deterministic crafting sequence should persist")
	_check(restored["inventory"].quantity_of("item.ashen_shard") == 1, "load should not charge the replay entry material a second time")
	var wrong_zone_campaign: CampaignRuntime = CampaignRuntime.new()
	wrong_zone_campaign.initialize(_campaign_catalog)
	var invalid_capture: Dictionary = GameSaveProjection.capture(inventory, EquipmentState.new(), ids, _item_catalog, ProgressionRuntime.new(), _passive_catalog, wrong_zone_campaign, health, Vector2.ZERO, "0000000000000007", replay)
	_check(not bool(invalid_capture.get("ok", false)), "active replay save outside its boss zone should fail closed")

func _test_save_store_atomic_slot() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(SaveGameState.INVENTORY_CAPACITY)
	var equipment: EquipmentState = EquipmentState.new()
	var ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var progression: ProgressionRuntime = ProgressionRuntime.new()
	var campaign: CampaignRuntime = CampaignRuntime.new()
	campaign.initialize(_campaign_catalog)
	var health: CombatHealth = CombatHealth.create(100.0)["health"]
	var captured: Dictionary = GameSaveProjection.capture(inventory, equipment, ids, _item_catalog, progression, _passive_catalog, campaign, health, Vector2.ZERO)
	_check(bool(captured.get("ok", false)), "default campaign state should capture")
	var path: String = "user://m8_save_runtime_test.json"
	var written: Dictionary = GameSaveProjection.write_slot(path, captured["state"])
	_check(bool(written.get("ok", false)), "SaveStore should atomically write a user-data slot")
	var loaded: Dictionary = GameSaveProjection.load_slot(path)
	_check(bool(loaded.get("ok", false)), "SaveStore should load and validate the written slot")
	var restored: Dictionary = GameSaveProjection.restore(loaded["state"], _item_catalog, _passive_catalog, _campaign_catalog)
	_check(bool(restored.get("ok", false)), "loaded slot should reconstruct a detached runtime candidate")
	var absolute: String = ProjectSettings.globalize_path(path)
	if FileAccess.file_exists(path): DirAccess.remove_absolute(absolute)
	_check(not FileAccess.file_exists(path), "save test slot should be removed after verification")

func _test_restore_fail_closed() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(SaveGameState.INVENTORY_CAPACITY)
	var equipment: EquipmentState = EquipmentState.new()
	var ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var progression: ProgressionRuntime = ProgressionRuntime.new()
	var campaign: CampaignRuntime = CampaignRuntime.new()
	campaign.initialize(_campaign_catalog)
	var health: CombatHealth = CombatHealth.create(100.0)["health"]
	var captured: Dictionary = GameSaveProjection.capture(inventory, equipment, ids, _item_catalog, progression, _passive_catalog, campaign, health, Vector2.ZERO)
	var invalid_health_result: Dictionary = SaveGameState.from_payload(captured["state"].to_payload())
	var invalid_health: SaveGameState = invalid_health_result["state"]
	invalid_health.player_current_health = 500.0
	_check(not bool(GameSaveProjection.restore(invalid_health, _item_catalog, _passive_catalog, _campaign_catalog).get("ok", false)), "restore must reject current health above derived maximum")
	var blocked_position_result: Dictionary = SaveGameState.from_payload(captured["state"].to_payload())
	var blocked_position: SaveGameState = blocked_position_result["state"]
	blocked_position.player_position = Vector2(0, -7)
	_check(not bool(GameSaveProjection.restore(blocked_position, _item_catalog, _passive_catalog, _campaign_catalog).get("ok", false)), "restore must reject player position inside authored obstacle clearance")

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
