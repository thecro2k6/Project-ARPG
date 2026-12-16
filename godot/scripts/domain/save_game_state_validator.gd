class_name SaveGameStateValidator
extends RefCounted

## Validates a decoded save against the exact content registry before any runtime mutation.

static func validate(state: SaveGameState, registry: ContentRegistry) -> PackedStringArray:
	var issues: Array[String] = []
	if state == null: return PackedStringArray(["save_state_is_null"])
	if registry == null: return PackedStringArray(["content_registry_is_null"])
	for issue: String in state.validate(): issues.append(issue)
	if state.progression == null or state.campaign == null or state.equipment == null:
		issues.sort()
		return PackedStringArray(issues)
	var seen_items: Dictionary = {}
	for entry: SavedInventorySlot in state.inventory_slots:
		if entry != null and entry.item != null: _validate_saved_item(entry.item, "inventory", "", registry, seen_items, issues)
	for slot: String in ["weapon", "armor", "trinket"]:
		var item_value: SaveGameState.SavedItem
		match slot:
			"weapon": item_value = state.equipment.weapon
			"armor": item_value = state.equipment.armor
			"trinket": item_value = state.equipment.trinket
		if item_value != null: _validate_saved_item(item_value, "equipment", slot, registry, seen_items, issues)
	for passive_id: String in state.progression.allocated_passive_ids:
		if not registry.get_definition(passive_id) is PassiveDefinitionResource: issues.append("save_references_missing_passive:%s" % passive_id)
	var current_zone: String = str(state.campaign.current_zone_id)
	if not registry.get_definition(current_zone) is ZoneDefinitionResource: issues.append("save_references_missing_current_zone:%s" % current_zone)
	for zone_id: Variant in state.campaign.visited_zone_ids:
		if not registry.get_definition(str(zone_id)) is ZoneDefinitionResource: issues.append("save_references_missing_visited_zone:%s" % str(zone_id))
	for objective_id: Variant in state.campaign.active_objective_ids + state.campaign.completed_objective_ids:
		if not registry.get_definition(str(objective_id)) is ObjectiveDefinitionResource: issues.append("save_references_missing_objective:%s" % str(objective_id))
	for encounter_id: Variant in state.campaign.cleared_encounter_ids:
		if not registry.get_definition(str(encounter_id)) is EncounterDefinitionResource: issues.append("save_references_missing_encounter:%s" % str(encounter_id))
	for reward_id: Variant in state.campaign.consumed_reward_ids:
		if not registry.get_definition(str(reward_id)) is RewardDefinitionResource: issues.append("save_references_missing_reward:%s" % str(reward_id))
	var checkpoint_id: String = str(state.campaign.active_checkpoint_id)
	if not checkpoint_id.is_empty() and registry.get_definition(current_zone) is ZoneDefinitionResource:
		if not (registry.get_definition(current_zone) as ZoneDefinitionResource).checkpoint_ids.has(checkpoint_id): issues.append("save_checkpoint_not_in_current_zone:%s" % checkpoint_id)
	issues.sort()
	return PackedStringArray(issues)

static func _validate_saved_item(item: SaveGameState.SavedItem, source: String, equipment_slot: String, registry: ContentRegistry, seen: Dictionary, issues: Array[String]) -> void:
	var definition: Resource = registry.get_definition(item.definition_id)
	if not definition is ItemDefinitionResource:
		issues.append("save_references_missing_item:%s" % item.definition_id)
		return
	var item_definition: ItemDefinitionResource = definition as ItemDefinitionResource
	if item.quantity > item_definition.max_stack: issues.append("save_item_quantity_exceeds_definition:%s" % item.definition_id)
	if not equipment_slot.is_empty() and item_definition.category_key() != equipment_slot: issues.append("save_equipment_category_mismatch:%s:%s" % [equipment_slot, item.definition_id])
	for saved_modifier: SaveGameState.SavedModifier in item.modifiers:
		var modifier_resource: Resource = registry.get_definition(saved_modifier.modifier_id)
		if not modifier_resource is ModifierDefinition:
			issues.append("save_references_missing_modifier:%s" % saved_modifier.modifier_id)
			continue
		var modifier: ModifierDefinition = modifier_resource as ModifierDefinition
		if not item_definition.allowed_modifier_ids.has(saved_modifier.modifier_id): issues.append("save_modifier_not_allowed_on_item:%s:%s" % [item.definition_id, saved_modifier.modifier_id])
		if not modifier.allowed_categories.has(item_definition.category_key()): issues.append("save_modifier_category_incompatible:%s:%s" % [item.definition_id, saved_modifier.modifier_id])
		if saved_modifier.value < modifier.minimum_value or saved_modifier.value > modifier.maximum_value: issues.append("save_modifier_roll_out_of_bounds:%s" % saved_modifier.modifier_id)
	if seen.has(item.instance_id_u64): issues.append("save_duplicate_item_instance:%s" % item.instance_id_u64)
	seen[item.instance_id_u64] = source
