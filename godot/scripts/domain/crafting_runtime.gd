class_name CraftingRuntime
extends RefCounted

## Atomic deterministic affix tempering. The target keeps its stable item instance ID.

static func temper_equipment(inventory: InventoryState, equipment: EquipmentState, catalog: ItemCatalog, recipe: CraftingRecipeDefinitionResource, target_kind: String, target_slot: int, expected_instance_id: String, sequence_u64: String) -> Dictionary:
	if inventory == null or equipment == null or catalog == null or recipe == null: return {"ok": false, "error": "crafting_dependency_missing"}
	var recipe_issues: PackedStringArray = recipe.validate()
	if not recipe_issues.is_empty(): return {"ok": false, "error": "crafting_recipe_invalid", "issues": recipe_issues}
	var sequence_result: Dictionary = Unsigned64Codec.decode(sequence_u64)
	if not bool(sequence_result.get("ok", false)) or sequence_u64 == "0000000000000000": return {"ok": false, "error": "crafting_sequence_invalid"}
	var target: ItemInstance
	if target_kind == "inventory": target = inventory.get_item(target_slot)
	elif target_kind == "equipment": target = equipment.get_item(_equipment_slot_key(target_slot))
	else: return {"ok": false, "error": "crafting_target_kind_invalid"}
	if target == null: return {"ok": false, "error": "crafting_target_missing"}
	if target.instance_id_u64 != expected_instance_id: return {"ok": false, "error": "crafting_target_identity_mismatch"}
	var definition: ItemDefinitionResource = catalog.get_item(target.definition_id)
	if definition == null: return {"ok": false, "error": "crafting_target_definition_missing"}
	var category_key: String = definition.category_key()
	if not ["weapon", "armor", "trinket"].has(category_key) or not recipe.allowed_categories.has(category_key): return {"ok": false, "error": "crafting_target_category_unsupported"}
	var material_definition: ItemDefinitionResource = catalog.get_item(recipe.material_item_id)
	if material_definition == null or material_definition.category != ItemDefinitionResource.Category.SUPPLY: return {"ok": false, "error": "crafting_material_invalid"}
	var cost: int
	var new_rarity: ItemInstance.Rarity
	match target.rarity:
		ItemInstance.Rarity.NORMAL: cost = recipe.normal_to_magic_cost; new_rarity = ItemInstance.Rarity.MAGIC
		ItemInstance.Rarity.MAGIC: cost = recipe.magic_to_rare_cost; new_rarity = ItemInstance.Rarity.RARE
		_: return {"ok": false, "error": "crafting_maximum_rarity"}
	if inventory.quantity_of(recipe.material_item_id) < cost: return {"ok": false, "error": "crafting_insufficient_materials"}
	var existing: Dictionary = {}
	for modifier: Dictionary in target.rolled_modifiers: existing[str(modifier.get("modifier_id", ""))] = true
	var eligible: Array[ModifierDefinition] = []
	var total_weight: int = 0
	for modifier_id: String in catalog.modifier_ids_for_category(category_key):
		if existing.has(modifier_id) or not definition.allowed_modifier_ids.has(modifier_id): continue
		var modifier: ModifierDefinition = catalog.get_modifier(modifier_id)
		if modifier == null or modifier.weight <= 0: continue
		total_weight += modifier.weight
		eligible.append(modifier)
	if eligible.is_empty() or total_weight <= 0 or total_weight > 0xFFFFFFFF: return {"ok": false, "error": "crafting_no_eligible_affixes"}
	var decoded_id: Dictionary = Unsigned64Codec.decode(expected_instance_id)
	if not bool(decoded_id.get("ok", false)): return {"ok": false, "error": "crafting_target_identity_invalid"}
	var item_bits: int = int(decoded_id["value"])
	var rotated: int = (item_bits << 17) | ((item_bits >> 47) & 0x1FFFF)
	var seed: int = int(sequence_result["value"]) ^ rotated ^ -6884282663029611473
	var rng: DeterministicRng = DeterministicRng.new(seed)
	var draw: int = rng.next_u32_bounded(total_weight)
	var selected: ModifierDefinition
	for modifier: ModifierDefinition in eligible:
		if draw < modifier.weight:
			selected = modifier
			break
		draw -= modifier.weight
	if selected == null: return {"ok": false, "error": "crafting_weight_pool_invalid"}
	# Rust AffixDefinition carries a concrete StatModifier; authored Godot equivalents
	# therefore use a fixed value (the current min/max bounds are intentionally equal).
	var rolled_value: float = selected.minimum_value
	var output: ItemInstance = target.duplicate_instance()
	output.rarity = new_rarity
	output.rolled_modifiers.append({"modifier_id": selected.content_id, "value": rolled_value})
	var output_issues: PackedStringArray = catalog.validate_instance(output)
	if not output_issues.is_empty(): return {"ok": false, "error": "crafting_output_invalid", "issues": output_issues}
	var staged_inventory: InventoryState = InventoryState.new()
	staged_inventory.initialize(inventory.capacity())
	staged_inventory.copy_state_from(inventory)
	var staged_equipment: EquipmentState = EquipmentState.new()
	staged_equipment.copy_state_from(equipment)
	var consumed: Dictionary = staged_inventory.consume_definition_quantity(recipe.material_item_id, cost)
	if not bool(consumed.get("ok", false)): return {"ok": false, "error": "crafting_insufficient_materials"}
	var replaced: Dictionary
	if target_kind == "inventory": replaced = staged_inventory.replace_item_at(target_slot, expected_instance_id, output, catalog)
	else: replaced = staged_equipment.replace_item(_equipment_slot_key(target_slot), expected_instance_id, output, catalog)
	if not bool(replaced.get("ok", false)): return {"ok": false, "error": "crafting_target_changed_during_commit", "details": replaced}
	var staged_issues: PackedStringArray = staged_inventory.validate(catalog)
	staged_issues.append_array(staged_equipment.validate(catalog, staged_inventory))
	if not staged_issues.is_empty(): return {"ok": false, "error": "crafting_staged_state_invalid", "issues": staged_issues}
	inventory.copy_state_from(staged_inventory)
	equipment.copy_state_from(staged_equipment)
	return {"ok": true, "recipe_id": recipe.content_id, "item_instance_id": expected_instance_id, "old_rarity": target.rarity, "new_rarity": new_rarity, "added_modifier": {"modifier_id": selected.content_id, "value": rolled_value}, "material_cost": cost, "sequence_u64": sequence_u64}

static func _equipment_slot_key(slot: int) -> String:
	return ["weapon", "armor", "trinket"][slot] if slot >= 0 and slot < 3 else ""
