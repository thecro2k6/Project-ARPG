extends SceneTree

var _assertions: int = 0
var _failures: int = 0
var _passives: PassiveCatalog
var _items: ItemCatalog

func _initialize() -> void:
	var loaded: Dictionary = ContentResourceLoader.new().load_registry("res://resources/definitions", PackedStringArray(["item", "mod", "loot", "passive"]))
	_check(bool(loaded.get("ok", false)), "authored passive and item content should load through the shared registry")
	var registry: ContentRegistry = loaded["registry"] as ContentRegistry
	_passives = PassiveCatalog.new()
	_check(bool(_passives.build_from_registry(registry).get("ok", false)), "authored seven-node passive graph should validate")
	_items = ItemCatalog.new()
	_check(bool(_items.build_from_registry(registry).get("ok", false)), "authored item catalog should remain valid alongside passives")
	_test_passive_graph_and_modifiers()
	_test_xp_and_attribute_progression()
	_test_passive_allocation_refund_and_respec()
	_test_progression_save_restore_and_xp_idempotency()
	_test_character_stats_aggregation()
	_test_invalid_progression_restore()
	print("Godot M7 progression/stat tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_passive_graph_and_modifiers() -> void:
	_check(_passives.size() == 7, "passive catalog should contain the seven Rust baseline nodes")
	var ordered: PackedStringArray = _passives.ordered_ids()
	_check(ordered.size() == 7 and ordered[0] == "passive.battle_origin", "passive graph should provide stable topological ordering from its root")
	_check(_passives.dependents_of("passive.battle_origin").size() == 3, "Battle Origin should expose three direct dependent nodes")
	var root: PassiveDefinitionResource = _passives.get_definition("passive.battle_origin")
	_check(root.modifiers.size() == 2, "Battle Origin should preserve its two stat modifiers")
	var modifiers: Dictionary = _passives.aggregate_modifiers(PackedStringArray(["passive.battle_origin", "passive.heavy_impact"]))
	_check(is_equal_approx(float(modifiers["flat_strike_damage"]), 3.5), "passive modifier aggregation should sum flat damage deterministically")
	_check(is_equal_approx(float(modifiers["max_health_bonus"]), 10.0) and is_equal_approx(float(modifiers["percent_strike_damage"]), 0.10), "passive modifier aggregation should sum independent stat keys")
	var a: PassiveDefinitionResource = _passive("passive.cycle_a", ["passive.cycle_b"])
	var b: PassiveDefinitionResource = _passive("passive.cycle_b", ["passive.cycle_a"])
	var invalid: PassiveCatalog = PassiveCatalog.new()
	_check(not bool(invalid.build([a, b]).get("ok", false)), "passive catalog must reject prerequisite cycles")

func _test_xp_and_attribute_progression() -> void:
	var progression: CharacterProgression = CharacterProgression.new()
	_check(progression.level == 1 and progression.xp == 0 and progression.xp_required_for_next_level() == 100, "fresh progression should start at level one with a 100 XP threshold")
	_check(not bool(progression.award_xp(0).get("ok", false)), "zero XP award must be rejected")
	_check(not bool(progression.award_xp(CharacterProgression.MAX_XP_AWARD + 1).get("ok", false)), "oversized XP event must be rejected")
	var first: Dictionary = progression.award_xp(60)
	_check(bool(first.get("ok", false)) and progression.level == 1 and progression.xp == 60, "partial XP should carry toward next level")
	var second: Dictionary = progression.award_xp(110)
	_check(bool(second.get("ok", false)) and progression.level == 2 and progression.xp == 70, "XP awards should cross one threshold and retain excess")
	_check(progression.available_attribute_points == 2 and progression.available_passive_points == 1, "each level should grant two attribute and one passive point")
	_check(bool(progression.allocate_attribute(CharacterProgression.Attribute.MIGHT).get("ok", false)), "available attribute point should allocate to Might")
	_check(bool(progression.allocate_attribute(CharacterProgression.Attribute.MIGHT).get("ok", false)), "second attribute point should allocate independently")
	_check(progression.might == 7 and progression.available_attribute_points == 0, "Might allocation should increment score and conserve points")
	_check(not bool(progression.allocate_attribute(CharacterProgression.Attribute.VITALITY).get("ok", false)), "allocation without points must fail")
	_check(bool(progression.refund_attribute(CharacterProgression.Attribute.MIGHT).get("ok", false)) and progression.might == 6 and progression.available_attribute_points == 1, "attribute refund should return one point")
	var multi: CharacterProgression = CharacterProgression.new()
	var cap: Dictionary = multi.award_xp(1000000)
	_check(bool(cap.get("ok", false)) and multi.level == CharacterProgression.MAX_LEVEL and multi.xp == 0, "large valid XP award should clamp cleanly at max level")
	_check(multi.available_attribute_points == 18 and multi.available_passive_points == 9, "multi-level advancement should conserve all points earned")
	_check(multi.xp_required_for_next_level() == 0 and multi.xp_fraction() == 1.0, "max level should have no next XP threshold")
	_check(bool(progression.validate(_passives).is_empty()), "normal attribute progression should satisfy conservation invariants")

func _test_passive_allocation_refund_and_respec() -> void:
	var progression: CharacterProgression = CharacterProgression.new()
	progression.award_xp(100)
	_check(not bool(progression.allocate_passive("passive.heavy_impact", _passives).get("ok", false)), "dependent passive should reject allocation before its prerequisite")
	_check(bool(progression.allocate_passive("passive.battle_origin", _passives).get("ok", false)), "root passive should allocate with one point")
	_check(progression.available_passive_points == 0, "passive allocation should consume its authored point cost")
	progression.award_xp(200)
	_check(bool(progression.allocate_passive("passive.heavy_impact", _passives).get("ok", false)), "dependent passive should allocate after prerequisite and point award")
	_check(not bool(progression.refund_passive("passive.battle_origin", _passives).get("ok", false)), "root passive refund must reject allocated dependents")
	_check(bool(progression.refund_passive("passive.heavy_impact", _passives).get("ok", false)), "leaf passive should refund cleanly")
	_check(bool(progression.refund_passive("passive.battle_origin", _passives).get("ok", false)), "root passive should refund after dependents are removed")
	_check(progression.available_passive_points == 2, "passive refunds should restore exact point cost")
	progression.allocate_attribute(CharacterProgression.Attribute.AGILITY)
	progression.allocate_passive("passive.battle_origin", _passives)
	var modifiers: Dictionary = progression.stat_modifiers(_passives)
	_check(is_equal_approx(float(modifiers["movement_speed_percent"]), 0.015), "Agility should grant its authored movement-speed bonus")
	_check(is_equal_approx(float(modifiers["max_health_bonus"]), 10.0), "allocated root passive should contribute max health")
	progression.respec_all()
	_check(progression.might == 5 and progression.vitality == 5 and progression.agility == 5, "respec should restore all base attributes")
	_check(progression.allocated_passive_ids.is_empty(), "respec should clear allocated passives")
	_check(progression.available_attribute_points == 4 and progression.available_passive_points == 2, "respec should return all level-earned points")
	_check(progression.validate(_passives).is_empty(), "respec should preserve point-conservation invariants")

func _test_progression_save_restore_and_xp_idempotency() -> void:
	var runtime: ProgressionRuntime = ProgressionRuntime.new()
	var first: Dictionary = runtime.award_enemy_xp("spawn.ashen_stalker_01", 60)
	_check(bool(first.get("ok", false)) and not bool(first.get("duplicate", true)), "first enemy death should award XP")
	var duplicate: Dictionary = runtime.award_enemy_xp("spawn.ashen_stalker_01", 60)
	_check(bool(duplicate.get("ok", false)) and bool(duplicate.get("duplicate", false)), "repeated enemy death event must not pay XP twice")
	_check(runtime.progression.xp == 60 and runtime.paid_enemy_xp_ids.size() == 1, "XP idempotency should preserve one reward and one stable spawn ID")
	runtime.progression.award_xp(40)
	runtime.progression.allocate_attribute(CharacterProgression.Attribute.VITALITY)
	runtime.progression.allocate_passive("passive.battle_origin", _passives)
	var captured: Dictionary = ProgressionPersistence.capture(runtime, _passives)
	_check(bool(captured.get("ok", false)), "progression runtime should capture into typed M2 save DTOs")
	var restored: Dictionary = ProgressionPersistence.restore(captured["progression"], captured["paid_enemy_xp_ids"], _passives)
	_check(bool(restored.get("ok", false)), "typed progression DTO should restore a detached runtime candidate")
	var restored_runtime: ProgressionRuntime = restored["runtime"]
	_check(restored_runtime.progression.level == 2 and restored_runtime.progression.xp == 0, "progression save should preserve level and XP")
	_check(restored_runtime.progression.vitality == 6 and restored_runtime.progression.allocated_passive_ids.has("passive.battle_origin"), "progression save should preserve attributes and allocated passives")
	_check(restored_runtime.paid_enemy_xp_ids == runtime.paid_enemy_xp_ids, "progression save should preserve paid enemy XP IDs")
	_check(bool(restored_runtime.award_enemy_xp("spawn.ashen_stalker_01", 60).get("duplicate", false)), "restored paid IDs must prevent repeated XP awards")

func _test_character_stats_aggregation() -> void:
	var progression: CharacterProgression = CharacterProgression.new()
	progression.award_xp(100)
	progression.allocate_attribute(CharacterProgression.Attribute.MIGHT)
	progression.allocate_attribute(CharacterProgression.Attribute.VITALITY)
	progression.allocate_passive("passive.battle_origin", _passives)
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(4)
	var equipment: EquipmentState = EquipmentState.new()
	var sword: Dictionary = ItemInstance.create("00000000000000a1", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [], _items)
	inventory.add_item(sword["item"], _items)
	equipment.equip_from_inventory(inventory, 0, _items)
	var stats: Dictionary = CharacterStatsRuntime.aggregate(progression.stat_modifiers(_passives), {}, equipment, _items)
	_check(is_equal_approx(float(stats["max_health"]), 118.0), "effective health should combine Vitality and passive bonus")
	_check(is_equal_approx(float(stats["flat_strike_damage"]), 6.5), "effective flat damage should combine Might, passive and weapon implicit")
	_check(is_equal_approx(float(stats["damage_multiplier"]), 1.03), "effective damage multiplier should include Might percentage")
	_check(is_equal_approx(CharacterStatsRuntime.compute_effective_skill_damage(12.0, stats), 19.055), "effective skill damage should combine base, flat and percentage modifiers")
	var debuffed: Dictionary = CharacterStatsRuntime.aggregate({"percent_strike_damage": -0.5, "movement_speed_percent": -2.0}, {}, null, null)
	_check(is_equal_approx(float(debuffed["damage_multiplier"]), 0.5), "negative percentage modifier should remain meaningful rather than being discarded")
	_check(is_equal_approx(float(debuffed["movement_speed_multiplier"]), 0.1), "movement speed should clamp to its lower safety bound")

func _test_invalid_progression_restore() -> void:
	var invalid: SaveGameState.SavedProgression = SaveGameState.SavedProgression.new()
	invalid.level = 2
	invalid.xp_u64 = Unsigned64Codec.encode(200)
	invalid.available_attribute_points = 2
	invalid.available_passive_points = 1
	_check(not bool(CharacterProgression.from_saved_state(invalid, _passives).get("ok", false)), "saved XP at or above next-level threshold must be rejected")
	var invalid_points: SaveGameState.SavedProgression = SaveGameState.SavedProgression.new()
	invalid_points.level = 2
	invalid_points.xp_u64 = Unsigned64Codec.encode(0)
	invalid_points.available_attribute_points = 1
	invalid_points.available_passive_points = 1
	_check(not bool(CharacterProgression.from_saved_state(invalid_points, _passives).get("ok", false)), "saved point totals must match level-earned points")
	var duplicate_paid: PackedStringArray = PackedStringArray(["spawn.duplicate", "spawn.duplicate"])
	_check(not bool(ProgressionPersistence.restore(CharacterProgression.new().to_saved_state(), duplicate_paid, _passives).get("ok", false)), "duplicate paid XP spawn IDs must be rejected during restore")
	var unsorted_paid: PackedStringArray = PackedStringArray(["spawn.zulu", "spawn.alpha"])
	_check(not bool(ProgressionPersistence.restore(CharacterProgression.new().to_saved_state(), unsorted_paid, _passives).get("ok", false)), "paid XP IDs must use canonical sorted order")
	var unsorted_progression: CharacterProgression = CharacterProgression.new()
	unsorted_progression.award_xp(300)
	unsorted_progression.allocate_passive("passive.battle_origin", _passives)
	unsorted_progression.allocated_passive_ids = PackedStringArray(["passive.heavy_impact", "passive.battle_origin"])
	var unsorted_runtime: ProgressionRuntime = ProgressionRuntime.new()
	unsorted_runtime.progression = unsorted_progression
	_check(not bool(ProgressionPersistence.capture(unsorted_runtime, _passives).get("ok", false)), "passive ownership order should be canonical")

func _passive(passive_id: String, prerequisites: Array[String]) -> PassiveDefinitionResource:
	var definition: PassiveDefinitionResource = PassiveDefinitionResource.new()
	definition.content_id = passive_id
	definition.display_name = passive_id
	definition.description = "Test passive node"
	definition.prerequisite_ids = prerequisites
	definition.modifiers = [{"stat": "flat_strike_damage", "value": 1.0}]
	return definition

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
