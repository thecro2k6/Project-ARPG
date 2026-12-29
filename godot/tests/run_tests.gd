extends SceneTree

## Small dependency-free test runner for deterministic domain contracts.
## Run: godot --headless --path godot --script res://tests/run_tests.gd

var _assertions: int = 0
var _failures: int = 0

func _initialize() -> void:
	_test_content_id_accepts_valid_values()
	_test_deterministic_rng_matches_legacy_splitmix64()
	_test_content_id_rejects_invalid_values()
	_test_content_id_enforces_namespaces()
	_test_content_definition_validates_common_header()
	_test_catalog_validator_rejects_duplicates_and_invalid_records()
	_test_catalog_validation_order_is_deterministic()
	_test_catalog_build_is_sorted_and_queryable()
	_test_catalog_build_fails_closed()
	_test_unsigned_64_codec_round_trips_full_bit_range()
	_test_save_document_codec_validation()
	_test_save_migrations_are_sequential_and_non_mutating()
	_test_save_store_atomic_round_trip_and_rejection()
	_test_typed_gameplay_save_dto()
	_test_item_catalog_cross_references()
	_test_content_graph_and_restore_candidate()
	_test_passive_modifier_validation()
	_test_content_registry_isolation()
	_test_content_resource_loader()
	_test_m2_extended_resources_and_transactional_restore()
	print("Godot domain tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_content_id_accepts_valid_values() -> void:
	var result: Dictionary = ContentId.parse("zone.forgotten_ruins")
	_check(bool(result["ok"]), "valid zone ID should parse")
	var parsed: ContentId = result["id"] as ContentId
	_check(parsed.as_string() == "zone.forgotten_ruins", "raw ID should round-trip")
	_check(parsed.get_namespace() == "zone", "namespace should parse")
	_check(parsed.get_name() == "forgotten_ruins", "local name should parse")
	var boss_attack: Dictionary = ContentId.parse("boss_attack.shardfall")
	_check(bool(boss_attack["ok"]), "underscore namespace should parse")
	_check(ContentId.is_known_namespace("boss_attack"), "legacy typed namespace should be recognized")
	_check(not ContentId.is_known_namespace("unknown"), "unknown namespace should not be recognized")

func _test_content_id_rejects_invalid_values() -> void:
	_check(ContentId.parse("")["error"] == "empty", "empty ID should be rejected")
	_check(ContentId.parse("no_dot")["error"] == "missing_namespace_separator", "missing separator should be rejected")
	_check(ContentId.parse(".missing_ns")["error"] == "empty_segment", "empty namespace should be rejected")
	_check(ContentId.parse("zone.")["error"] == "empty_segment", "empty local name should be rejected")
	_check(ContentId.parse("zone.UpperCase")["error"] == "invalid_characters", "uppercase should be rejected")
	_check(ContentId.parse("zone.a.b")["error"] == "invalid_characters", "extra separator should be rejected")
	_check(ContentId.parse("zone.café")["error"] == "invalid_characters", "non-ASCII should be rejected")
	_check(ContentId.parse(" zone.name")["error"] == "invalid_characters", "whitespace should be rejected")

func _test_content_id_enforces_namespaces() -> void:
	_check(bool(ContentId.parse_for_namespace("boss.obsidian_warden", "boss")["ok"]), "matching typed namespace should pass")
	_check(ContentId.parse_for_namespace("enemy.obsidian_warden", "boss")["error"] == "unexpected_namespace:boss:enemy", "wrong typed namespace should fail")

func _test_content_definition_validates_common_header() -> void:
	var definition: ContentDefinition = ContentDefinition.new()
	definition.content_id = "skill.basic_strike"
	definition.display_name = "Basic Strike"
	_check(definition.validate().is_empty(), "valid common content header should pass")
	definition.content_version = 99
	var version_issues: PackedStringArray = definition.validate()
	_check(version_issues.size() == 1 and version_issues[0].begins_with("unsupported_content_version"), "future content version should fail closed")
	definition.content_version = 1
	definition.display_name = "  "
	_check(definition.validate().size() == 1, "blank display name should fail")

func _test_catalog_validator_rejects_duplicates_and_invalid_records() -> void:
	var first: ContentDefinition = ContentDefinition.new()
	first.content_id = "item.iron_cleaver"
	first.display_name = "Iron Cleaver"
	var duplicate: ContentDefinition = ContentDefinition.new()
	duplicate.content_id = "item.iron_cleaver"
	duplicate.display_name = "Duplicate Cleaver"
	var invalid: ContentDefinition = ContentDefinition.new()
	invalid.content_id = "not_valid"
	invalid.display_name = ""
	var unrelated: Resource = Resource.new()
	var definitions: Array[Resource] = [first, duplicate, invalid, unrelated]
	var issues: PackedStringArray = ContentCatalogValidator.validate(definitions)
	_check(issues.size() == 4, "catalog should report duplicate ID, both invalid header fields and wrong resource type")
	_check(issues[0].begins_with("definition_at_index"), "catalog issues should be sorted")
	_check(issues.has("definition_at_index_3_is_not_content_definition"), "catalog should reject resources outside the definition hierarchy")

func _test_catalog_validation_order_is_deterministic() -> void:
	var first: ContentDefinition = ContentDefinition.new()
	first.content_id = "item.zeta"
	first.display_name = "Zeta"
	var second: ContentDefinition = ContentDefinition.new()
	second.content_id = "item.alpha"
	second.display_name = "Alpha"
	var forward: PackedStringArray = ContentCatalogValidator.validate([first, second])
	var reverse: PackedStringArray = ContentCatalogValidator.validate([second, first])
	_check(forward == reverse, "validation output should not depend on definition order")

func _test_catalog_build_is_sorted_and_queryable() -> void:
	var zeta: ContentDefinition = ContentDefinition.new()
	zeta.content_id = "item.zeta"
	zeta.display_name = "Zeta"
	var alpha: ContentDefinition = ContentDefinition.new()
	alpha.content_id = "item.alpha"
	alpha.display_name = "Alpha"
	var definitions: Array[Resource] = [zeta, alpha]
	var builder: ContentCatalog = ContentCatalog.new()
	var result: Dictionary = builder.build(definitions)
	_check(bool(result["ok"]), "valid catalog should build")
	var catalog: ContentCatalog = result["catalog"] as ContentCatalog
	_check(catalog.get_ids() == PackedStringArray(["item.alpha", "item.zeta"]), "catalog IDs should be returned in stable order")
	_check(catalog.has_definition("item.alpha"), "catalog should find known stable ID")
	_check(catalog.get_definition("item.missing") == null, "catalog should return null for unknown ID")

func _test_catalog_build_fails_closed() -> void:
	var first: ContentDefinition = ContentDefinition.new()
	first.content_id = "item.duplicate"
	first.display_name = "First"
	var second: ContentDefinition = ContentDefinition.new()
	second.content_id = "item.duplicate"
	second.display_name = "Second"
	var definitions: Array[Resource] = [first, second]
	var builder: ContentCatalog = ContentCatalog.new()
	var result: Dictionary = builder.build(definitions)
	_check(not bool(result["ok"]), "duplicate definitions must prevent catalog construction")
	_check(result["catalog"] == null, "failed catalog build must not expose a partial catalog")
	_check(not (result["issues"] as PackedStringArray).is_empty(), "failed catalog build must return diagnostics")

func _test_deterministic_rng_matches_legacy_splitmix64() -> void:
	var rng: DeterministicRng = DeterministicRng.new(42)
	var expected: Array[int] = [
		-4767286540954276203,
		2949826092126892291,
		5139283748462763858,
		6349198060258255764,
		701532786141963250,
	]
	for index: int in range(expected.size()):
		_check(rng.next_u64() == expected[index], "SplitMix64 output %d should match legacy Rust" % index)

	var bounded_rng: DeterministicRng = DeterministicRng.new(42)
	var bounded_expected: Array[int] = [741, 159, 278, 344, 38]
	for index: int in range(bounded_expected.size()):
		_check(bounded_rng.next_u32_bounded(1000) == bounded_expected[index], "bounded RNG output %d should match legacy Rust" % index)
	_check(bounded_rng.next_u32_bounded(0) == 0, "zero bound should return zero")
	_check(bounded_rng.next_u32_bounded(1) == 0, "unit bound should return zero")

	var max_bound_rng: DeterministicRng = DeterministicRng.new(42)
	var max_bound_expected: Array[int] = [3184996901, 686809906, 1196582742]
	for index: int in range(max_bound_expected.size()):
		_check(max_bound_rng.next_u32_bounded(0xFFFFFFFF) == max_bound_expected[index], "u32 maximum bound output %d should match legacy Rust" % index)

	_check(DeterministicRng.encounter_drop_seed(42, 0) == 42, "spawn zero should preserve encounter seed")
	_check(DeterministicRng.encounter_drop_seed(42, 1) == -7046029254386353089, "spawn seed derivation should match legacy Rust")
	_check(DeterministicRng.encounter_drop_seed(42, 0xFFFFFFFF) == -2228434798593604671, "u32 maximum spawn index should wrap like legacy Rust")
	_check(DeterministicRng.encounter_drop_seed(0, 0) == -3335678366873096957, "zero derived seed should use the legacy non-zero fallback")


func _test_unsigned_64_codec_round_trips_full_bit_range() -> void:
	var values: Array[int] = [0, 42, -1, -9223372036854775808, 9223372036854775807]
	for value: int in values:
		var encoded: String = Unsigned64Codec.encode(value)
		var decoded: Dictionary = Unsigned64Codec.decode(encoded)
		_check(encoded.length() == 16, "u64 encoding should always use 16 hex characters")
		_check(bool(decoded["ok"]) and int(decoded["value"]) == value, "u64 bit pattern should round-trip")
	_check(Unsigned64Codec.decode("FFFFFFFFFFFFFFFF")["error"] == "u64_hex_must_be_lowercase_hex", "uppercase u64 hex should be rejected")
	_check(Unsigned64Codec.decode("1234")["error"] == "u64_hex_must_be_16_characters", "short u64 hex should be rejected")

func _test_save_document_codec_validation() -> void:
	var original: SaveDocument = SaveDocument.new({"player": {"seed_u64": Unsigned64Codec.encode(-1)}}, {"slot": "manual"})
	var encoded: Dictionary = SaveCodec.encode_document(original)
	_check(bool(encoded["ok"]), "valid save document should encode")
	var decoded: Dictionary = SaveCodec.decode_document(str(encoded["text"]))
	_check(bool(decoded["ok"]), "encoded save document should decode")
	var restored: SaveDocument = decoded["document"] as SaveDocument
	_check(restored.schema_version == SaveDocument.CURRENT_SCHEMA_VERSION, "save schema version should round-trip")
	_check(restored.payload == original.payload and restored.metadata == original.metadata, "save payload and metadata should round-trip")
	_check(not bool(SaveCodec.decode_document("{broken")["ok"]), "malformed JSON should be rejected")
	_check(not bool(SaveCodec.decode_document("{\"format\":\"project_arpg_save\",\"payload\":{}}") ["ok"]), "missing schema version should be rejected")
	_check(SaveCodec.decode_document("[1,2,3]")["issues"].has("save_root_must_be_object"), "non-object JSON root should be rejected")
	_check(SaveCodec.decode_document("{\"format\":\"project_arpg_save\",\"schema_version\":2,\"metadata\":{},\"payload\":{},\"unexpected\":true}")["issues"].has("unknown_save_envelope_field:unexpected"), "unknown envelope fields should be rejected rather than silently discarded")
	_check(SaveCodec.decode_document("{\"format\":\"project_arpg_save\",\"schema_version\":1,\"payload\":[]}")["issues"].has("save_payload_must_be_object"), "non-object payload should be rejected")
	_check(SaveCodec.validate_dictionary({"format": SaveDocument.FORMAT_ID, "schema_version": 2, "payload": {}}).has("save_metadata_required_from_schema_2"), "schema 2 should require metadata")
	var invalid: SaveDocument = SaveDocument.new()
	invalid.schema_version = 0
	_check(not bool(SaveCodec.encode_document(invalid)["ok"]), "invalid schema version should not encode")
	invalid.schema_version = SaveDocument.CURRENT_SCHEMA_VERSION + 1
	_check(not bool(SaveCodec.encode_document(invalid)["ok"]), "future schema version should not be written by this runtime")

func _test_save_migrations_are_sequential_and_non_mutating() -> void:
	var source: Dictionary = SaveDocument.new({"legacy_level": 3}).to_dictionary()
	source["schema_version"] = 1
	source.erase("metadata")
	var migrations: Dictionary = {1: Callable(self, "_migrate_test_save_v1_to_v2"), 2: Callable(self, "_migrate_test_save_v2_to_v3")}
	var migrated: Dictionary = SaveMigrator.migrate_to_version(source, 3, migrations)
	_check(bool(migrated["ok"]), "complete sequential migration chain should succeed")
	_check(int(migrated["document"]["schema_version"]) == 3, "migration should reach requested version")
	_check(migrated["document"]["payload"].has("character_level"), "migration should transform payload fields")
	_check(int(source["schema_version"]) == 1 and source["payload"].has("legacy_level"), "migration must not mutate source candidate")
	_check(not bool(SaveMigrator.migrate_to_version(source, 2, {}).get("ok", false)), "missing migration step should fail closed")
	var bad_step: Dictionary = SaveMigrator.migrate_to_version(source, 2, {1: Callable(self, "_migrate_test_save_bad_step")})
	_check(not bool(bad_step["ok"]), "migration that skips a schema version should fail")
	_check(not bool(SaveMigrator.migrate_to_version(source, 0, {}).get("ok", false)), "save downgrade should be rejected")
	var future_source: Dictionary = source.duplicate(true)
	future_source["schema_version"] = 2
	future_source["metadata"] = {}
	var future_result: Dictionary = SaveMigrator.migrate_to_version(future_source, 1, {})
	_check(not bool(future_result["ok"]) and future_result["issues"].has("save_schema_newer_than_runtime:2:1"), "future saves should be rejected explicitly")

func _migrate_envelope_v1_to_v2(source: Dictionary) -> Dictionary:
	var result: Dictionary = source.duplicate(true)
	result["metadata"] = {"migrated_from_missing": not source.has("metadata")}
	result["schema_version"] = 2
	return result

func _migrate_test_save_v1_to_v2(source: Dictionary) -> Dictionary:
	var result: Dictionary = source.duplicate(true)
	var payload: Dictionary = result["payload"]
	payload["character_level"] = payload.get("legacy_level", 1)
	payload.erase("legacy_level")
	result["payload"] = payload
	result["metadata"] = {}
	result["schema_version"] = 2
	return result

func _migrate_test_save_v2_to_v3(source: Dictionary) -> Dictionary:
	var result: Dictionary = source.duplicate(true)
	result["schema_version"] = 3
	return result

func _migrate_test_save_bad_step(source: Dictionary) -> Dictionary:
	var result: Dictionary = source.duplicate(true)
	result["schema_version"] = 3
	return result



func _test_item_catalog_cross_references() -> void:
	var modifier: ModifierDefinition = ModifierDefinition.new()
	modifier.content_id = "mod.sharpness"
	modifier.display_name = "Sharpness"
	modifier.minimum_value = 1.0
	modifier.maximum_value = 5.0
	modifier.allowed_categories = ["weapon"]
	var weapon: ItemDefinitionResource = ItemDefinitionResource.new()
	weapon.content_id = "item.iron_cleaver"
	weapon.display_name = "Iron Cleaver"
	weapon.category = ItemDefinitionResource.Category.WEAPON
	weapon.allowed_modifier_ids = ["mod.sharpness"]
	_check(ItemCatalogValidator.validate([weapon], [modifier]).is_empty(), "valid item/modifier cross-reference should pass")
	weapon.allowed_modifier_ids = ["mod.missing"]
	_check(ItemCatalogValidator.validate([weapon], [modifier]).has("item_references_missing_modifier:item.iron_cleaver:mod.missing"), "missing modifier reference should fail closed")
	weapon.allowed_modifier_ids = ["mod.sharpness"]
	weapon.category = ItemDefinitionResource.Category.ARMOR
	_check(ItemCatalogValidator.validate([weapon], [modifier]).has("item_modifier_category_incompatible:item.iron_cleaver:mod.sharpness"), "incompatible modifier category should fail closed")
	weapon.category = ItemDefinitionResource.Category.SUPPLY
	_check(not ItemCatalogValidator.validate([weapon], [modifier]).is_empty(), "supply item with rolled modifier references should be rejected")


func _build_test_content_registry() -> ContentRegistry:
	var item: ItemDefinitionResource = ItemDefinitionResource.new()
	item.content_id = "item.iron_cleaver"; item.display_name = "Iron Cleaver"
	item.category = ItemDefinitionResource.Category.WEAPON; item.allowed_modifier_ids = ["mod.sharpness"]
	var modifier: ModifierDefinition = ModifierDefinition.new()
	modifier.content_id = "mod.sharpness"; modifier.display_name = "Sharpness"
	modifier.minimum_value = 1.0; modifier.maximum_value = 5.0; modifier.allowed_categories = ["weapon"]
	var skill: SkillDefinitionResource = SkillDefinitionResource.new()
	skill.content_id = "skill.basic_strike"; skill.display_name = "Basic Strike"
	var passive: PassiveDefinitionResource = PassiveDefinitionResource.new()
	passive.content_id = "passive.might"; passive.display_name = "Might"; passive.description = "Increases might."
	passive.modifiers = [{"stat": "flat_strike_damage", "value": 1.0}]
	var enemy: EnemyDefinitionResource = EnemyDefinitionResource.new()
	enemy.content_id = "enemy.wolf"; enemy.display_name = "Wolf"; enemy.loot_table_id = "loot.wolf"
	var zone: ZoneDefinitionResource = ZoneDefinitionResource.new()
	zone.content_id = "zone.starting_zone"; zone.display_name = "Starting Zone"
	zone.enemy_ids = ["enemy.wolf"]; zone.encounter_ids = ["enc.wolf" ]; zone.objective_ids = ["obj.clear_wolf"]; zone.checkpoint_ids = ["chk.start"]
	var reward: RewardDefinitionResource = RewardDefinitionResource.new()
	reward.content_id = "rew.wolf"; reward.display_name = "Wolf Reward"; reward.item_ids = ["item.iron_cleaver"]; reward.item_quantities = [1]
	var encounter: EncounterDefinitionResource = EncounterDefinitionResource.new()
	encounter.content_id = "enc.wolf"; encounter.display_name = "Wolf Den"; encounter.zone_id = zone.content_id; encounter.enemy_id = enemy.content_id; encounter.reward_id = reward.content_id
	var objective: ObjectiveDefinitionResource = ObjectiveDefinitionResource.new()
	objective.content_id = "obj.clear_wolf"; objective.display_name = "Clear the Den"; objective.description = "Defeat the wolf."; objective.target_id = encounter.content_id; objective.reward_id = reward.content_id
	var campaign: CampaignDefinitionResource = CampaignDefinitionResource.new()
	campaign.content_id = "campaign.main"; campaign.display_name = "Eldermere"; campaign.starting_zone_id = zone.content_id; campaign.starting_checkpoint_id = "chk.start"; campaign.zone_ids = [zone.content_id]; campaign.objective_ids = [objective.content_id]
	var shard: ItemDefinitionResource = ItemDefinitionResource.new()
	shard.content_id = "item.ashen_shard"; shard.display_name = "Ashen Shard"; shard.category = ItemDefinitionResource.Category.SUPPLY; shard.max_stack = 10
	var loot: LootTableDefinitionResource = LootTableDefinitionResource.new()
	loot.content_id = "loot.wolf"; loot.display_name = "Wolf Drops"; loot.item_ids = [item.content_id]; loot.weights = [100]
	var recipe: CraftingRecipeDefinitionResource = CraftingRecipeDefinitionResource.new()
	recipe.content_id = "recipe.forge"; recipe.display_name = "Forge"; recipe.material_item_id = shard.content_id; recipe.allowed_categories = ["weapon"]
	var checkpoint: CheckpointDefinitionResource = CheckpointDefinitionResource.new()
	checkpoint.content_id = "chk.start"; checkpoint.display_name = "Starting Shrine"; checkpoint.zone_id = zone.content_id
	var registry: ContentRegistry = ContentRegistry.new()
	var result: Dictionary = registry.build([item, shard], [modifier], [skill], [passive], [enemy], [zone], [encounter], [objective], [reward], [campaign], [loot], [recipe], [], [], [], [checkpoint], [])
	_check(bool(result["ok"]), "complete valid authored content graph should build")
	return registry


func _test_shard_definition() -> ItemDefinitionResource:
	var shard: ItemDefinitionResource = ItemDefinitionResource.new()
	shard.content_id = "item.ashen_shard"; shard.display_name = "Ashen Shard"; shard.category = ItemDefinitionResource.Category.SUPPLY; shard.max_stack = 10
	return shard

func _test_content_graph_and_restore_candidate() -> void:
	var registry: ContentRegistry = _build_test_content_registry()
	_check(registry.has_definition("enemy.wolf"), "registry should resolve stable IDs across content families")
	_check(registry.get_ids("zone") == PackedStringArray(["zone.starting_zone"]), "registry IDs should be deterministic")
	var state: SaveGameState = SaveGameState.new()
	var saved_item: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	saved_item.instance_id_u64 = "0000000000000002"; saved_item.definition_id = "item.iron_cleaver"; saved_item.rarity = "Magic"
	var rolled: SaveGameState.SavedModifier = SaveGameState.SavedModifier.new()
	rolled.modifier_id = "mod.sharpness"; rolled.value = 2.5; saved_item.modifiers.append(rolled)
	var inventory_entry: SavedInventorySlot = SavedInventorySlot.new()
	inventory_entry.slot = 0; inventory_entry.item = saved_item
	state.inventory_slots = [inventory_entry]
	state.next_item_instance_id_u64 = "0000000000000003"
	state.progression.allocated_passive_ids = PackedStringArray(["passive.might"])
	state.campaign.active_checkpoint_id = "chk.start"
	_check(SaveGameStateValidator.validate(state, registry).is_empty(), "save state with valid item, modifier, passive and campaign references should pass catalog validation")
	var wrong_slot_item: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	wrong_slot_item.instance_id_u64 = "0000000000000003"; wrong_slot_item.definition_id = "item.iron_cleaver"
	wrong_slot_item.rarity = "Normal"
	state.next_item_instance_id_u64 = "0000000000000004"
	state.equipment.armor = wrong_slot_item
	_check(SaveGameStateValidator.validate(state, registry).has("save_equipment_category_mismatch:armor:item.iron_cleaver"), "typed equipment must be checked against its authored slot category")
	state.equipment.armor = null
	state.next_item_instance_id_u64 = "0000000000000003"
	state.campaign.active_objective_ids = PackedStringArray(["obj.clear_wolf"])
	state.campaign.completed_objective_ids = PackedStringArray(["obj.clear_wolf"])
	_check(not SaveGameStateValidator.validate(state, registry).is_empty(), "objective cannot be both active and completed in a save")
	state.campaign.active_objective_ids = PackedStringArray()
	state.campaign.completed_objective_ids = PackedStringArray()
	var prepared: Dictionary = SaveRestoreBuilder.prepare_payload(state.to_payload(), {"slot": "manual"}, registry)
	_check(bool(prepared["ok"]), "valid save should produce a detached restore candidate")
	var candidate: SaveRestoreCandidate = prepared["candidate"] as SaveRestoreCandidate
	_check(candidate.is_valid() and candidate.metadata["slot"] == "manual", "restore candidate should preserve metadata and content registry identity snapshot")
	var restore_path: String = "user://m2_save_test/catalog_restore.json"
	var restore_store: SaveStore = SaveStore.new()
	_check(bool(restore_store.write_game_state(restore_path, state)["ok"]), "catalog restore fixture should save through typed store")
	var stored_candidate: Dictionary = SaveRestoreBuilder.prepare_from_store(restore_path, restore_store, registry)
	_check(bool(stored_candidate["ok"]), "save restore builder should validate store data against content before returning candidate")
	saved_item.definition_id = "item.missing"
	var missing_content_entry: SavedInventorySlot = SavedInventorySlot.new()
	missing_content_entry.slot = 0; missing_content_entry.item = saved_item
	state.inventory_slots = [missing_content_entry]
	state.next_item_instance_id_u64 = "0000000000000003"
	_check(SaveGameStateValidator.validate(state, registry).has("save_references_missing_item:item.missing"), "save referencing missing content must be rejected before restoration")
	var rejected_restore: Dictionary = SaveRestoreBuilder.prepare_payload(state.to_payload(), {}, registry)
	_check(not bool(rejected_restore["ok"]) and rejected_restore["candidate"] == null, "invalid content reference must never produce a restore candidate")
	var broken: ObjectiveDefinitionResource = registry.get_definition("obj.clear_wolf") as ObjectiveDefinitionResource
	broken.prerequisite_ids = ["obj.missing"]
	var invalid_registry: ContentRegistry = ContentRegistry.new()
	var invalid_build: Dictionary = invalid_registry.build([registry.get_definition("item.iron_cleaver")], [registry.get_definition("mod.sharpness")], [registry.get_definition("skill.basic_strike")], [registry.get_definition("passive.might")], [registry.get_definition("enemy.wolf")], [registry.get_definition("zone.starting_zone")], [registry.get_definition("enc.wolf")], [broken], [registry.get_definition("rew.wolf")], [registry.get_definition("campaign.main")], [registry.get_definition("loot.wolf")], [registry.get_definition("recipe.forge")], [], [], [], [registry.get_definition("chk.start")], [])
	_check(not bool(invalid_build["ok"]), "content graph with missing objective prerequisite must fail closed")
	_check(not invalid_registry.has_definition("enemy.wolf"), "failed catalog build must not expose a partially published registry")
	broken.prerequisite_ids = ["obj.clear_wolf"]
	var cycle_registry: ContentRegistry = ContentRegistry.new()
	var cycle_build: Dictionary = cycle_registry.build([registry.get_definition("item.iron_cleaver")], [registry.get_definition("mod.sharpness")], [registry.get_definition("skill.basic_strike")], [registry.get_definition("passive.might")], [registry.get_definition("enemy.wolf")], [registry.get_definition("zone.starting_zone")], [registry.get_definition("enc.wolf")], [broken], [registry.get_definition("rew.wolf")], [registry.get_definition("campaign.main")], [registry.get_definition("loot.wolf")], [registry.get_definition("recipe.forge")], [], [], [], [registry.get_definition("chk.start")], [])
	_check(not bool(cycle_build["ok"]), "cyclic objective prerequisite graph must fail closed")
	broken.prerequisite_ids = []
	var passive: PassiveDefinitionResource = registry.get_definition("passive.might") as PassiveDefinitionResource
	passive.prerequisite_ids = ["passive.might"]
	var passive_cycle_registry: ContentRegistry = ContentRegistry.new()
	var passive_cycle: Dictionary = passive_cycle_registry.build([registry.get_definition("item.iron_cleaver")], [registry.get_definition("mod.sharpness")], [registry.get_definition("skill.basic_strike")], [passive], [registry.get_definition("enemy.wolf")], [registry.get_definition("zone.starting_zone")], [registry.get_definition("enc.wolf")], [broken], [registry.get_definition("rew.wolf")], [registry.get_definition("campaign.main")], [registry.get_definition("loot.wolf")], [registry.get_definition("recipe.forge")], [], [], [], [registry.get_definition("chk.start")], [])
	_check(not bool(passive_cycle["ok"]), "cyclic passive prerequisite graph must fail closed")
	passive.prerequisite_ids = []
	var wrong_type_registry: ContentRegistry = ContentRegistry.new()
	var wrong_type: Dictionary = wrong_type_registry.build([ContentDefinition.new()], [registry.get_definition("mod.sharpness")], [registry.get_definition("skill.basic_strike")], [registry.get_definition("passive.might")], [registry.get_definition("enemy.wolf")], [registry.get_definition("zone.starting_zone")], [registry.get_definition("enc.wolf")], [broken], [registry.get_definition("rew.wolf")], [registry.get_definition("campaign.main")], [registry.get_definition("loot.wolf")], [registry.get_definition("recipe.forge")], [], [], [], [registry.get_definition("chk.start")], [])
	_check(not bool(wrong_type["ok"]), "catalog family must reject a valid generic header of the wrong concrete resource type")
	var wrong_namespace_item: ItemDefinitionResource = registry.get_definition("item.iron_cleaver") as ItemDefinitionResource
	wrong_namespace_item.content_id = "zone.not_an_item"
	var namespace_registry: ContentRegistry = ContentRegistry.new()
	var wrong_namespace: Dictionary = namespace_registry.build([wrong_namespace_item], [registry.get_definition("mod.sharpness")], [registry.get_definition("skill.basic_strike")], [registry.get_definition("passive.might")], [registry.get_definition("enemy.wolf")], [registry.get_definition("zone.starting_zone")], [registry.get_definition("enc.wolf")], [broken], [registry.get_definition("rew.wolf")], [registry.get_definition("campaign.main")], [registry.get_definition("loot.wolf")], [registry.get_definition("recipe.forge")], [], [], [], [registry.get_definition("chk.start")], [])
	_check(not bool(wrong_namespace["ok"]), "catalog family must reject IDs from a different namespace")
	wrong_namespace_item.content_id = "item.iron_cleaver"




func _test_passive_modifier_validation() -> void:
	var passive: PassiveDefinitionResource = PassiveDefinitionResource.new()
	passive.content_id = "passive.validation_fixture"
	passive.display_name = "Validation Fixture"
	passive.description = "A passive used to validate authored stat modifiers."
	passive.modifiers = [{"stat": "flat_strike_damage", "value": 1.0}]
	_check(passive.validate().is_empty(), "passive with an authoritative stat key and finite numeric value should pass")
	passive.modifiers = [{"stat": "unknown_stat", "value": 1.0}]
	_check(passive.validate().has("invalid_passive_modifier_stat:passive.validation_fixture:0"), "unknown passive stat keys must be rejected")
	passive.modifiers = [{"stat": 42, "value": 1.0}]
	_check(passive.validate().has("invalid_passive_modifier_stat:passive.validation_fixture:0"), "non-string passive stat keys must be rejected")
	passive.modifiers = [{"stat": "flat_strike_damage", "value": "1.0"}]
	_check(passive.validate().has("invalid_passive_modifier_value:passive.validation_fixture:0"), "string passive modifier values must be rejected")
	passive.modifiers = [{"stat": "flat_strike_damage", "value": INF}]
	_check(passive.validate().has("invalid_passive_modifier_value:passive.validation_fixture:0"), "non-finite passive modifier values must be rejected")
	passive.modifiers = [{"stat": "flat_strike_damage", "value": 1.0, "unexpected": true}]
	_check(passive.validate().has("invalid_passive_modifier_shape:passive.validation_fixture:0"), "unknown passive modifier fields must be rejected")
	passive.modifiers = [{"stat": "flat_strike_damage"}]
	_check(passive.validate().has("invalid_passive_modifier_shape:passive.validation_fixture:0"), "passive modifier dictionaries missing value must be rejected")

func _test_content_registry_isolation() -> void:
	var item: ItemDefinitionResource = ItemDefinitionResource.new()
	item.content_id = "item.registry_fixture"
	item.display_name = "Registry Fixture"
	var registry: ContentRegistry = ContentRegistry.new()
	_check(bool(registry.build([item], [], [], [], [], [], [], [], [], [], [], [])["ok"]), "minimal valid registry should build")
	item.display_name = "Mutated Source"
	var first_read: ItemDefinitionResource = registry.get_definition("item.registry_fixture") as ItemDefinitionResource
	_check(first_read.display_name == "Registry Fixture", "registry must snapshot source resources during build")
	first_read.display_name = "Mutated Read"
	var second_read: ItemDefinitionResource = registry.get_definition("item.registry_fixture") as ItemDefinitionResource
	_check(second_read.display_name == "Registry Fixture", "registry lookups must return detached resource copies")
	var namespaces: PackedStringArray = registry.get_namespace_keys()
	namespaces.clear()
	_check(registry.get_namespace_keys().has("item") and registry.get_namespace_count() == 17, "namespace enumeration must not expose mutable backing indexes")

func _test_content_resource_loader() -> void:
	var source_registry: ContentRegistry = _build_test_content_registry()
	var root_path: String = "user://m2_content_loader/definitions"
	var namespace_directories: Dictionary = ContentResourceLoader.DIRECTORY_BY_NAMESPACE
	for namespace_key: String in source_registry.get_namespace_keys():
		var ids: PackedStringArray = source_registry.get_ids(namespace_key)
		if ids.is_empty(): continue
		var directory_path: String = root_path.path_join(str(namespace_directories[namespace_key]))
		_check(DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(directory_path)) == OK, "content loader fixture directory should be created")
		for content_id: String in ids:
			var resource: Resource = source_registry.get_definition(content_id)
			var filename: String = content_id.get_slice(".", 1) + ".tres"
			_check(ResourceSaver.save(resource, directory_path.path_join(filename)) == OK, "authored Resource fixture should serialize to disk: " + content_id)
	var extra_item: ItemDefinitionResource = ItemDefinitionResource.new()
	extra_item.content_id = "item.zeta_fixture"; extra_item.display_name = "Zeta Fixture"; extra_item.category = ItemDefinitionResource.Category.SUPPLY; extra_item.max_stack = 20
	var item_directory: String = root_path.path_join("items")
	_check(ResourceSaver.save(extra_item, item_directory.path_join("zeta.tres")) == OK, "additional item Resource fixture should serialize")
	var loader: ContentResourceLoader = ContentResourceLoader.new()
	var loaded: Dictionary = loader.load_registry(root_path, PackedStringArray(["item", "zone", "campaign", "chk"]))
	_check(bool(loaded["ok"]), "content loader should build a registry from authored Resource files")
	var registry: ContentRegistry = loaded["registry"] as ContentRegistry
	_check(registry.get_ids("item") == PackedStringArray(["item.ashen_shard", "item.iron_cleaver", "item.zeta_fixture"]), "content loader should produce deterministic stable-ID indexes")
	_check(registry.has_definition("chk.start") and registry.has_definition("enemy.wolf"), "content loader should include optional authored content families when present")
	var missing_root: String = "user://m2_content_loader/empty"
	_check(DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(missing_root)) == OK, "empty content root should be created")
	var missing: Dictionary = loader.load_registry(missing_root, PackedStringArray(["boss"]))
	_check(not bool(missing["ok"]) and missing["registry"] == null, "missing required content directories must fail closed")
	var unknown: Dictionary = loader.load_registry(root_path, PackedStringArray(["unknown_namespace"]))
	_check(not bool(unknown["ok"]) and unknown["registry"] == null, "unknown required namespaces must fail closed")
	var wrong_type_root: String = "user://m2_content_loader/wrong_type"
	var wrong_type_items: String = wrong_type_root.path_join("items")
	_check(DirAccess.make_dir_recursive_absolute(ProjectSettings.globalize_path(wrong_type_items)) == OK, "wrong-type fixture directory should be created")
	var generic_definition: ContentDefinition = ContentDefinition.new()
	generic_definition.content_id = "item.wrong_type"; generic_definition.display_name = "Wrong Type"
	_check(ResourceSaver.save(generic_definition, wrong_type_items.path_join("wrong.tres")) == OK, "wrong-type Resource fixture should serialize")
	var wrong_type: Dictionary = loader.load_registry(wrong_type_root, PackedStringArray(["item"]))
	_check(not bool(wrong_type["ok"]) and wrong_type["registry"] == null, "loader must reject a valid generic Resource in the wrong typed content family")
	for namespace_key: String in namespace_directories.keys():
		var fixture_directory: String = root_path.path_join(str(namespace_directories[namespace_key]))
		var fixture_access: DirAccess = DirAccess.open(fixture_directory)
		if fixture_access != null:
			for filename: String in fixture_access.get_files(): DirAccess.remove_absolute(ProjectSettings.globalize_path(fixture_directory.path_join(filename)))
			DirAccess.remove_absolute(ProjectSettings.globalize_path(fixture_directory))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(wrong_type_items.path_join("wrong.tres")))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(wrong_type_items))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(wrong_type_root))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(missing_root))
	DirAccess.remove_absolute(ProjectSettings.globalize_path(root_path))
	DirAccess.remove_absolute(ProjectSettings.globalize_path("user://m2_content_loader"))

func _test_m2_extended_resources_and_transactional_restore() -> void:
	var base: ContentRegistry = _build_test_content_registry()
	var source_zone: ZoneDefinitionResource = base.get_definition("zone.starting_zone") as ZoneDefinitionResource
	var destination: ZoneDefinitionResource = ZoneDefinitionResource.new()
	destination.content_id = "zone.next"; destination.display_name = "Next Zone"
	var attack: BossAttackDefinitionResource = BossAttackDefinitionResource.new()
	attack.content_id = "boss_attack.shardfall"; attack.display_name = "Shardfall"; attack.phases = ["phase_two", "phase_three"]
	attack.shape = BossAttackDefinitionResource.Shape.CIRCLE; attack.radius = 3.2; attack.damage = 26.0
	var boss: BossDefinitionResource = BossDefinitionResource.new()
	boss.content_id = "boss.obsidian_warden"; boss.display_name = "Obsidian Warden"; boss.max_health = 4200.0; boss.attack_ids = [attack.content_id]
	var transition: ZoneTransitionDefinitionResource = ZoneTransitionDefinitionResource.new()
	transition.content_id = "tr.start_to_next"; transition.display_name = "Ancient Arch"; transition.source_zone_id = source_zone.content_id; transition.destination_zone_id = destination.content_id; transition.position = Vector2(1.0, 2.0); transition.arrival_point = Vector2(-1.0, -2.0)
	var location: LocationTriggerDefinitionResource = LocationTriggerDefinitionResource.new()
	location.content_id = "loc.reliquary"; location.display_name = "Reliquary"; location.zone_id = source_zone.content_id; location.position = Vector2(3.0, 4.0)
	var boss_objective: ObjectiveDefinitionResource = ObjectiveDefinitionResource.new()
	boss_objective.content_id = "obj.defeat_warden"; boss_objective.display_name = "Defeat Warden"; boss_objective.description = "Defeat the Warden."; boss_objective.requirement_kind = "boss_defeated"; boss_objective.target_id = boss.content_id
	var location_objective: ObjectiveDefinitionResource = ObjectiveDefinitionResource.new()
	location_objective.content_id = "obj.reach_reliquary"; location_objective.display_name = "Reach Reliquary"; location_objective.description = "Find the reliquary."; location_objective.requirement_kind = "location_reached"; location_objective.target_id = location.content_id
	var campaign: CampaignDefinitionResource = base.get_definition("campaign.main") as CampaignDefinitionResource
	campaign.objective_ids.append_array([boss_objective.content_id, location_objective.content_id])
	source_zone.objective_ids.append_array([boss_objective.content_id, location_objective.content_id])
	source_zone.connected_zone_ids = [destination.content_id]
	source_zone.transition_ids = [transition.content_id]
	source_zone.location_trigger_ids = [location.content_id]
	var registry: ContentRegistry = ContentRegistry.new()
	var build: Dictionary = registry.build(
		[base.get_definition("item.iron_cleaver"), _test_shard_definition()], [base.get_definition("mod.sharpness")],
		[base.get_definition("skill.basic_strike")], [base.get_definition("passive.might")],
		[base.get_definition("enemy.wolf")], [source_zone, destination],
		[base.get_definition("enc.wolf")], [base.get_definition("obj.clear_wolf"), boss_objective, location_objective],
		[base.get_definition("rew.wolf")], [campaign],
		[base.get_definition("loot.wolf")], [base.get_definition("recipe.forge")],
		[boss], [attack], [transition], [base.get_definition("chk.start")], [location]
	)
	_check(bool(build["ok"]), "boss, boss attack and navigation interaction resources should build as a valid graph")
	_check((registry.get_definition("boss.obsidian_warden") as BossDefinitionResource).content_id == boss.content_id, "boss definitions should be indexed by stable ID")
	_check(registry.has_definition("obj.defeat_warden") and registry.has_definition("obj.reach_reliquary"), "boss-defeated and location-reached objectives should resolve typed target references")
	_check((registry.get_definition("boss_attack.shardfall") as BossAttackDefinitionResource).content_id == attack.content_id, "boss attack definitions should be indexed by stable ID")
	_check((registry.get_definition("tr.start_to_next") as ZoneTransitionDefinitionResource).content_id == transition.content_id and (registry.get_definition("loc.reliquary") as LocationTriggerDefinitionResource).content_id == location.content_id, "navigation interactions should be indexed by stable ID")
	_check(registry.get_definition("chk.start") != null, "checkpoint definitions should be indexed by stable ID")
	var missing_attack_boss: BossDefinitionResource = boss.duplicate() as BossDefinitionResource
	missing_attack_boss.attack_ids = ["boss_attack.missing"]
	var invalid_registry: ContentRegistry = ContentRegistry.new()
	var invalid_build: Dictionary = invalid_registry.build(
		[base.get_definition("item.iron_cleaver"), _test_shard_definition()], [base.get_definition("mod.sharpness")],
		[base.get_definition("skill.basic_strike")], [base.get_definition("passive.might")],
		[base.get_definition("enemy.wolf")], [source_zone, destination],
		[base.get_definition("enc.wolf")], [base.get_definition("obj.clear_wolf"), boss_objective, location_objective],
		[base.get_definition("rew.wolf")], [campaign],
		[base.get_definition("loot.wolf")], [base.get_definition("recipe.forge")],
		[missing_attack_boss], [attack], [transition], [base.get_definition("chk.start")], [location]
	)
	_check(not bool(invalid_build["ok"]), "boss referencing a missing attack must fail graph validation")
	var disconnected_transition_registry: ContentRegistry = ContentRegistry.new()
	source_zone.connected_zone_ids.clear()
	var disconnected_build: Dictionary = disconnected_transition_registry.build(
		[base.get_definition("item.iron_cleaver"), _test_shard_definition()], [base.get_definition("mod.sharpness")],
		[base.get_definition("skill.basic_strike")], [base.get_definition("passive.might")],
		[base.get_definition("enemy.wolf")], [source_zone, destination],
		[base.get_definition("enc.wolf")], [base.get_definition("obj.clear_wolf"), boss_objective, location_objective],
		[base.get_definition("rew.wolf")], [campaign],
		[base.get_definition("loot.wolf")], [base.get_definition("recipe.forge")],
		[boss], [attack], [transition], [base.get_definition("chk.start")], [location]
	)
	_check(not bool(disconnected_build["ok"]), "zone transition must target a zone declared as connected")
	source_zone.connected_zone_ids = [destination.content_id]

	var state: SaveGameState = SaveGameState.new()
	var prepared: Dictionary = SaveRestoreBuilder.prepare_payload(state.to_payload(), {"slot": "manual"}, base)
	_check(bool(prepared["ok"]), "baseline state should prepare for transactional restore")
	var candidate: SaveRestoreCandidate = prepared["candidate"] as SaveRestoreCandidate
	state.player_current_health = 1.0
	_check(candidate.state.player_current_health == 100.0, "restore candidate must own a detached snapshot")
	var runtime: SaveRuntimeState = SaveRuntimeState.new()
	_check(bool(runtime.initialize(state, base)["ok"]), "runtime state should initialize from a catalog-valid state")
	var committed: Dictionary = runtime.commit_candidate(candidate, base, 0)
	_check(bool(committed["ok"]) and runtime.revision == 1, "valid restore should commit once and increment revision")
	_check(runtime.state.player_current_health == 100.0, "successful restore should atomically replace runtime state")
	var exposed_snapshot: SaveGameState = runtime.state
	exposed_snapshot.player_current_health = 2.0
	_check(runtime.state.player_current_health == 100.0, "runtime state reads must return detached snapshots that cannot bypass revisioned commits")
	var stale: Dictionary = runtime.commit_candidate(candidate, base, 0)
	_check(not bool(stale["ok"]) and runtime.revision == 1, "stale restore revision must be rejected")
	_check(runtime.state.player_current_health == 100.0, "stale restore rejection must preserve live state")
	var tampered: SaveRestoreCandidate = SaveRestoreCandidate.new(candidate.state, {}, base)
	tampered.state.campaign.current_zone_id = "zone.missing"
	var rejected: Dictionary = runtime.commit_candidate(tampered, base, 1)
	_check(not bool(rejected["ok"]) and runtime.revision == 1, "candidate mutated after preparation must be revalidated and rejected")
	_check(runtime.state.player_current_health == 100.0, "failed validation must leave the complete live state unchanged")
	var other_registry: ContentRegistry = ContentRegistry.new()
	var other_zone: ZoneDefinitionResource = ZoneDefinitionResource.new()
	other_zone.content_id = "zone.different"; other_zone.display_name = "Different"
	var mismatched: Dictionary = other_registry.build([], [], [], [], [], [other_zone], [], [], [], [], [], [])
	_check(bool(mismatched["ok"]), "independent minimal registry should build")
	_check(not bool(runtime.commit_candidate(candidate, other_registry, 1)["ok"]), "candidate prepared against another registry must be rejected")
	_check(runtime.revision == 1 and runtime.state.player_current_health == 100.0, "registry mismatch must not mutate runtime state")

func _test_typed_gameplay_save_dto() -> void:
	var state: SaveGameState = SaveGameState.new()
	state.campaign.visited_zone_ids = PackedStringArray(["zone.starting_zone", "zone.forgotten_ruins"])
	state.campaign.current_zone_id = "zone.forgotten_ruins"
	state.player_current_health = 75.0
	state.player_position = Vector2(12.5, -8.25)
	state.next_item_instance_id_u64 = "0000000000000003"
	var inventory_item: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	inventory_item.instance_id_u64 = "0000000000000001"; inventory_item.definition_id = "item.inventory_fixture"
	var inventory_slot: SavedInventorySlot = SavedInventorySlot.new()
	inventory_slot.slot = 0; inventory_slot.item = inventory_item
	state.inventory_slots = [inventory_slot]
	var equipped_item: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	equipped_item.instance_id_u64 = "0000000000000002"; equipped_item.definition_id = "item.weapon_fixture"
	state.equipment.weapon = equipped_item
	state.campaign.active_objective_ids = PackedStringArray(["obj.active"])
	state.campaign.completed_objective_ids = PackedStringArray(["obj.completed"])
	state.replay.next_run_id_u64 = "0000000000000003"
	state.replay.completed_runs_u64 = "0000000000000001"
	state.replay.rewarded_run_ids_u64 = PackedStringArray(["0000000000000001"])
	var active_run: SavedReplayRun = SavedReplayRun.new()
	active_run.id_u64 = "0000000000000002"; active_run.seed_u64 = "ffffffffffffffff"; active_run.status = "Active"
	state.replay.active_run = active_run
	var previous_run: SavedReplayRun = SavedReplayRun.new()
	previous_run.id_u64 = "0000000000000001"; previous_run.seed_u64 = "0000000000000000"; previous_run.status = "Completed"
	state.replay.last_run = previous_run
	var valid: PackedStringArray = state.validate()
	_check(valid.is_empty(), "baseline typed gameplay save should validate")
	var payload: Dictionary = state.to_payload()
	_check(int(payload["payload_version"]) == SaveGameState.PAYLOAD_VERSION, "gameplay payload should carry its independent version")
	var decoded: Dictionary = SaveGameState.from_payload(payload)
	_check(bool(decoded["ok"]), "typed gameplay payload should decode and validate")
	var restored: SaveGameState = decoded["state"] as SaveGameState
	_check(restored.player_position == state.player_position and restored.campaign.to_dictionary() == state.campaign.to_dictionary() and restored.replay.to_dictionary() == state.replay.to_dictionary() and restored.inventory_slots[0].item.instance_id_u64 == inventory_item.instance_id_u64 and restored.equipment.weapon.instance_id_u64 == equipped_item.instance_id_u64, "typed gameplay DTO should preserve spatial, inventory, equipment, campaign and replay state")
	var malformed: Dictionary = payload.duplicate(true)
	malformed["next_item_instance_id_u64"] = "0000000000000000"
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "zero item instance sequence must be rejected")
	malformed = payload.duplicate(true)
	malformed["player_position"] = {"x": INF, "z": 0.0}
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "non-finite player position must be rejected")
	malformed = payload.duplicate(true)
	malformed["campaign"] = "not-an-object"
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "malformed campaign payload type must fail without runtime error")
	malformed = payload.duplicate(true)
	malformed["inventory_slots"] = "not-an-array"
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "malformed inventory payload type must fail without runtime error")
	malformed = payload.duplicate(true)
	malformed["inventory_slots"][0]["unexpected"] = true
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown inventory slot fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["equipment"]["unexpected"] = {}
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown equipment slots must be rejected")
	malformed = payload.duplicate(true)
	malformed["inventory_slots"][0]["item"]["unexpected"] = true
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown saved item fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["inventory_slots"][0]["item"]["modifiers"] = [{"modifier_id": "mod.test", "value": 1.0, "unexpected": true}]
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown saved modifier fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["progression"]["unexpected"] = true
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown progression fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["progression"]["attributes"]["luck"] = 1
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown progression attributes must be rejected")
	malformed = payload.duplicate(true)
	malformed["payload_version"] = "1"
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "gameplay payload version must be an integer")
	malformed = payload.duplicate(true)
	malformed["paid_enemy_xp_ids"] = [42]
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "paid enemy identities must be strings")
	malformed = payload.duplicate(true)
	malformed["player_position"]["y"] = 1.0
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown player position fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["campaign"]["visited_zone_ids"] = [42]
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "campaign identity arrays must contain strings")
	malformed = payload.duplicate(true)
	malformed["replay"]["rewarded_run_ids_u64"] = [1]
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "replay reward identities must be strings")
	malformed = payload.duplicate(true)
	malformed["campaign"]["current_zone_id"] = "enemy.not_a_zone"
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "campaign zone namespace mismatch must be rejected")
	malformed = payload.duplicate(true)
	malformed["campaign"]["unexpected"] = true
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown campaign fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["replay"]["active_run"]["unexpected"] = true
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "unknown replay-run fields must be rejected")
	malformed = payload.duplicate(true)
	malformed["replay"]["active_run"]["status"] = "Completed"
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "active replay DTO must retain Active status")
	malformed = payload.duplicate(true)
	malformed["progression"]["attributes"]["might"] = 99
	_check(not bool(SaveGameState.from_payload(malformed)["ok"]), "out-of-range attributes must be rejected")
	var typed_path: String = "user://m2_save_test/typed_slot.json"
	var typed_store: SaveStore = SaveStore.new()
	_check(bool(typed_store.write_game_state(typed_path, state, {"slot": "manual"})["ok"]), "save store should persist a validated typed gameplay state")
	var typed_loaded: Dictionary = typed_store.load_game_state(typed_path)
	_check(bool(typed_loaded["ok"]), "save store should return a validated typed gameplay candidate")
	_check((typed_loaded["state"] as SaveGameState).player_position == state.player_position, "typed save store should preserve player position")
	_check(typed_loaded["metadata"].get("slot", "") == "manual", "typed save store should preserve envelope metadata")
	var invalid_state: SaveGameState = SaveGameState.new()
	invalid_state.player_position.x = INF
	_check(not bool(typed_store.write_game_state(typed_path, invalid_state)["ok"]), "typed save store must reject invalid state before writing")
	_check(bool(typed_store.load_game_state(typed_path)["ok"]), "rejected typed write must preserve the previously committed save")
	var malformed_document: SaveDocument = SaveDocument.new({"payload_version": SaveGameState.PAYLOAD_VERSION}, {})
	_check(bool(typed_store.write_document(typed_path, malformed_document)["ok"]), "envelope-level writer should permit a structurally valid object payload for typed-load rejection test")
	_check(not bool(typed_store.load_game_state(typed_path)["ok"]), "typed loader must reject malformed gameplay payload without returning a candidate")
	var high_u64_state: SaveGameState = SaveGameState.new()
	high_u64_state.next_item_instance_id_u64 = "8000000000000001"
	var high_u64_item: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	high_u64_item.instance_id_u64 = "8000000000000000"
	high_u64_item.definition_id = "item.high_id_test"
	var high_u64_slot: SavedInventorySlot = SavedInventorySlot.new()
	high_u64_slot.slot = 0; high_u64_slot.item = high_u64_item
	high_u64_state.inventory_slots = [high_u64_slot]
	_check(high_u64_state.validate().is_empty(), "u64 sequence ordering must work above signed i64 maximum")
	high_u64_state.next_item_instance_id_u64 = "0000000000000001"
	_check(high_u64_state.validate().has("next_item_instance_id_not_above_existing:8000000000000000"), "u64 sequence ordering must reject wraparound below a high-bit instance")
	var item: SaveGameState.SavedItem = SaveGameState.SavedItem.new()
	item.definition_id = "item.iron_cleaver"
	item.instance_id_u64 = "0000000000000002"
	item.rarity = "Magic"
	var modifier: SaveGameState.SavedModifier = SaveGameState.SavedModifier.new()
	modifier.modifier_id = "mod.sharpness"
	modifier.value = 2.5
	item.modifiers.append(modifier)
	var item_payload: Dictionary = item.to_dictionary()
	_check(SaveGameState.SavedItem.from_dictionary(item_payload).validate().is_empty(), "typed item DTO should round-trip valid rarity and modifier data")
	item.modifiers.append(modifier)
	_check(SaveGameState.SavedItem.from_dictionary(item.to_dictionary()).validate().has("duplicate_item_modifier:mod.sharpness"), "duplicate rolled modifiers must be rejected")

func _test_save_store_atomic_round_trip_and_rejection() -> void:
	var path: String = "user://m2_save_test/slot_0.json"
	var store: SaveStore = SaveStore.new()
	var original: SaveDocument = SaveDocument.new({"character": {"level": 7, "xp_u64": Unsigned64Codec.encode(-1)}})
	var written: Dictionary = store.write_document(path, original)
	_check(bool(written["ok"]), "save store should write a valid document")
	var loaded: Dictionary = store.load_document(path)
	_check(bool(loaded["ok"]), "save store should load a valid document")
	var restored: SaveDocument = loaded["document"] as SaveDocument
	_check(restored.payload == original.payload, "save store should preserve payload")
	var replacement: SaveDocument = SaveDocument.new({"character": {"level": 8}})
	_check(bool(store.write_document(path, replacement)["ok"]), "save store should replace an existing save")
	var replaced: Dictionary = store.load_document(path)
	_check(bool(replaced["ok"]) and (replaced["document"] as SaveDocument).payload == replacement.payload, "replacement should be the complete new document")
	var absolute_path: String = ProjectSettings.globalize_path(path)
	var incomplete_temp: FileAccess = FileAccess.open(path + ".tmp", FileAccess.WRITE)
	incomplete_temp.store_string("{partially_written")
	incomplete_temp.close()
	var stable_load: Dictionary = store.load_document(path)
	_check(bool(stable_load["ok"]) and (stable_load["document"] as SaveDocument).payload == replacement.payload, "an abandoned partial temp file must not replace or corrupt the committed save")
	var invalid_replacement: SaveDocument = SaveDocument.new({"should_not_write": true})
	invalid_replacement.schema_version = SaveDocument.CURRENT_SCHEMA_VERSION + 1
	_check(not bool(store.write_document(path, invalid_replacement)["ok"]), "invalid future-schema replacement should be rejected")
	var preserved_load: Dictionary = store.load_document(path)
	_check(bool(preserved_load["ok"]) and (preserved_load["document"] as SaveDocument).payload == replacement.payload, "rejected save must leave the committed save untouched")
	var corrupt_file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	corrupt_file.store_string("{corrupt")
	corrupt_file.close()
	var corrupt_load: Dictionary = store.load_document(path)
	_check(not bool(corrupt_load["ok"]) and corrupt_load["document"] == null, "corrupt save must return no candidate document")
	var legacy_file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	legacy_file.store_string(JSON.stringify({"format": SaveDocument.FORMAT_ID, "schema_version": 1, "payload": {"legacy": true}}))
	legacy_file.close()
	var legacy_load: Dictionary = store.load_document(path, {1: Callable(self, "_migrate_envelope_v1_to_v2")})
	_check(bool(legacy_load["ok"]), "save store should migrate a legacy envelope before returning it")
	_check((legacy_load["document"] as SaveDocument).schema_version == 2, "save store should return the current migrated schema")
	_check(bool((legacy_load["document"] as SaveDocument).metadata.get("migrated_from_missing", false)), "legacy migration should receive the original envelope without synthesized fields")
	var future_file: FileAccess = FileAccess.open(path, FileAccess.WRITE)
	future_file.store_string(JSON.stringify({"format": SaveDocument.FORMAT_ID, "schema_version": 3, "metadata": {}, "payload": {}}))
	future_file.close()
	var future_load: Dictionary = store.load_document(path)
	_check(not bool(future_load["ok"]) and future_load["document"] == null, "future-version save must not produce a candidate document")
	_check(not bool(store.write_document("res://forbidden.json", original)["ok"]), "save store must reject project-resource write paths")
	DirAccess.remove_absolute(absolute_path + ".tmp")
	DirAccess.remove_absolute(absolute_path)
	DirAccess.remove_absolute(absolute_path.get_base_dir())


func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
