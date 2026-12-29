extends SceneTree

var _assertions: int = 0
var _failures: int = 0
var _campaign_catalog: CampaignCatalog
var _item_catalog: ItemCatalog

func _initialize() -> void:
	var loaded: Dictionary = ContentResourceLoader.new().load_registry("res://resources/definitions", PackedStringArray(["campaign"]))
	_check(bool(loaded.get("ok", false)), "authored campaign/world resources should load through the shared content registry")
	var registry: ContentRegistry = loaded["registry"] as ContentRegistry
	_campaign_catalog = CampaignCatalog.new()
	var catalog_result: Dictionary = _campaign_catalog.build_from_registry(registry)
	_check(bool(catalog_result.get("ok", false)), "three-zone Eldersong campaign should validate completely")
	_item_catalog = ItemCatalog.new()
	_check(bool(_item_catalog.build_from_registry(registry).get("ok", false)), "campaign content should coexist with item/modifier catalogs")
	_test_catalog_and_zone_topology()
	_test_checkpoint_location_and_encounter_events()
	_test_transition_gates_and_objective_dag()
	_test_campaign_save_restore_and_rewards()
	_test_paid_xp_reconciliation()
	_test_invalid_campaign_restore()
	print("Godot M8 campaign/world tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_catalog_and_zone_topology() -> void:
	_check(_campaign_catalog.get_campaign().content_id == "campaign.eldersong_chapter_one", "catalog should expose the authored Eldersong campaign manifest")
	_check(_campaign_catalog.get_all_zone_ids().size() == 3, "campaign should include three independently navigable zones")
	_check(_campaign_catalog.starting_zone_id() == "zone.benchmark_meadow", "new campaign should start in Verdant Meadow")
	_check(_campaign_catalog.starting_checkpoint_id() == "chk.meadow_waygate", "new campaign should start with the Waygate checkpoint active")
	for zone_id: String in _campaign_catalog.get_all_zone_ids():
		var zone: ZoneDefinitionResource = _campaign_catalog.get_zone(zone_id)
		var grid: NavGrid2D = _campaign_catalog.get_nav_grid(zone_id)
		_check(zone != null and grid != null, "every campaign zone should own a validated navigation grid")
		_check(grid.is_world_point_clear(zone.default_entry), "every zone default entry should be walkable")
	var detached_grid: NavGrid2D = _campaign_catalog.get_nav_grid("zone.ancient_ruins")
	detached_grid.build(Vector2(-2, -2), Vector2(2, 2), 0.5, 0.1, 1.0, [])
	_check(_campaign_catalog.get_nav_grid("zone.ancient_ruins").width == 64, "catalog navigation access should return detached grids, not mutable backing state")
	_check(_campaign_catalog.transitions_for_zone("zone.ancient_ruins").size() == 2, "Forgotten Ruins should expose its two authored exits")
	_check(_campaign_catalog.checkpoints_for_zone("zone.crystal_sanctuary").size() == 1, "Crystal Sanctuary should expose its authored checkpoint")
	_check(_campaign_catalog.spawn_ids_for_encounter("enc.ruins_warden").size() == 2, "encounter spawn IDs should be derived deterministically from spawn count")
	_check(_campaign_catalog.encounter_for_spawn("spawn.ruins_warden_02") == "enc.ruins_warden", "spawn-to-encounter index should be stable")

func _test_checkpoint_location_and_encounter_events() -> void:
	var runtime: CampaignRuntime = _new_runtime()
	var far_checkpoint: Dictionary = runtime.activate_checkpoint("chk.meadow_waygate", Vector2(10, 10))
	_check(not bool(far_checkpoint.get("ok", false)), "checkpoint interaction should enforce its authored radius")
	var checkpoint: Dictionary = runtime.activate_checkpoint("chk.meadow_waygate", Vector2(-2, 2))
	_check(bool(checkpoint.get("ok", false)) and runtime.active_checkpoint_id == "chk.meadow_waygate", "in-range checkpoint activation should update active checkpoint")
	_check(runtime.completed_objective_ids.has("obj.activate_waygate"), "checkpoint event should complete the matching objective")
	_check(int(checkpoint["outcome"]["granted_xp"]) == 10, "checkpoint objective should grant its idempotent reward XP")
	var duplicate_checkpoint: Dictionary = runtime.activate_checkpoint("chk.meadow_waygate", Vector2(-2, 2))
	_check(bool(duplicate_checkpoint.get("ok", false)) and int(duplicate_checkpoint["outcome"]["granted_xp"]) == 0, "repeated checkpoint activation must not grant reward twice")
	var location: Dictionary = runtime.apply_event("location_reached", "loc.meadow_spring")
	_check(bool(location.get("ok", false)) and runtime.completed_objective_ids.has("obj.find_meadow_spring"), "location trigger event should complete its objective")
	_check(int(location["granted_xp"]) == 15, "location objective should grant its authored reward")
	_check(runtime.encounter_status("enc.meadow_vanguard", 0, PackedStringArray()) == "not_activated", "encounter without living spawns or paid XP should be dormant")
	_check(not bool(runtime.apply_event("enemy_spawn_defeated", "spawn.meadow_vanguard_01").get("ok", false)), "spawn defeat event must require the matching enemy XP ledger entry")
	_check(not bool(runtime.apply_event("encounter_cleared", "enc.meadow_vanguard").get("ok", false)), "encounter cannot clear while any authored spawn remains unpaid")
	var paid: PackedStringArray = PackedStringArray(["spawn.meadow_vanguard_01"])
	var cleared: Dictionary = runtime.apply_event("enemy_spawn_defeated", "spawn.meadow_vanguard_01", paid)
	_check(bool(cleared.get("ok", false)) and runtime.cleared_encounter_ids.has("enc.meadow_vanguard"), "final paid enemy spawn should clear its encounter")
	_check(runtime.completed_objective_ids.has("obj.clear_meadow_vanguard"), "encounter clear should complete the meadow objective")
	_check(int(cleared["granted_xp"]) == 55, "encounter and objective rewards should aggregate exactly once")
	var duplicate_clear: Dictionary = runtime.apply_event("enemy_spawn_defeated", "spawn.meadow_vanguard_01", paid)
	_check(int(duplicate_clear["granted_xp"]) == 0 and duplicate_clear["claimed_rewards"].is_empty(), "repeated enemy death should not duplicate campaign rewards")
	_check(runtime.encounter_status("enc.meadow_vanguard", 0, paid) == "permanently_cleared", "cleared encounter should remain permanently cleared")

func _test_transition_gates_and_objective_dag() -> void:
	var runtime: CampaignRuntime = _new_runtime()
	var locked: Dictionary = runtime.try_use_transition("tr.meadow_to_ruins", Vector2(14, 0))
	_check(not bool(locked.get("ok", false)) and locked.get("error", "") == "transition_locked", "objective-gated transition must remain locked before encounter completion")
	var out_of_range: Dictionary = runtime.try_use_transition("tr.meadow_to_ruins", Vector2.ZERO)
	_check(not bool(out_of_range.get("ok", false)) and out_of_range.get("error", "") == "transition_out_of_range", "transition interaction should enforce range")
	var paid: PackedStringArray = PackedStringArray(["spawn.meadow_vanguard_01"])
	runtime.apply_event("enemy_spawn_defeated", "spawn.meadow_vanguard_01", paid)
	var transition: Dictionary = runtime.try_use_transition("tr.meadow_to_ruins", Vector2(14, 0))
	_check(bool(transition.get("ok", false)) and runtime.current_zone_id == "zone.ancient_ruins", "unlocked transition should change active zone")
	_check(runtime.visited_zone_ids.has("zone.ancient_ruins"), "zone transition should record visited destination")
	_check(runtime.completed_objective_ids.has("obj.enter_ancient_ruins"), "zone-enter event should complete the dependent objective immediately")
	_check(int(transition["outcome"]["granted_xp"]) == 25, "zone-entry objective should grant its reward once")
	_check(runtime.active_objective_ids.has("obj.clear_ruins_warden") and runtime.active_objective_ids.has("obj.activate_ruins_shrine"), "objective DAG should activate both newly eligible Ruins objectives")
	var wrong_checkpoint: Dictionary = runtime.activate_checkpoint("chk.meadow_waygate", Vector2(0, 0))
	_check(not bool(wrong_checkpoint.get("ok", false)), "checkpoint from another zone must not activate")
	var shrine: Dictionary = runtime.activate_checkpoint("chk.ruins_shrine", Vector2.ZERO)
	_check(bool(shrine.get("ok", false)) and runtime.active_checkpoint_id == "chk.ruins_shrine", "Ruins checkpoint should activate in its owning zone")
	var spawn_ids: PackedStringArray = _campaign_catalog.spawn_ids_for_encounter("enc.ruins_warden")
	var one_paid: PackedStringArray = PackedStringArray([spawn_ids[0]])
	var first_spawn_event: Dictionary = runtime.apply_event("enemy_spawn_defeated", spawn_ids[0], one_paid)
	_check(runtime.completed_objective_ids.has("obj.defeat_warden_first_spawn"), "spawn-specific objective should complete on its exact enemy spawn event")
	_check(int(first_spawn_event["granted_xp"]) == 10, "spawn-specific objective should grant its own reward")
	_check(not runtime.cleared_encounter_ids.has("enc.ruins_warden"), "encounter should remain uncleared until every spawn is paid")
	_check(runtime.encounter_status("enc.ruins_warden", 1, one_paid) == "active", "partially defeated encounter should remain active")
	var all_paid: PackedStringArray = PackedStringArray(spawn_ids)
	var final: Dictionary = runtime.apply_event("enemy_spawn_defeated", spawn_ids[1], all_paid)
	_check(runtime.cleared_encounter_ids.has("enc.ruins_warden"), "last paid spawn should clear the multi-spawn encounter")
	_check(runtime.completed_objective_ids.has("obj.clear_ruins_warden"), "Ruins encounter completion should advance the objective DAG")
	_check(int(final["granted_xp"]) == 95, "Ruins encounter and objective rewards should aggregate")
	var sanctuary: Dictionary = runtime.try_use_transition("tr.ruins_to_sanctuary", Vector2(14, 0))
	_check(bool(sanctuary.get("ok", false)) and runtime.current_zone_id == "zone.crystal_sanctuary", "cleared Ruins should unlock Crystal Pass")
	_check(runtime.completed_objective_ids.has("obj.enter_crystal_sanctuary"), "sanctuary arrival should complete zone objective")
	var sanctuary_checkpoint: Dictionary = runtime.activate_checkpoint("chk.sanctuary_altar", Vector2.ZERO)
	_check(bool(sanctuary_checkpoint.get("ok", false)) and runtime.active_checkpoint_id == "chk.sanctuary_altar", "sanctuary checkpoint should activate")
	var sanctuary_paid: PackedStringArray = PackedStringArray(["spawn.sanctuary_guardians_01"])
	var final_encounter: Dictionary = runtime.apply_event("enemy_spawn_defeated", "spawn.sanctuary_guardians_01", sanctuary_paid)
	_check(runtime.completed_objective_ids.has("obj.reclaim_sanctuary"), "final encounter should complete sanctuary objective")
	_check(int(final_encounter["granted_xp"]) == 150, "sanctuary encounter and objective should grant exact XP")

func _test_campaign_save_restore_and_rewards() -> void:
	var runtime: CampaignRuntime = _new_runtime()
	var paid: PackedStringArray = PackedStringArray(["spawn.meadow_vanguard_01"])
	runtime.activate_checkpoint("chk.meadow_waygate", Vector2(-2, 2))
	runtime.apply_event("enemy_spawn_defeated", "spawn.meadow_vanguard_01", paid)
	runtime.try_use_transition("tr.meadow_to_ruins", Vector2(14, 0))
	var capture: Dictionary = CampaignPersistence.capture(runtime)
	_check(bool(capture.get("ok", false)), "campaign runtime should capture into typed M2 SavedCampaignState")
	var restored: Dictionary = CampaignPersistence.restore(capture["campaign"], _campaign_catalog, paid)
	_check(bool(restored.get("ok", false)), "campaign DTO should restore detached runtime state")
	var restored_runtime: CampaignRuntime = restored["runtime"]
	_check(restored_runtime.current_zone_id == "zone.ancient_ruins", "campaign save should preserve current zone")
	_check(restored_runtime.active_checkpoint_id == "chk.meadow_waygate", "campaign save should preserve active checkpoint across zones")
	_check(restored_runtime.visited_zone_ids.has("zone.ancient_ruins") and restored_runtime.completed_objective_ids.has("obj.enter_ancient_ruins"), "campaign save should preserve visited zones and objective progress")
	var duplicate: Dictionary = restored_runtime.apply_event("encounter_cleared", "enc.meadow_vanguard", paid)
	_check(int(duplicate["granted_xp"]) == 0, "restored consumed reward IDs should prevent duplicate encounter reward")
	var recovery: Dictionary = restored_runtime.compute_death_recovery()
	_check(recovery["zone_id"] == "zone.benchmark_meadow" and recovery["position"] == Vector2(-2, 2), "death recovery should return to last activated checkpoint even in a prior zone")
	var saved_dictionary: Dictionary = capture["campaign"].to_dictionary()
	var roundtrip: SavedCampaignState = SavedCampaignState.from_dictionary(saved_dictionary)
	_check(roundtrip.to_dictionary() == saved_dictionary and roundtrip.validate().is_empty(), "typed campaign DTO dictionary roundtrip should be lossless and canonical")
	var legacy_dictionary: Dictionary = saved_dictionary.duplicate(true)
	legacy_dictionary.erase("reached_location_ids")
	_check(SavedCampaignState.from_dictionary(legacy_dictionary).validate().is_empty(), "older campaign DTOs without reached-location ledger should remain readable")
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(4)
	var equipment: EquipmentState = EquipmentState.new()
	var item_ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var progression: ProgressionRuntime = ProgressionRuntime.new()
	progression.paid_enemy_xp_ids = paid.duplicate()
	var combined: Dictionary = InventoryPersistence.capture(inventory, equipment, item_ids, _item_catalog, progression, _load_passive_catalog(), runtime)
	_check(bool(combined.get("ok", false)), "combined M2 save projection should include campaign, progression, inventory and equipment")
	var full_restore: Dictionary = InventoryPersistence.restore(combined["state"], _item_catalog, 4, _load_passive_catalog(), _campaign_catalog)
	_check(bool(full_restore.get("ok", false)) and full_restore["campaign_runtime"].current_zone_id == "zone.ancient_ruins", "combined save restore should reconstruct campaign and item state")

func _test_paid_xp_reconciliation() -> void:
	var saved: SavedCampaignState = SavedCampaignState.new()
	saved.current_zone_id = "zone.benchmark_meadow"
	saved.visited_zone_ids = PackedStringArray(["zone.benchmark_meadow"])
	var paid: PackedStringArray = PackedStringArray(["spawn.meadow_vanguard_01"])
	var restored: Dictionary = CampaignPersistence.restore(saved, _campaign_catalog, paid)
	_check(bool(restored.get("ok", false)), "legacy save should reconcile paid XP against current campaign topology")
	var runtime: CampaignRuntime = restored["runtime"]
	_check(runtime.cleared_encounter_ids.has("enc.meadow_vanguard"), "all-paid encounter should reconcile to permanently cleared")
	_check(runtime.completed_objective_ids.has("obj.clear_meadow_vanguard"), "reconciled encounter should advance objective DAG")
	_check(int(restored["reconciliation_outcome"]["granted_xp"]) == 55, "reconciliation should return idempotent encounter/objective reward XP")

func _test_invalid_campaign_restore() -> void:
	var invalid_zone: SavedCampaignState = SavedCampaignState.new()
	invalid_zone.current_zone_id = "zone.missing_zone"
	invalid_zone.visited_zone_ids = PackedStringArray(["zone.missing_zone"])
	_check(not bool(CampaignPersistence.restore(invalid_zone, _campaign_catalog).get("ok", false)), "unknown current/visited zone should reject campaign restore")
	var unsorted: SavedCampaignState = SavedCampaignState.new()
	unsorted.visited_zone_ids = PackedStringArray(["zone.crystal_sanctuary", "zone.benchmark_meadow"])
	_check(not bool(CampaignPersistence.restore(unsorted, _campaign_catalog).get("ok", false)), "campaign save ID sets must use canonical sorted order")
	var duplicate_objective: SavedCampaignState = SavedCampaignState.new()
	duplicate_objective.active_objective_ids = PackedStringArray(["obj.clear_meadow_vanguard"])
	duplicate_objective.completed_objective_ids = PackedStringArray(["obj.clear_meadow_vanguard"])
	_check(not bool(CampaignPersistence.restore(duplicate_objective, _campaign_catalog).get("ok", false)), "objective may not be active and completed simultaneously")
	var bad_checkpoint: SavedCampaignState = SavedCampaignState.new()
	bad_checkpoint.active_checkpoint_id = "chk.unknown_checkpoint"
	_check(not bool(CampaignPersistence.restore(bad_checkpoint, _campaign_catalog).get("ok", false)), "unknown active checkpoint must reject campaign restore")

func _new_runtime() -> CampaignRuntime:
	var runtime: CampaignRuntime = CampaignRuntime.new()
	var result: Dictionary = runtime.initialize(_campaign_catalog)
	_check(bool(result.get("ok", false)), "fresh campaign runtime should initialize")
	return runtime

func _load_passive_catalog() -> PassiveCatalog:
	var loaded: Dictionary = ContentResourceLoader.new().load_registry("res://resources/definitions", PackedStringArray(["passive"]))
	var catalog: PassiveCatalog = PassiveCatalog.new()
	catalog.build_from_registry(loaded["registry"] as ContentRegistry)
	return catalog

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
