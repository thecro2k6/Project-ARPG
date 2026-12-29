class_name InventoryPersistence
extends RefCounted

## Detached projection between runtime item ownership and the typed M2 save DTOs.

static func capture(inventory: InventoryState, equipment: EquipmentState, id_generator: ItemInstanceIdGenerator, catalog: ItemCatalog, progression_runtime: ProgressionRuntime = null, passive_catalog: PassiveCatalog = null, campaign_runtime: CampaignRuntime = null) -> Dictionary:
	if inventory == null or equipment == null or id_generator == null or catalog == null:
		return {"ok": false, "error": "inventory_save_input_missing"}
	var ownership_issues: PackedStringArray = inventory.validate(catalog)
	ownership_issues.append_array(equipment.validate(catalog, inventory))
	if not ownership_issues.is_empty(): return {"ok": false, "error": "live_item_ownership_invalid", "issues": ownership_issues}
	var generator_copy: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	if not generator_copy.initialize(id_generator.next_id_u64): return {"ok": false, "error": "invalid_next_item_id"}
	for item: ItemInstance in inventory.get_slots_snapshot():
		if item != null and not generator_copy.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	for slot: String in EquipmentState.SLOT_KEYS:
		var item: ItemInstance = equipment.get_item(slot)
		if item != null and not generator_copy.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	var state: SaveGameState = SaveGameState.new()
	state.next_item_instance_id_u64 = generator_copy.next_id_u64
	state.inventory_slots = inventory.to_saved_slots()
	state.equipment = equipment.to_saved_state()
	if progression_runtime != null:
		var progression_capture: Dictionary = ProgressionPersistence.capture(progression_runtime, passive_catalog)
		if not bool(progression_capture.get("ok", false)): return progression_capture
		state.progression = progression_capture["progression"] as SaveGameState.SavedProgression
		state.paid_enemy_xp_ids = progression_capture["paid_enemy_xp_ids"]
	if campaign_runtime != null:
		var campaign_capture: Dictionary = CampaignPersistence.capture(campaign_runtime)
		if not bool(campaign_capture.get("ok", false)): return campaign_capture
		state.campaign = campaign_capture["campaign"] as SavedCampaignState
	var issues: PackedStringArray = state.validate()
	if not issues.is_empty(): return {"ok": false, "error": "captured_save_state_invalid", "issues": issues}
	return {"ok": true, "state": state}

static func restore(state: SaveGameState, catalog: ItemCatalog, capacity: int = SaveGameState.INVENTORY_CAPACITY, passive_catalog: PassiveCatalog = null, campaign_catalog: CampaignCatalog = null) -> Dictionary:
	if state == null or catalog == null: return {"ok": false, "error": "save_state_or_catalog_missing"}
	var issues: PackedStringArray = state.validate()
	if not issues.is_empty(): return {"ok": false, "error": "save_state_invalid", "issues": issues}
	var inventory: InventoryState = InventoryState.new()
	if not inventory.initialize(capacity): return {"ok": false, "error": "inventory_capacity_invalid"}
	var inventory_result: Dictionary = inventory.restore_from_saved_slots(state.inventory_slots, catalog)
	if not bool(inventory_result.get("ok", false)): return {"ok": false, "error": "inventory_restore_failed", "details": inventory_result}
	var equipment: EquipmentState = EquipmentState.new()
	var equipment_result: Dictionary = equipment.restore_from_saved_state(state.equipment, catalog, inventory)
	if not bool(equipment_result.get("ok", false)): return {"ok": false, "error": "equipment_restore_failed", "details": equipment_result}
	var generator: ItemInstanceIdGenerator = ItemInstanceIdGenerator.new()
	if not generator.initialize(state.next_item_instance_id_u64): return {"ok": false, "error": "save_next_item_id_invalid"}
	for item: ItemInstance in inventory.get_slots_snapshot():
		if item != null and not generator.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	for slot: String in EquipmentState.SLOT_KEYS:
		var item: ItemInstance = equipment.get_item(slot)
		if item != null and not generator.advance_past(item.instance_id_u64): return {"ok": false, "error": "item_instance_id_exhausted"}
	var final_issues: PackedStringArray = inventory.validate(catalog)
	final_issues.append_array(equipment.validate(catalog, inventory))
	if not final_issues.is_empty(): return {"ok": false, "error": "restored_item_ownership_invalid", "issues": final_issues}
	var result: Dictionary = {"ok": true, "inventory": inventory, "equipment": equipment, "id_generator": generator}
	if passive_catalog == null:
		var saved_progression: SaveGameState.SavedProgression = state.progression
		var has_progression_state: bool = saved_progression.level != 1 or saved_progression.xp_u64 != "0000000000000000" or saved_progression.might != CharacterProgression.ATTRIBUTE_BASE or saved_progression.vitality != CharacterProgression.ATTRIBUTE_BASE or saved_progression.agility != CharacterProgression.ATTRIBUTE_BASE or saved_progression.available_attribute_points != 0 or not saved_progression.allocated_passive_ids.is_empty() or saved_progression.available_passive_points != 0 or not state.paid_enemy_xp_ids.is_empty()
		if has_progression_state: return {"ok": false, "error": "passive_catalog_required_for_progression_restore"}
	if passive_catalog != null:
		var progression_result: Dictionary = ProgressionPersistence.restore(state.progression, state.paid_enemy_xp_ids, passive_catalog)
		if not bool(progression_result.get("ok", false)): return {"ok": false, "error": "progression_restore_failed", "details": progression_result}
		result["progression_runtime"] = progression_result["runtime"]
	if campaign_catalog == null:
		var saved_campaign: SavedCampaignState = state.campaign
		var has_campaign_state: bool = saved_campaign.current_zone_id != "zone.starting_zone" or saved_campaign.visited_zone_ids != PackedStringArray(["zone.starting_zone"]) or not saved_campaign.active_checkpoint_id.is_empty() or not saved_campaign.active_objective_ids.is_empty() or not saved_campaign.completed_objective_ids.is_empty() or not saved_campaign.cleared_encounter_ids.is_empty() or not saved_campaign.consumed_reward_ids.is_empty() or not saved_campaign.reached_location_ids.is_empty() or not saved_campaign.boss_cleared_ids.is_empty()
		if has_campaign_state: return {"ok": false, "error": "campaign_catalog_required_for_campaign_restore"}
	else:
		var campaign_result: Dictionary = CampaignPersistence.restore(state.campaign, campaign_catalog, state.paid_enemy_xp_ids)
		if not bool(campaign_result.get("ok", false)): return {"ok": false, "error": "campaign_restore_failed", "details": campaign_result}
		var reconciliation: Dictionary = campaign_result.get("reconciliation_outcome", {})
		if int(reconciliation.get("granted_xp", 0)) > 0:
			if not result.has("progression_runtime"): return {"ok": false, "error": "campaign_reconciliation_requires_progression_runtime", "details": reconciliation}
			var progression_runtime: ProgressionRuntime = result["progression_runtime"]
			var xp_result: Dictionary = progression_runtime.progression.award_xp(int(reconciliation["granted_xp"]))
			if not bool(xp_result.get("ok", false)): return {"ok": false, "error": "campaign_reconciliation_xp_failed", "details": xp_result}
		if not reconciliation.get("granted_items", []).is_empty(): return {"ok": false, "error": "campaign_reconciliation_item_grants_require_handler"}
		result["campaign_runtime"] = campaign_result["runtime"]
		result["campaign_reconciliation_outcome"] = reconciliation
	return result
