extends SceneTree

var _assertions: int = 0
var _failures: int = 0
var _catalog: ItemCatalog

const NavGrid2D = preload("res://scripts/domain/nav_grid_2d.gd")

func _initialize() -> void:
	var baseline: Dictionary = ItemCatalog.build_baseline()
	_check(bool(baseline.get("ok", false)), "baseline item/modifier catalog should validate")
	_catalog = baseline.get("catalog") as ItemCatalog
	_check(_catalog.item_ids().size() == 6, "baseline catalog should contain six item definitions")
	_check(_catalog.modifier_ids_for_category("weapon").size() == 3, "weapon category should expose three eligible modifiers")
	_test_authored_resource_catalog()
	_test_item_instance_and_save_roundtrip()
	_test_instance_id_generator()
	_test_inventory_transactions()
	_test_equipment_transactions_and_comparison()
	_test_deterministic_loot()
	_test_pickup_approach_and_atomic_collection()
	_test_inventory_equipment_save_restore()
	_test_full_inventory_save_projection()
	print("Godot M6 item/inventory/loot tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)


func _test_authored_resource_catalog() -> void:
	var loaded: Dictionary = ContentResourceLoader.new().load_registry("res://resources/definitions", PackedStringArray(["item", "mod", "loot"]))
	_check(bool(loaded.get("ok", false)), "authored item/modifier/loot Resource directories should load through ContentResourceLoader")
	var registry: ContentRegistry = loaded.get("registry") as ContentRegistry
	_check(registry.get_ids("item").size() == 6, "authored content should provide six item Resources")
	_check(registry.get_ids("mod").size() == 5, "authored content should provide five modifier Resources")
	_check(registry.get_ids("loot").size() == 3, "authored content should provide three loot table Resources, including Echo replay loot")
	_check(registry.has_definition("loot.obsidian_echo"), "Echo replay should use its dedicated item-only loot table")
	var catalog: ItemCatalog = ItemCatalog.new()
	_check(bool(catalog.build_from_registry(registry).get("ok", false)), "runtime item catalog should build from validated authored Resource snapshots")
	_check(catalog.get_item("item.iron_cleaver").implicit_modifiers.size() == 1, "authored weapon Resource should preserve its implicit modifier")

func _test_item_instance_and_save_roundtrip() -> void:
	var normal: ItemInstance = _make_item("0000000000000001", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [])
	_check(normal != null, "normal weapon instance should validate")
	var magic: ItemInstance = _make_item("0000000000000002", "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}])
	_check(magic != null, "magic weapon with one eligible modifier should validate")
	var rare: ItemInstance = _make_item("0000000000000003", "item.iron_cleaver", ItemInstance.Rarity.RARE, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}, {"modifier_id": "mod.of_precision", "value": 0.15}])
	_check(rare != null, "rare weapon with two distinct eligible modifiers should validate")
	var supply: ItemInstance = _make_item("0000000000000004", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 10, [])
	_check(supply != null, "normal stackable supply should validate")
	_check(not _make_item("0000000000000005", "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, []), "magic rarity without one affix should be rejected")
	_check(not _make_item("0000000000000006", "item.ashen_shard", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}]), "supply items must remain normal without affixes")
	_check(not _make_item("0000000000000007", "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 2, [{"modifier_id": "mod.of_brutality", "value": 3.0}]), "equippable item stacks must remain one")
	_check(not _make_item("0000000000000008", "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_vitality", "value": 25.0}]), "ineligible category affix must be rejected")
	_check(not _make_item("0000000000000009", "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_brutality", "value": 3.1}]), "forged modifier value must be rejected")
	_check(not _make_item("000000000000000a", "item.iron_cleaver", ItemInstance.Rarity.RARE, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}, {"modifier_id": "mod.of_brutality", "value": 3.0}]), "duplicate affixes must be rejected")
	_check(magic.display_name(_catalog.get_item(magic.definition_id), _catalog) == "Iron Cleaver of Brutality", "magic display name should include its rolled affix")
	var saved: SaveGameState.SavedItem = rare.to_saved_item()
	_check(saved.validate().is_empty(), "typed M2 save item DTO should accept a valid rare instance")
	var restored: Dictionary = ItemInstance.from_saved_item(saved, _catalog)
	_check(bool(restored.get("ok", false)), "item should restore from the typed save DTO")
	_check((restored["item"] as ItemInstance).to_saved_item().to_dictionary() == saved.to_dictionary(), "item save roundtrip should preserve IDs, rarity, quantity and modifier values")
	_check(_catalog.combined_modifiers(magic).size() == 2, "combined item modifiers should include base implicit and rolled modifier")

func _test_instance_id_generator() -> void:
	var generator: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var first: Dictionary = generator.allocate()
	var second: Dictionary = generator.allocate()
	_check(first["instance_id_u64"] == "0000000000000001" and second["instance_id_u64"] == "0000000000000002", "instance ID generator should allocate monotonic IDs")
	_check(generator.next_id_u64 == "0000000000000003", "generator should retain the next unissued ID")
	_check(not generator.initialize("0000000000000000"), "zero next ID must be rejected")
	_check(generator.initialize("fffffffffffffffe"), "generator should accept maximum-minus-one")
	var near_max: Dictionary = generator.allocate()
	_check(bool(near_max.get("ok", false)) and near_max["instance_id_u64"] == "fffffffffffffffe", "generator should allocate maximum-minus-one")
	_check(not bool(generator.allocate().get("ok", false)), "generator should fail closed before unsigned overflow")
	_check(generator.initialize("0000000000000001") and generator.advance_past("0000000000000010"), "save restore should advance past existing instance IDs")
	_check(generator.next_id_u64 == "0000000000000011", "advance_past should preserve monotonic ID allocation")

func _test_inventory_transactions() -> void:
	var inventory: InventoryState = InventoryState.new()
	_check(inventory.initialize(4), "inventory should initialize with fixed capacity")
	var shard_a: ItemInstance = _make_item("0000000000000010", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 8, [])
	var shard_b: ItemInstance = _make_item("0000000000000011", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 5, [])
	_check(bool(inventory.add_item(shard_a, _catalog).get("ok", false)), "first supply stack should be inserted")
	var merged_add: Dictionary = inventory.add_item(shard_b, _catalog)
	_check(bool(merged_add.get("ok", false)) and inventory.get_item(0).quantity == 10 and inventory.get_item(1).quantity == 3, "add should fill compatible stack then place remainder in a free slot")
	_check(not bool(inventory.add_item(shard_a, _catalog).get("ok", false)), "duplicate item instance ID must be rejected")
	_check(bool(inventory.split_stack(1, 2, 1, "0000000000000012", _catalog).get("ok", false)), "valid stack split should create a new unique instance")
	_check(inventory.get_item(1).quantity == 2 and inventory.get_item(2).quantity == 1, "split should conserve stack quantity")
	_check(not bool(inventory.split_stack(1, 3, 2, "0000000000000013", _catalog).get("ok", false)), "split may not consume the entire source stack")
	_check(bool(inventory.move_or_merge(2, 0, _catalog).get("ok", false)), "move should swap when target stack is full")
	_check(inventory.get_item(0).quantity == 1 and inventory.get_item(2).quantity == 10, "full-stack move should swap without losing items")
	_check(not bool(inventory.consume_definition_quantity("item.ashen_shard", 99).get("ok", false)), "insufficient consume must fail atomically")
	var before: int = inventory.quantity_of("item.ashen_shard")
	_check(bool(inventory.consume_definition_quantity("item.ashen_shard", 6).get("ok", false)), "valid multi-stack consume should succeed")
	_check(inventory.quantity_of("item.ashen_shard") == before - 6, "consume should subtract exact requested quantity")
	_check(inventory.validate(_catalog).is_empty(), "inventory should retain unique valid item instances after transactions")
	var weapon: ItemInstance = _make_item("0000000000000014", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [])
	_check(bool(inventory.add_item(weapon, _catalog).get("ok", false)), "inventory should accept equippable items")
	_check(inventory.capacity() == 4 and inventory.used_slots() <= 4, "inventory capacity should remain bounded")

func _test_equipment_transactions_and_comparison() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(4)
	var equipment: EquipmentState = EquipmentState.new()
	var cleaver: ItemInstance = _make_item("0000000000000020", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [])
	var maul: ItemInstance = _make_item("0000000000000021", "item.oak_maul", ItemInstance.Rarity.NORMAL, 1, [])
	var armor: ItemInstance = _make_item("0000000000000022", "item.tattered_brigandine", ItemInstance.Rarity.NORMAL, 1, [])
	inventory.add_item(cleaver, _catalog)
	inventory.add_item(maul, _catalog)
	inventory.add_item(armor, _catalog)
	var first_equip: Dictionary = equipment.equip_from_inventory(inventory, 0, _catalog)
	_check(bool(first_equip.get("ok", false)) and equipment.get_item("weapon").definition_id == "item.iron_cleaver", "weapon should equip into compatible slot")
	_check(inventory.get_item(0) == null, "equipped candidate should leave its inventory slot")
	var swap_equip: Dictionary = equipment.equip_from_inventory(inventory, 1, _catalog)
	_check(bool(swap_equip.get("ok", false)) and equipment.get_item("weapon").definition_id == "item.oak_maul", "new weapon should replace the existing weapon")
	_check(inventory.get_item(1).definition_id == "item.iron_cleaver", "displaced weapon should atomically occupy the candidate inventory slot")
	var compare: Dictionary = EquipmentState.compare_item_with_equipped(inventory.get_item(1), equipment, _catalog)
	_check(bool(compare.get("ok", false)) and compare["slot"] == "weapon", "item comparison should resolve the compatible equipment slot")
	_check(compare["deltas"].size() == 1 and is_equal_approx(compare["deltas"][0]["delta"], -2.0), "item comparison should calculate deterministic implicit stat delta")
	var armor_equip: Dictionary = equipment.equip_from_inventory(inventory, 2, _catalog)
	_check(bool(armor_equip.get("ok", false)) and equipment.get_item("armor") != null, "armor should equip to armor slot")
	_check(equipment.validate(_catalog, inventory).is_empty(), "equipment and inventory should have unique compatible ownership")
	var unequip: Dictionary = equipment.unequip_to_inventory(inventory, "weapon", _catalog)
	_check(bool(unequip.get("ok", false)) and equipment.get_item("weapon") == null, "unequip should transfer gear into first free inventory slot")
	var supply: ItemInstance = _make_item("0000000000000023", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 1, [])
	inventory.add_item(supply, _catalog)
	var full_equipment: EquipmentState = EquipmentState.new()
	var full_inventory: InventoryState = InventoryState.new()
	full_inventory.initialize(1)
	full_inventory.add_item(_make_item("0000000000000024", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, []), _catalog)
	full_equipment.equip_from_inventory(full_inventory, 0, _catalog)
	full_inventory.add_item(_make_item("0000000000000025", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 1, []), _catalog)
	_check(not bool(full_equipment.unequip_to_inventory(full_inventory, "weapon", _catalog).get("ok", false)), "unequip must fail without mutating equipment when inventory is full")
	_check(full_equipment.get_item("weapon") != null, "failed unequip must retain equipped ownership")

func _test_deterministic_loot() -> void:
	var tables: Array[Resource] = LootRuntime.build_baseline_tables()
	_check(tables.size() == 2, "baseline loot catalog should include stalker and mauler tables")
	var stalker: LootTableDefinitionResource = tables[0] as LootTableDefinitionResource
	_check(stalker.validate().is_empty(), "baseline stalker loot table should validate")
	var generator_a: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var generator_b: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var seed: int = LootRuntime.encounter_drop_seed(0x12345678, 3)
	var roll_a: Dictionary = LootRuntime.roll_table(stalker, _catalog, generator_a, seed)
	var roll_b: Dictionary = LootRuntime.roll_table(stalker, _catalog, generator_b, seed)
	_check(bool(roll_a.get("ok", false)) and bool(roll_b.get("ok", false)), "baseline deterministic loot rolls should succeed")
	_check(_drops_to_dictionaries(roll_a["drops"]) == _drops_to_dictionaries(roll_b["drops"]), "same encounter seed should produce identical drops and IDs")
	_check(generator_a.next_id_u64 == generator_b.next_id_u64, "deterministic loot rolls should allocate identical ID sequences")
	for drop: ItemInstance in roll_a["drops"]:
		_check(_catalog.validate_instance(drop).is_empty(), "every generated drop should validate against item catalog")
		_check(drop.rarity != ItemInstance.Rarity.RARE or drop.rolled_modifiers.size() == 2, "rare loot should carry two distinct affixes")
	var empty_table: LootTableDefinitionResource = LootTableDefinitionResource.new()
	empty_table.content_id = "loot.empty_test"
	empty_table.display_name = "Empty Test"
	empty_table.no_drop_weight = 100
	empty_table.minimum_rolls = 1
	empty_table.maximum_rolls = 1
	var empty_roll: Dictionary = LootRuntime.roll_table(empty_table, _catalog, ItemInstanceIdGenerator.new(), 7)
	_check(bool(empty_roll.get("ok", false)) and empty_roll["drops"].is_empty(), "no-drop-only table should resolve to no items")
	var invalid_table: LootTableDefinitionResource = LootTableDefinitionResource.new()
	invalid_table.content_id = "loot.invalid_test"
	invalid_table.display_name = "Invalid Test"
	invalid_table.no_drop_weight = 0
	invalid_table.item_ids = ["item.ashen_shard"]
	invalid_table.weights = [1]
	invalid_table.minimum_quantities = [1]
	invalid_table.maximum_quantities = [11]
	invalid_table.normal_rarity_weights = [100]
	invalid_table.magic_rarity_weights = [0]
	invalid_table.rare_rarity_weights = [0]
	_check(not bool(LootRuntime.roll_table(invalid_table, _catalog, ItemInstanceIdGenerator.new(), 1).get("ok", false)), "loot quantity exceeding max stack must be rejected")


func _test_pickup_approach_and_atomic_collection() -> void:
	var grid: NavGrid2D = NavGrid2D.new()
	_check(bool(grid.build(Vector2(-16, -16), Vector2(16, 16), 0.5, 0.45, 4.0, []).get("ok", false)), "pickup navigation grid should build")
	var pickup: PickupRuntime = PickupRuntime.new()
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(2)
	var item: ItemInstance = _make_item("0000000000000030", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 3, [])
	var spawned: Dictionary = pickup.spawn_drop(item, Vector2.ZERO, grid, _catalog, 0)
	_check(bool(spawned.get("ok", false)), "valid item should spawn as a world drop")
	var drop: WorldItemDrop = spawned["drop"]
	_check(grid.is_world_point_clear(drop.position), "world drop placement should resolve to walkable ground")
	var click: Dictionary = pickup.request_click(drop.position, Vector2.ZERO, true)
	_check(bool(click.get("ok", false)) and click["status"] == "ready", "clicking a nearby drop should request collection")
	var collected: Dictionary = pickup.step(Vector2.ZERO, inventory, _catalog)
	_check(bool(collected.get("ok", false)) and collected["status"] == "collected", "nearby drop should transfer into inventory")
	_check(pickup.get_drops_snapshot().is_empty() and inventory.quantity_of("item.ashen_shard") == 3, "successful pickup should remove world drop and preserve item quantity")
	var far_item: ItemInstance = _make_item("0000000000000031", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 2, [])
	var far_spawn: Dictionary = pickup.spawn_drop(far_item, Vector2(6, 0), grid, _catalog, 1)
	_check(bool(far_spawn.get("ok", false)), "far drop should spawn")
	var approach: Dictionary = pickup.request_pickup(far_item.instance_id_u64, Vector2.ZERO, true)
	_check(bool(approach.get("ok", false)) and approach["status"] == "approaching", "far explicit pickup should create an approach request")
	_check(pickup.step(Vector2.ZERO, inventory, _catalog)["status"] == "approaching", "approach request should remain pending outside pickup range")
	var reached: Dictionary = pickup.step(far_spawn["drop"].position, inventory, _catalog)
	_check(bool(reached.get("ok", false)) and reached["status"] == "collected", "pending pickup should complete after entering interaction range")
	var full_inventory: InventoryState = InventoryState.new()
	full_inventory.initialize(1)
	full_inventory.add_item(_make_item("0000000000000032", "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, []), _catalog)
	var blocked_item: ItemInstance = _make_item("0000000000000033", "item.oak_maul", ItemInstance.Rarity.NORMAL, 1, [])
	pickup.spawn_drop(blocked_item, Vector2.ZERO, grid, _catalog, 2)
	pickup.request_pickup(blocked_item.instance_id_u64, Vector2.ZERO, false)
	var rejected: Dictionary = pickup.step(Vector2.ZERO, full_inventory, _catalog)
	_check(not bool(rejected.get("ok", false)) and bool(rejected.get("drop_retained", false)), "full inventory should reject pickup without deleting the world drop")
	_check(pickup.get_drop(blocked_item.instance_id_u64) != null, "failed pickup should preserve the item in the world")
	full_inventory.remove_at(0)
	var retry: Dictionary = pickup.step(Vector2.ZERO, full_inventory, _catalog)
	_check(bool(retry.get("ok", false)) and retry["status"] == "collected", "retained pickup should succeed after inventory space becomes available")
	var table: LootTableDefinitionResource = LootRuntime.build_baseline_tables()[0] as LootTableDefinitionResource
	var generator: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var rolled: Dictionary = pickup.roll_encounter_drops("spawn.test_stalker", 12345, 0, table, Vector2.ZERO, grid, _catalog, generator)
	_check(bool(rolled.get("ok", false)) and pickup.has_processed_spawn("spawn.test_stalker"), "encounter death should roll and mark loot exactly once")
	var duplicate: Dictionary = pickup.roll_encounter_drops("spawn.test_stalker", 12345, 0, table, Vector2.ZERO, grid, _catalog, generator)
	_check(bool(duplicate.get("ok", false)) and bool(duplicate.get("duplicate", false)) and duplicate["drops"].is_empty(), "repeated death event must not duplicate loot")
	var zone_pickups: PickupRuntime = PickupRuntime.new()
	var zone_roll: Dictionary = zone_pickups.roll_encounter_drops("spawn.zone_meadow", 12345, 0, table, Vector2.ZERO, grid, _catalog, generator, "zone.benchmark_meadow")
	_check(bool(zone_roll.get("ok", false)) and not zone_pickups.get_drops_snapshot("zone.benchmark_meadow").is_empty(), "world drops should retain their authored zone identity")
	_check(zone_pickups.get_drops_snapshot("zone.ancient_ruins").is_empty(), "drops from another zone must not appear in the active zone snapshot")
	_check(not bool(zone_pickups.request_nearest(Vector2.ZERO, "zone.ancient_ruins").get("ok", false)), "pickup requests must not target drops belonging to another zone")

func _test_inventory_equipment_save_restore() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(5)
	var equipment: EquipmentState = EquipmentState.new()
	inventory.add_item(_make_item("0000000000000040", "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}]), _catalog)
	inventory.add_item(_make_item("0000000000000041", "item.ashen_shard", ItemInstance.Rarity.NORMAL, 7, []), _catalog)
	equipment.equip_from_inventory(inventory, 0, _catalog)
	var saved_inventory: Array[SavedInventorySlot] = inventory.to_saved_slots()
	var saved_equipment: SavedEquipmentState = equipment.to_saved_state()
	var restored_inventory: InventoryState = InventoryState.new()
	restored_inventory.initialize(5)
	_check(bool(restored_inventory.restore_from_saved_slots(saved_inventory, _catalog).get("ok", false)), "inventory should restore from M2 typed saved slots")
	var restored_equipment: EquipmentState = EquipmentState.new()
	_check(bool(restored_equipment.restore_from_saved_state(saved_equipment, _catalog, restored_inventory).get("ok", false)), "equipment should restore from M2 typed saved equipment")
	_check(restored_inventory.validate(_catalog).is_empty() and restored_equipment.validate(_catalog, restored_inventory).is_empty(), "restored inventory and equipment should preserve unique ownership")
	_check(restored_equipment.get_item("weapon").instance_id_u64 == "0000000000000040", "restored equipment should preserve the exact instance ID")
	_check(restored_inventory.quantity_of("item.ashen_shard") == 7, "restored inventory should preserve stack quantities")
	var duplicate_slots: Array[SavedInventorySlot] = saved_inventory.duplicate()
	duplicate_slots.append(saved_inventory[0])
	var before_id: String = restored_inventory.get_item(1).instance_id_u64 if restored_inventory.get_item(1) != null else ""
	var failed: Dictionary = restored_inventory.restore_from_saved_slots(duplicate_slots, _catalog)
	_check(not bool(failed.get("ok", false)), "duplicate saved slot should fail restore")
	_check((restored_inventory.get_item(1).instance_id_u64 if restored_inventory.get_item(1) != null else "") == before_id, "failed restore must leave existing inventory unchanged")


func _test_full_inventory_save_projection() -> void:
	var inventory: InventoryState = InventoryState.new()
	inventory.initialize(5)
	var equipment: EquipmentState = EquipmentState.new()
	var ids: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	var generated: Dictionary = ids.allocate()
	var sword: ItemInstance = _make_item(generated["instance_id_u64"], "item.iron_cleaver", ItemInstance.Rarity.MAGIC, 1, [{"modifier_id": "mod.of_brutality", "value": 3.0}])
	inventory.add_item(sword, _catalog)
	var armor_id: Dictionary = ids.allocate()
	var armor: ItemInstance = _make_item(armor_id["instance_id_u64"], "item.tattered_brigandine", ItemInstance.Rarity.NORMAL, 1, [])
	inventory.add_item(armor, _catalog)
	equipment.equip_from_inventory(inventory, 1, _catalog)
	var captured: Dictionary = InventoryPersistence.capture(inventory, equipment, ids, _catalog)
	_check(bool(captured.get("ok", false)), "inventory/equipment should capture into typed SaveGameState")
	var state: SaveGameState = captured["state"] as SaveGameState
	_check(state.validate().is_empty(), "captured full save state should pass M2 save validation")
	var restored: Dictionary = InventoryPersistence.restore(state, _catalog, 5)
	_check(bool(restored.get("ok", false)), "detached inventory/equipment restore should succeed")
	_check(restored["inventory"].validate(_catalog).is_empty() and restored["equipment"].validate(_catalog, restored["inventory"]).is_empty(), "restored ownership graph should be internally consistent")
	_check(restored["equipment"].get_item("armor").instance_id_u64 == armor.instance_id_u64, "full save projection should preserve equipped item identity")
	_check(restored["id_generator"].next_id_u64 == ids.next_id_u64, "save projection should preserve the next unique item ID")
	var invalid_state: SaveGameState = SaveGameState.new()
	invalid_state.next_item_instance_id_u64 = "0000000000000001"
	invalid_state.inventory_slots = state.inventory_slots
	invalid_state.equipment = state.equipment
	_check(not bool(InventoryPersistence.restore(invalid_state, _catalog, 5).get("ok", false)), "restore must reject next ID that can collide with saved ownership")
	var progression_state: SaveGameState = SaveGameState.new()
	progression_state.progression.level = 2
	progression_state.progression.available_attribute_points = 2
	progression_state.progression.available_passive_points = 1
	_check(not bool(InventoryPersistence.restore(progression_state, _catalog, 5).get("ok", false)), "non-default progression restore must require the passive catalog rather than silently discarding state")

func _make_item(instance_id: String, definition_id: String, rarity: ItemInstance.Rarity, quantity: int, modifiers: Array[Dictionary]) -> ItemInstance:
	var result: Dictionary = ItemInstance.create(instance_id, definition_id, rarity, quantity, modifiers, _catalog)
	return result.get("item") as ItemInstance if bool(result.get("ok", false)) else null

func _drops_to_dictionaries(drops: Array) -> Array[Dictionary]:
	var result: Array[Dictionary] = []
	for item: ItemInstance in drops: result.append(item.to_saved_item().to_dictionary())
	return result

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
