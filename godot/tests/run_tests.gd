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


func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
