class_name LootRuntime
extends RefCounted

## Deterministic weighted loot generation with no-drop, quantity, rarity and distinct affix rolls.

static func encounter_drop_seed(encounter_seed: int, spawn_index: int) -> int:
	return DeterministicRng.encounter_drop_seed(encounter_seed, spawn_index)

static func roll_table(table: LootTableDefinitionResource, catalog: ItemCatalog, id_generator: ItemInstanceIdGenerator, seed: int) -> Dictionary:
	if table == null or catalog == null or id_generator == null:
		return {"ok": false, "error": "loot_roll_input_missing", "drops": []}
	var table_issues: PackedStringArray = table.validate()
	if not table_issues.is_empty(): return {"ok": false, "error": "invalid_loot_table", "issues": table_issues, "drops": []}
	var total_weight: int = table.no_drop_weight
	for weight: int in table.weights: total_weight += weight
	if total_weight <= 0 or total_weight > 0xFFFFFFFF:
		return {"ok": false, "error": "loot_total_weight_out_of_range", "drops": []}
	for index: int in range(table.item_ids.size()):
		var definition: ItemDefinitionResource = catalog.get_item(table.item_ids[index])
		if definition == null: return {"ok": false, "error": "loot_item_definition_missing:%s" % table.item_ids[index], "drops": []}
		var max_quantity: int = table.maximum_quantities[index] if index < table.maximum_quantities.size() else (table.minimum_quantities[index] if index < table.minimum_quantities.size() else 1)
		if max_quantity > definition.max_stack: return {"ok": false, "error": "loot_quantity_exceeds_item_stack:%s" % definition.content_id, "drops": []}
		var magic_weight: int = table.magic_rarity_weights[index] if index < table.magic_rarity_weights.size() else 0
		var rare_weight: int = table.rare_rarity_weights[index] if index < table.rare_rarity_weights.size() else 0
		var eligible: int = definition.allowed_modifier_ids.size()
		if definition.category == ItemDefinitionResource.Category.SUPPLY and (magic_weight > 0 or rare_weight > 0):
			return {"ok": false, "error": "supply_item_rarity_invalid:%s" % definition.content_id, "drops": []}
		if magic_weight > 0 and eligible < 1: return {"ok": false, "error": "magic_rarity_requires_affix:%s" % definition.content_id, "drops": []}
		if rare_weight > 0 and eligible < 2: return {"ok": false, "error": "rare_rarity_requires_two_affixes:%s" % definition.content_id, "drops": []}
	var rng: DeterministicRng = DeterministicRng.new(seed)
	var roll_span: int = table.maximum_rolls - table.minimum_rolls + 1
	var roll_count: int = table.minimum_rolls + rng.next_u32_bounded(roll_span)
	var drops: Array[ItemInstance] = []
	for _roll: int in range(roll_count):
		var cursor: int = rng.next_u32_bounded(total_weight)
		if cursor < table.no_drop_weight: continue
		cursor -= table.no_drop_weight
		var chosen_index: int = -1
		for index: int in range(table.weights.size()):
			if cursor < table.weights[index]:
				chosen_index = index
				break
			cursor -= table.weights[index]
		if chosen_index < 0: continue
		var item_definition: ItemDefinitionResource = catalog.get_item(table.item_ids[chosen_index])
		var minimum_quantity: int = table.minimum_quantities[chosen_index] if chosen_index < table.minimum_quantities.size() else 1
		var maximum_quantity: int = table.maximum_quantities[chosen_index] if chosen_index < table.maximum_quantities.size() else minimum_quantity
		var quantity: int = minimum_quantity + rng.next_u32_bounded(maximum_quantity - minimum_quantity + 1)
		var rarity: ItemInstance.Rarity = ItemInstance.Rarity.NORMAL
		if item_definition.category != ItemDefinitionResource.Category.SUPPLY:
			var normal_weight: int = table.normal_rarity_weights[chosen_index] if chosen_index < table.normal_rarity_weights.size() else 100
			var magic_weight: int = table.magic_rarity_weights[chosen_index] if chosen_index < table.magic_rarity_weights.size() else 0
			var rare_weight: int = table.rare_rarity_weights[chosen_index] if chosen_index < table.rare_rarity_weights.size() else 0
			var rarity_total: int = normal_weight + magic_weight + rare_weight
			var rarity_cursor: int = rng.next_u32_bounded(rarity_total)
			if rarity_cursor >= normal_weight:
				if rarity_cursor < normal_weight + magic_weight: rarity = ItemInstance.Rarity.MAGIC
				else: rarity = ItemInstance.Rarity.RARE
		var rolled: Array[Dictionary] = _roll_distinct_modifiers(item_definition, rarity, catalog, rng)
		var allocated: Dictionary = id_generator.allocate()
		if not bool(allocated.get("ok", false)):
			return {"ok": false, "error": "item_instance_id_exhausted", "drops": []}
		var created: Dictionary = ItemInstance.create(allocated["instance_id_u64"], item_definition.content_id, rarity, quantity, rolled, catalog)
		if not bool(created.get("ok", false)):
			return {"ok": false, "error": "generated_item_invalid", "issues": created.get("issues", []), "drops": []}
		drops.append(created["item"] as ItemInstance)
	return {"ok": true, "drops": drops, "next_item_instance_id_u64": id_generator.next_id_u64}

static func build_baseline_tables() -> Array[Resource]:
	var tables: Array[Resource] = []
	var stalker: LootTableDefinitionResource = _make_table("loot.ashen_stalker", 20, 1, 2,
		["item.iron_cleaver", "item.tattered_brigandine", "item.ashen_band", "item.ashen_shard"],
		[35, 30, 20, 25], [1, 1, 1, 1], [1, 1, 1, 3],
		[30, 35, 25, 100], [50, 45, 55, 0], [20, 20, 20, 0])
	var mauler: LootTableDefinitionResource = _make_table("loot.ashen_mauler", 10, 1, 2,
		["item.oak_maul", "item.warden_hauberk", "item.ashen_band", "item.ashen_shard"],
		[35, 35, 25, 20], [1, 1, 1, 2], [1, 1, 1, 4],
		[20, 20, 20, 100], [50, 50, 50, 0], [30, 30, 30, 0])
	tables.append(stalker)
	tables.append(mauler)
	return tables

static func _roll_distinct_modifiers(item_definition: ItemDefinitionResource, rarity: ItemInstance.Rarity, catalog: ItemCatalog, rng: DeterministicRng) -> Array[Dictionary]:
	var desired_count: int = [0, 1, 2][rarity]
	var remaining: Array[ModifierDefinition] = []
	for modifier_id: String in item_definition.allowed_modifier_ids:
		var modifier: ModifierDefinition = catalog.get_modifier(modifier_id)
		if modifier != null: remaining.append(modifier)
	var result: Array[Dictionary] = []
	for _index: int in range(desired_count):
		if remaining.is_empty(): break
		var total: int = 0
		for modifier: ModifierDefinition in remaining: total += modifier.weight
		var cursor: int = rng.next_u32_bounded(total)
		var chosen_index: int = 0
		for index: int in range(remaining.size()):
			if cursor < remaining[index].weight:
				chosen_index = index
				break
			cursor -= remaining[index].weight
		var chosen: ModifierDefinition = remaining[chosen_index]
		remaining.remove_at(chosen_index)
		var unit: float = float((rng.next_u64() >> 40) & 0xFFFFFF) / 16777216.0
		var value: float = lerpf(chosen.minimum_value, chosen.maximum_value, unit)
		result.append({"modifier_id": chosen.content_id, "value": value})
	return result

static func _make_table(table_id: String, no_drop: int, min_rolls: int, max_rolls: int, item_ids: Array[String], weights: Array[int], min_quantities: Array[int], max_quantities: Array[int], normal: Array[int], magic: Array[int], rare: Array[int]) -> LootTableDefinitionResource:
	var table: LootTableDefinitionResource = LootTableDefinitionResource.new()
	table.content_id = table_id
	table.display_name = table_id.get_slice(".", 1).replace("_", " ").capitalize()
	table.no_drop_weight = no_drop
	table.minimum_rolls = min_rolls
	table.maximum_rolls = max_rolls
	table.item_ids = item_ids
	table.weights = weights
	table.minimum_quantities = min_quantities
	table.maximum_quantities = max_quantities
	table.normal_rarity_weights = normal
	table.magic_rarity_weights = magic
	table.rare_rarity_weights = rare
	return table
