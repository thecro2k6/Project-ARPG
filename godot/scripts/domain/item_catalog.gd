class_name ItemCatalog
extends RefCounted

## Immutable-by-convention validated snapshot of item and modifier Resources.

var _items: Dictionary = {}
var _modifiers: Dictionary = {}

func build(item_definitions: Array[Resource], modifier_definitions: Array[Resource]) -> Dictionary:
	_items.clear()
	_modifiers.clear()
	var issues: PackedStringArray = []
	for resource: Resource in modifier_definitions:
		var modifier: ModifierDefinition = resource as ModifierDefinition
		if modifier == null:
			issues.append("item_catalog_non_modifier_resource")
			continue
		issues.append_array(modifier.validate())
		if _modifiers.has(modifier.content_id): issues.append("duplicate_modifier_id:%s" % modifier.content_id)
		else: _modifiers[modifier.content_id] = modifier.duplicate(true)
	for resource: Resource in item_definitions:
		var definition: ItemDefinitionResource = resource as ItemDefinitionResource
		if definition == null:
			issues.append("item_catalog_non_item_resource")
			continue
		issues.append_array(definition.validate())
		if _items.has(definition.content_id): issues.append("duplicate_item_definition_id:%s" % definition.content_id)
		else: _items[definition.content_id] = definition.duplicate(true)
	for item_id: String in _items:
		var definition: ItemDefinitionResource = _items[item_id]
		for modifier_id: String in definition.allowed_modifier_ids:
			if not _modifiers.has(modifier_id):
				issues.append("item_modifier_missing:%s:%s" % [item_id, modifier_id])
			else:
				var modifier: ModifierDefinition = _modifiers[modifier_id]
				if not modifier.allowed_categories.has(definition.category_key()):
					issues.append("item_modifier_category_ineligible:%s:%s" % [item_id, modifier_id])
	issues.sort()
	if not issues.is_empty():
		_items.clear()
		_modifiers.clear()
		return {"ok": false, "catalog": null, "issues": issues}
	return {"ok": true, "catalog": self, "issues": PackedStringArray()}

func build_from_registry(registry: ContentRegistry) -> Dictionary:
	if registry == null: return {"ok": false, "catalog": null, "issues": PackedStringArray(["content_registry_missing"])}
	var items: Array[Resource] = []
	var modifiers: Array[Resource] = []
	for item_id: String in registry.get_ids("item"): items.append(registry.get_definition(item_id))
	for modifier_id: String in registry.get_ids("mod"): modifiers.append(registry.get_definition(modifier_id))
	return build(items, modifiers)

func get_item(item_id: String) -> ItemDefinitionResource:
	var definition: ItemDefinitionResource = _items.get(item_id) as ItemDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_modifier(modifier_id: String) -> ModifierDefinition:
	var definition: ModifierDefinition = _modifiers.get(modifier_id) as ModifierDefinition
	return definition.duplicate(true) if definition != null else null

func item_ids() -> PackedStringArray:
	var ids: Array[String] = []
	for item_id: Variant in _items.keys(): ids.append(str(item_id))
	ids.sort()
	return PackedStringArray(ids)

func modifier_ids_for_category(category: String) -> PackedStringArray:
	var ids: Array[String] = []
	for modifier_id: String in _modifiers:
		var modifier: ModifierDefinition = _modifiers[modifier_id]
		if modifier.allowed_categories.has(category): ids.append(modifier_id)
	ids.sort()
	return PackedStringArray(ids)

func validate_instance(item: ItemInstance) -> PackedStringArray:
	var issues: PackedStringArray = []
	if item == null:
		issues.append("item_instance_missing")
		return issues
	var id_result: Dictionary = Unsigned64Codec.decode(item.instance_id_u64)
	if not bool(id_result.get("ok", false)) or int(id_result.get("value", 0)) == 0: issues.append("invalid_item_instance_id")
	if not bool(ContentId.parse_for_namespace(item.definition_id, "item").get("ok", false)): issues.append("invalid_item_definition_id:%s" % item.definition_id)
	var definition: ItemDefinitionResource = _items.get(item.definition_id) as ItemDefinitionResource
	if definition == null:
		issues.append("item_definition_missing:%s" % item.definition_id)
		return issues
	if item.quantity < 1 or item.quantity > definition.max_stack: issues.append("item_stack_quantity_invalid:%s" % item.definition_id)
	if item.rarity < ItemInstance.Rarity.NORMAL or item.rarity > ItemInstance.Rarity.RARE: issues.append("item_rarity_invalid:%s" % item.definition_id)
	var expected_count: int = [0, 1, 2][clampi(item.rarity, 0, 2)]
	if item.rolled_modifiers.size() != expected_count: issues.append("item_rarity_modifier_count_mismatch:%s" % item.definition_id)
	if definition.category == ItemDefinitionResource.Category.SUPPLY and (item.rarity != ItemInstance.Rarity.NORMAL or not item.rolled_modifiers.is_empty()): issues.append("supply_item_must_be_normal_without_modifiers:%s" % item.definition_id)
	var seen: Dictionary = {}
	for rolled: Dictionary in item.rolled_modifiers:
		if rolled.size() != 2 or not rolled.has("modifier_id") or not rolled.has("value"):
			issues.append("rolled_modifier_shape_invalid:%s" % item.definition_id)
			continue
		var modifier_id: String = str(rolled["modifier_id"])
		if seen.has(modifier_id): issues.append("duplicate_rolled_modifier:%s:%s" % [item.definition_id, modifier_id])
		seen[modifier_id] = true
		if not definition.allowed_modifier_ids.has(modifier_id):
			issues.append("rolled_modifier_not_allowed:%s:%s" % [item.definition_id, modifier_id])
			continue
		var modifier: ModifierDefinition = _modifiers.get(modifier_id) as ModifierDefinition
		var value: float = float(rolled["value"])
		if modifier == null or not is_finite(value) or value < modifier.minimum_value or value > modifier.maximum_value:
			issues.append("rolled_modifier_value_invalid:%s:%s" % [item.definition_id, modifier_id])
	issues.sort()
	return issues

func combined_modifiers(item: ItemInstance) -> Array[Dictionary]:
	var result: Array[Dictionary] = []
	if item == null: return result
	var definition: ItemDefinitionResource = _items.get(item.definition_id) as ItemDefinitionResource
	if definition == null: return result
	for implicit: StatModifierResource in definition.implicit_modifiers:
		result.append({"stat": implicit.stat, "value": implicit.value})
	for rolled: Dictionary in item.rolled_modifiers:
		var modifier: ModifierDefinition = _modifiers.get(str(rolled.get("modifier_id", ""))) as ModifierDefinition
		if modifier != null: result.append({"stat": modifier.stat, "value": float(rolled.get("value", 0.0))})
	return result

static func build_baseline() -> Dictionary:
	var items: Array[Resource] = []
	var modifiers: Array[Resource] = []
	items.append(_make_item("item.iron_cleaver", "Iron Cleaver", ItemDefinitionResource.Category.WEAPON, 1, ["mod.of_brutality", "mod.of_precision", "mod.of_haste"], [{"stat": StatModifierResource.Stat.FLAT_STRIKE_DAMAGE, "value": 4.0}]))
	items.append(_make_item("item.oak_maul", "Oak Maul", ItemDefinitionResource.Category.WEAPON, 1, ["mod.of_brutality", "mod.of_precision", "mod.of_haste"], [{"stat": StatModifierResource.Stat.FLAT_STRIKE_DAMAGE, "value": 6.0}]))
	items.append(_make_item("item.tattered_brigandine", "Tattered Brigandine", ItemDefinitionResource.Category.ARMOR, 1, ["mod.of_vitality", "mod.of_swiftness"], [{"stat": StatModifierResource.Stat.MAX_HEALTH_BONUS, "value": 20.0}]))
	items.append(_make_item("item.warden_hauberk", "Warden Hauberk", ItemDefinitionResource.Category.ARMOR, 1, ["mod.of_vitality", "mod.of_swiftness"], [{"stat": StatModifierResource.Stat.MAX_HEALTH_BONUS, "value": 35.0}]))
	items.append(_make_item("item.ashen_band", "Ashen Band", ItemDefinitionResource.Category.TRINKET, 1, ["mod.of_brutality", "mod.of_precision", "mod.of_vitality", "mod.of_haste", "mod.of_swiftness"], [{"stat": StatModifierResource.Stat.MOVEMENT_SPEED_PERCENT, "value": 0.08}]))
	items.append(_make_item("item.ashen_shard", "Ashen Shard", ItemDefinitionResource.Category.SUPPLY, 10, [], []))
	modifiers.append(_make_modifier("mod.of_brutality", "of Brutality", ModifierDefinition.Stat.FLAT_STRIKE_DAMAGE, 3.0, 3.0, ["weapon", "trinket"], 40))
	modifiers.append(_make_modifier("mod.of_precision", "of Precision", ModifierDefinition.Stat.PERCENT_STRIKE_DAMAGE, 0.15, 0.15, ["weapon", "trinket"], 35))
	modifiers.append(_make_modifier("mod.of_vitality", "of Vitality", ModifierDefinition.Stat.MAX_HEALTH_BONUS, 25.0, 25.0, ["armor", "trinket"], 45))
	modifiers.append(_make_modifier("mod.of_haste", "of Haste", ModifierDefinition.Stat.ACTION_SPEED_PERCENT, 0.12, 0.12, ["weapon", "trinket"], 30))
	modifiers.append(_make_modifier("mod.of_swiftness", "of Swiftness", ModifierDefinition.Stat.MOVEMENT_SPEED_PERCENT, 0.10, 0.10, ["armor", "trinket"], 35))
	var catalog: ItemCatalog = ItemCatalog.new()
	var result: Dictionary = catalog.build(items, modifiers)
	result["items"] = items
	result["modifiers"] = modifiers
	return result

static func _make_item(item_id: String, name: String, category: ItemDefinitionResource.Category, stack: int, allowed: Array[String], implicit_values: Array[Dictionary]) -> ItemDefinitionResource:
	var definition: ItemDefinitionResource = ItemDefinitionResource.new()
	definition.content_id = item_id
	definition.display_name = name
	definition.category = category
	definition.max_stack = stack
	definition.allowed_modifier_ids = allowed
	for entry: Dictionary in implicit_values:
		var modifier: StatModifierResource = StatModifierResource.new()
		modifier.stat = entry["stat"]
		modifier.value = float(entry["value"])
		definition.implicit_modifiers.append(modifier)
	return definition

static func _make_modifier(modifier_id: String, name: String, stat: ModifierDefinition.Stat, minimum: float, maximum: float, categories: Array[String], weight: int) -> ModifierDefinition:
	var definition: ModifierDefinition = ModifierDefinition.new()
	definition.content_id = modifier_id
	definition.display_name = name
	definition.stat = stat
	definition.minimum_value = minimum
	definition.maximum_value = maximum
	definition.allowed_categories = categories
	definition.weight = weight
	return definition
