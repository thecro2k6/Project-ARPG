class_name CampaignRuntime
extends RefCounted

## Persistent campaign progression, objective DAG, encounter, transition and checkpoint state.

var catalog: CampaignCatalog
var current_zone_id: String = ""
var active_checkpoint_id: String = ""
var visited_zone_ids: PackedStringArray = []
var active_objective_ids: PackedStringArray = []
var completed_objective_ids: PackedStringArray = []
var cleared_encounter_ids: PackedStringArray = []
var consumed_reward_ids: PackedStringArray = []
var reached_location_ids: PackedStringArray = []
var boss_cleared_ids: PackedStringArray = []

func initialize(campaign_catalog: CampaignCatalog) -> Dictionary:
	if campaign_catalog == null: return {"ok": false, "error": "campaign_catalog_missing"}
	catalog = campaign_catalog
	current_zone_id = catalog.starting_zone_id()
	active_checkpoint_id = catalog.starting_checkpoint_id()
	visited_zone_ids = PackedStringArray([current_zone_id])
	active_objective_ids.clear()
	completed_objective_ids.clear()
	cleared_encounter_ids.clear()
	consumed_reward_ids.clear()
	boss_cleared_ids.clear()
	_activate_ready_objectives()
	var entered: Dictionary = apply_event("zone_entered", current_zone_id)
	return {"ok": bool(entered.get("ok", false)), "outcome": entered}

func restore_from_saved_state(saved: SavedCampaignState, campaign_catalog: CampaignCatalog, paid_enemy_xp_ids: PackedStringArray = []) -> Dictionary:
	if saved == null or campaign_catalog == null: return {"ok": false, "error": "campaign_save_or_catalog_missing"}
	var issues: PackedStringArray = saved.validate()
	for pair: Array in [["visited_zone_ids", saved.visited_zone_ids], ["active_objective_ids", saved.active_objective_ids], ["completed_objective_ids", saved.completed_objective_ids], ["cleared_encounter_ids", saved.cleared_encounter_ids], ["consumed_reward_ids", saved.consumed_reward_ids], ["reached_location_ids", saved.reached_location_ids], ["boss_cleared_ids", saved.boss_cleared_ids]]:
		var sorted_values: PackedStringArray = pair[1].duplicate()
		sorted_values.sort()
		if sorted_values != pair[1]: issues.append("saved_campaign_%s_not_canonical_sorted" % pair[0])
	if not campaign_catalog.has_zone(saved.current_zone_id): issues.append("saved_campaign_current_zone_unknown")
	if not saved.visited_zone_ids.has(saved.current_zone_id): issues.append("saved_campaign_current_zone_not_visited")
	if not saved.active_checkpoint_id.is_empty():
		var checkpoint: CheckpointDefinitionResource = campaign_catalog.get_checkpoint(saved.active_checkpoint_id)
		if checkpoint == null: issues.append("saved_campaign_checkpoint_unknown")
		elif not saved.visited_zone_ids.has(checkpoint.zone_id): issues.append("saved_campaign_checkpoint_zone_not_visited")
	for visited_zone_id: String in saved.visited_zone_ids:
		if not campaign_catalog.has_zone(visited_zone_id): issues.append("saved_campaign_visited_zone_unknown:%s" % visited_zone_id)
	var completed: Dictionary = {}
	for objective_id: String in saved.completed_objective_ids: completed[objective_id] = true
	var active: Dictionary = {}
	for objective_id: String in saved.active_objective_ids: active[objective_id] = true
	for objective_id: String in saved.completed_objective_ids:
		var definition: ObjectiveDefinitionResource = campaign_catalog.get_objective(objective_id)
		if definition == null:
			issues.append("saved_campaign_objective_unknown:%s" % objective_id)
			continue
		for prerequisite: String in definition.prerequisite_ids:
			if not completed.has(prerequisite): issues.append("saved_completed_objective_missing_prerequisite:%s:%s" % [objective_id, prerequisite])
	for objective_id: String in saved.active_objective_ids:
		var definition: ObjectiveDefinitionResource = campaign_catalog.get_objective(objective_id)
		if definition == null:
			issues.append("saved_campaign_objective_unknown:%s" % objective_id)
			continue
		for prerequisite: String in definition.prerequisite_ids:
			if not completed.has(prerequisite): issues.append("saved_active_objective_missing_prerequisite:%s:%s" % [objective_id, prerequisite])
	for encounter_id: String in saved.cleared_encounter_ids:
		if campaign_catalog.get_encounter(encounter_id) == null: issues.append("saved_campaign_encounter_unknown:%s" % encounter_id)
	for reward_id: String in saved.consumed_reward_ids:
		if not campaign_catalog.has_reward(reward_id): issues.append("saved_campaign_reward_unknown:%s" % reward_id)
	for location_id: String in saved.reached_location_ids:
		if campaign_catalog.get_location(location_id) == null: issues.append("saved_campaign_location_unknown:%s" % location_id)
	for boss_id: String in saved.boss_cleared_ids:
		var boss: BossDefinitionResource = campaign_catalog.get_boss(boss_id)
		if boss == null: issues.append("saved_campaign_boss_unknown:%s" % boss_id)
		elif not saved.visited_zone_ids.has(boss.zone_id): issues.append("saved_campaign_boss_zone_not_visited:%s" % boss_id)
	issues.sort()
	if not issues.is_empty(): return {"ok": false, "error": "saved_campaign_inconsistent", "issues": issues}
	catalog = campaign_catalog
	current_zone_id = saved.current_zone_id
	active_checkpoint_id = saved.active_checkpoint_id
	visited_zone_ids = _sorted_ids(saved.visited_zone_ids)
	active_objective_ids = _sorted_ids(saved.active_objective_ids)
	completed_objective_ids = _sorted_ids(saved.completed_objective_ids)
	cleared_encounter_ids = _sorted_ids(saved.cleared_encounter_ids)
	consumed_reward_ids = _sorted_ids(saved.consumed_reward_ids)
	reached_location_ids = _sorted_ids(saved.reached_location_ids)
	boss_cleared_ids = _sorted_ids(saved.boss_cleared_ids)
	_activate_ready_objectives()
	var reconciliation: Dictionary = reconcile_paid_enemy_xp(paid_enemy_xp_ids)
	return {"ok": true, "runtime": self, "reconciliation_outcome": reconciliation}

func validate() -> PackedStringArray:
	var issues: PackedStringArray = []
	if catalog == null: return PackedStringArray(["campaign_catalog_missing"])
	if not catalog.has_zone(current_zone_id): issues.append("campaign_current_zone_unknown")
	if not visited_zone_ids.has(current_zone_id): issues.append("campaign_current_zone_not_visited")
	for zone_id: String in visited_zone_ids:
		if not catalog.has_zone(zone_id): issues.append("campaign_visited_zone_unknown:%s" % zone_id)
	if not active_checkpoint_id.is_empty():
		var checkpoint: CheckpointDefinitionResource = catalog.get_checkpoint(active_checkpoint_id)
		if checkpoint == null: issues.append("campaign_active_checkpoint_unknown")
		elif not visited_zone_ids.has(checkpoint.zone_id): issues.append("campaign_checkpoint_zone_not_visited")
	var completed: Dictionary = {}
	for objective_id: String in completed_objective_ids: completed[objective_id] = true
	var active: Dictionary = {}
	for objective_id: String in active_objective_ids: active[objective_id] = true
	for objective_id: String in completed_objective_ids:
		var definition: ObjectiveDefinitionResource = catalog.get_objective(objective_id)
		if definition == null: issues.append("campaign_completed_objective_unknown:%s" % objective_id)
		else:
			for prerequisite: String in definition.prerequisite_ids:
				if not completed.has(prerequisite): issues.append("campaign_completed_objective_prerequisite_missing:%s:%s" % [objective_id, prerequisite])
	for objective_id: String in active_objective_ids:
		var definition: ObjectiveDefinitionResource = catalog.get_objective(objective_id)
		if definition == null: issues.append("campaign_active_objective_unknown:%s" % objective_id)
		else:
			for prerequisite: String in definition.prerequisite_ids:
				if not completed.has(prerequisite): issues.append("campaign_active_objective_prerequisite_missing:%s:%s" % [objective_id, prerequisite])
	for encounter_id: String in cleared_encounter_ids:
		if catalog.get_encounter(encounter_id) == null: issues.append("campaign_cleared_encounter_unknown:%s" % encounter_id)
	for reward_id: String in consumed_reward_ids:
		if not catalog.has_reward(reward_id): issues.append("campaign_consumed_reward_unknown:%s" % reward_id)
	for location_id: String in reached_location_ids:
		if catalog.get_location(location_id) == null: issues.append("campaign_reached_location_unknown:%s" % location_id)
	for boss_id: String in boss_cleared_ids:
		if catalog.get_boss(boss_id) == null: issues.append("campaign_cleared_boss_unknown:%s" % boss_id)
	var canonical: SavedCampaignState = to_saved_state()
	if canonical.visited_zone_ids != visited_zone_ids: issues.append("campaign_visited_zones_not_canonical_sorted")
	if canonical.active_objective_ids != active_objective_ids: issues.append("campaign_active_objectives_not_canonical_sorted")
	if canonical.completed_objective_ids != completed_objective_ids: issues.append("campaign_completed_objectives_not_canonical_sorted")
	if canonical.cleared_encounter_ids != cleared_encounter_ids: issues.append("campaign_cleared_encounters_not_canonical_sorted")
	if canonical.consumed_reward_ids != consumed_reward_ids: issues.append("campaign_consumed_rewards_not_canonical_sorted")
	if canonical.reached_location_ids != reached_location_ids: issues.append("campaign_reached_locations_not_canonical_sorted")
	if canonical.boss_cleared_ids != boss_cleared_ids: issues.append("campaign_boss_clears_not_canonical_sorted")
	issues.sort()
	return issues

func objective_status(objective_id: String) -> String:
	if completed_objective_ids.has(objective_id): return "completed"
	if active_objective_ids.has(objective_id): return "active"
	return "not_started"

func is_transition_unlocked(transition: ZoneTransitionDefinitionResource) -> bool:
	return transition != null and (transition.required_objective_id.is_empty() or completed_objective_ids.has(transition.required_objective_id))

func encounter_status(encounter_id: String, living_spawns_in_world: int, paid_enemy_xp_ids: PackedStringArray) -> String:
	if cleared_encounter_ids.has(encounter_id): return "permanently_cleared"
	var encounter: EncounterDefinitionResource = catalog.get_encounter(encounter_id) if catalog != null else null
	if encounter == null: return "not_activated"
	var all_paid: bool = true
	for spawn_id: String in catalog.spawn_ids_for_encounter(encounter_id):
		if not paid_enemy_xp_ids.has(spawn_id): all_paid = false
	if all_paid: return "completed"
	return "active" if living_spawns_in_world > 0 else "not_activated"

func activate_checkpoint(checkpoint_id: String, player_position: Vector2) -> Dictionary:
	if catalog == null: return {"ok": false, "error": "campaign_catalog_missing"}
	var checkpoint: CheckpointDefinitionResource = catalog.get_checkpoint(checkpoint_id)
	if checkpoint == null: return {"ok": false, "error": "unknown_checkpoint"}
	if checkpoint.zone_id != current_zone_id: return {"ok": false, "error": "checkpoint_wrong_zone"}
	if not player_position.is_finite() or player_position.distance_to(checkpoint.position) > checkpoint.interact_radius:
		return {"ok": false, "error": "checkpoint_out_of_range"}
	active_checkpoint_id = checkpoint_id
	var outcome: Dictionary = apply_event("checkpoint_activated", checkpoint_id)
	return {"ok": true, "checkpoint_id": checkpoint_id, "outcome": outcome}

func try_use_transition(transition_id: String, player_position: Vector2) -> Dictionary:
	if catalog == null: return {"ok": false, "error": "campaign_catalog_missing"}
	var zone: ZoneDefinitionResource = catalog.get_zone(current_zone_id)
	if zone == null or not zone.transition_ids.has(transition_id): return {"ok": false, "error": "unknown_transition_in_current_zone"}
	var transition: ZoneTransitionDefinitionResource = catalog.get_transition(transition_id)
	if transition == null: return {"ok": false, "error": "unknown_transition"}
	if not player_position.is_finite() or player_position.distance_to(transition.position) > transition.interact_radius:
		return {"ok": false, "error": "transition_out_of_range", "display_name": transition.display_name}
	if not is_transition_unlocked(transition):
		return {"ok": false, "error": "transition_locked", "required_objective_id": transition.required_objective_id}
	if catalog.get_zone(transition.destination_zone_id) == null: return {"ok": false, "error": "transition_destination_missing"}
	current_zone_id = transition.destination_zone_id
	if not visited_zone_ids.has(current_zone_id):
		visited_zone_ids.append(current_zone_id)
		visited_zone_ids.sort()
	var outcome: Dictionary = apply_event("zone_entered", current_zone_id)
	return {"ok": true, "transition": transition, "destination_zone_id": current_zone_id, "arrival_point": transition.arrival_point, "outcome": outcome}

func compute_death_recovery() -> Dictionary:
	if catalog == null: return {"ok": false, "error": "campaign_catalog_missing"}
	if not active_checkpoint_id.is_empty():
		var checkpoint: CheckpointDefinitionResource = catalog.get_checkpoint(active_checkpoint_id)
		if checkpoint != null:
			return {"ok": true, "zone_id": checkpoint.zone_id, "checkpoint_id": checkpoint.content_id, "position": checkpoint.position}
	var starting_zone: ZoneDefinitionResource = catalog.get_zone(catalog.starting_zone_id())
	if starting_zone == null: return {"ok": false, "error": "starting_zone_missing"}
	return {"ok": true, "zone_id": starting_zone.content_id, "checkpoint_id": "", "position": starting_zone.default_entry}

func apply_event(event_type: String, target_id: String, paid_enemy_xp_ids: PackedStringArray = []) -> Dictionary:
	if catalog == null: return _empty_outcome(false, "campaign_catalog_missing")
	var events: Array[Dictionary] = [{"type": event_type, "target": target_id}]
	if event_type == "zone_entered" and catalog.get_zone(target_id) == null: return _empty_outcome(false, "unknown_zone")
	if event_type == "encounter_cleared":
		var encounter_to_clear: EncounterDefinitionResource = catalog.get_encounter(target_id)
		if encounter_to_clear == null: return _empty_outcome(false, "unknown_encounter")
		if not cleared_encounter_ids.has(target_id):
			for required_spawn_id: String in catalog.spawn_ids_for_encounter(target_id):
				if not paid_enemy_xp_ids.has(required_spawn_id): return _empty_outcome(false, "encounter_spawns_not_all_paid")
	if event_type == "boss_defeated":
		var boss: BossDefinitionResource = catalog.get_boss(target_id)
		if boss == null: return _empty_outcome(false, "unknown_boss")
		if boss.zone_id != current_zone_id: return _empty_outcome(false, "boss_wrong_zone")
		if boss_cleared_ids.has(target_id): return _empty_outcome(true, "already_cleared")
	elif event_type == "enemy_spawn_defeated":
		var encounter_id: String = catalog.encounter_for_spawn(target_id)
		if encounter_id.is_empty(): return _empty_outcome(false, "unknown_enemy_spawn")
		if not paid_enemy_xp_ids.has(target_id): return _empty_outcome(false, "enemy_spawn_xp_not_paid")
		var all_paid: bool = true
		for spawn_id: String in catalog.spawn_ids_for_encounter(encounter_id):
			if not paid_enemy_xp_ids.has(spawn_id): all_paid = false
		if all_paid and not cleared_encounter_ids.has(encounter_id): events.append({"type": "encounter_cleared", "target": encounter_id})
	elif event_type == "checkpoint_activated":
		var checkpoint: CheckpointDefinitionResource = catalog.get_checkpoint(target_id)
		if checkpoint == null: return _empty_outcome(false, "unknown_checkpoint")
		if checkpoint.zone_id != current_zone_id: return _empty_outcome(false, "checkpoint_wrong_zone")
	elif event_type == "location_reached":
		var location: LocationTriggerDefinitionResource = catalog.get_location(target_id)
		if location == null: return _empty_outcome(false, "unknown_location")
		if location.zone_id != current_zone_id: return _empty_outcome(false, "location_wrong_zone")
	elif event_type not in ["zone_entered", "encounter_cleared", "enemy_spawn_defeated", "checkpoint_activated", "location_reached", "item_acquired", "boss_defeated"]:
		return _empty_outcome(false, "unknown_campaign_event")
	var outcome: Dictionary = _empty_outcome(true, "")
	for event: Dictionary in events:
		var current_type: String = event["type"]
		var current_target: String = event["target"]
		if current_type == "zone_entered":
			current_zone_id = current_target
			if not visited_zone_ids.has(current_target):
				visited_zone_ids.append(current_target)
				visited_zone_ids.sort()
		if current_type == "location_reached" and not reached_location_ids.has(current_target):
			reached_location_ids.append(current_target)
			reached_location_ids.sort()
		if current_type == "boss_defeated" and not boss_cleared_ids.has(current_target):
			boss_cleared_ids.append(current_target)
			boss_cleared_ids.sort()
			var boss_definition: BossDefinitionResource = catalog.get_boss(current_target)
			if boss_definition != null: _claim_reward(boss_definition.first_clear_reward_id, outcome)
		if current_type == "encounter_cleared":
			if not cleared_encounter_ids.has(current_target):
				cleared_encounter_ids.append(current_target)
				cleared_encounter_ids.sort()
				var encounter: EncounterDefinitionResource = catalog.get_encounter(current_target)
				if encounter != null and not encounter.reward_id.is_empty(): _claim_reward(encounter.reward_id, outcome)
		var repeat: bool = true
		var guard: int = 0
		while repeat and guard < 64:
			guard += 1
			repeat = false
			_append_unique(outcome["newly_activated_objectives"], _activate_ready_objectives())
			var active_snapshot: PackedStringArray = active_objective_ids.duplicate()
			for objective_id: String in active_snapshot:
				var objective: ObjectiveDefinitionResource = catalog.get_objective(objective_id)
				if objective == null or not _requirement_satisfied(objective, current_type, current_target): continue
				active_objective_ids.remove_at(active_objective_ids.find(objective_id))
				if not completed_objective_ids.has(objective_id):
					completed_objective_ids.append(objective_id)
					completed_objective_ids.sort()
					outcome["completed_objectives"].append(objective_id)
					if not objective.reward_id.is_empty(): _claim_reward(objective.reward_id, outcome)
					repeat = true
			if current_type == "zone_entered" and repeat: continue
			repeat = false
	return outcome

func reconcile_paid_enemy_xp(paid_enemy_xp_ids: PackedStringArray) -> Dictionary:
	var combined: Dictionary = _empty_outcome(true, "")
	if catalog == null: return _empty_outcome(false, "campaign_catalog_missing")
	for encounter_id: String in catalog.encounter_ids():
		if cleared_encounter_ids.has(encounter_id): continue
		var spawn_ids: PackedStringArray = catalog.spawn_ids_for_encounter(encounter_id)
		if spawn_ids.is_empty(): continue
		var all_paid: bool = true
		for spawn_id: String in spawn_ids:
			if not paid_enemy_xp_ids.has(spawn_id): all_paid = false
		if all_paid:
			var result: Dictionary = apply_event("encounter_cleared", encounter_id, paid_enemy_xp_ids)
			_merge_outcome(combined, result)
	return combined

func to_saved_state() -> SavedCampaignState:
	var saved: SavedCampaignState = SavedCampaignState.new()
	saved.current_zone_id = current_zone_id
	saved.active_checkpoint_id = active_checkpoint_id
	saved.visited_zone_ids = _sorted_ids(visited_zone_ids)
	saved.active_objective_ids = _sorted_ids(active_objective_ids)
	saved.completed_objective_ids = _sorted_ids(completed_objective_ids)
	saved.cleared_encounter_ids = _sorted_ids(cleared_encounter_ids)
	saved.consumed_reward_ids = _sorted_ids(consumed_reward_ids)
	saved.reached_location_ids = _sorted_ids(reached_location_ids)
	saved.boss_cleared_ids = _sorted_ids(boss_cleared_ids)
	return saved

func active_objectives() -> Array[ObjectiveDefinitionResource]:
	var result: Array[ObjectiveDefinitionResource] = []
	for objective_id: String in catalog.campaign_objective_ids():
		if not active_objective_ids.has(objective_id): continue
		var definition: ObjectiveDefinitionResource = catalog.get_objective(objective_id)
		if definition != null: result.append(definition)
	return result

func transitions_for_current_zone() -> Array[ZoneTransitionDefinitionResource]:
	return catalog.transitions_for_zone(current_zone_id) if catalog != null else []

func checkpoints_for_current_zone() -> Array[CheckpointDefinitionResource]:
	return catalog.checkpoints_for_zone(current_zone_id) if catalog != null else []

func locations_for_current_zone() -> Array[LocationTriggerDefinitionResource]:
	return catalog.locations_for_zone(current_zone_id) if catalog != null else []

func is_boss_cleared(boss_id: String) -> bool:
	return boss_cleared_ids.has(boss_id)

func encounters_for_current_zone() -> Array[EncounterDefinitionResource]:
	return catalog.encounters_for_zone(current_zone_id) if catalog != null else []

func _activate_ready_objectives() -> PackedStringArray:
	var newly_activated: PackedStringArray = []
	for objective_id: String in catalog.objective_ids_ordered():
		if active_objective_ids.has(objective_id) or completed_objective_ids.has(objective_id): continue
		var definition: ObjectiveDefinitionResource = catalog.get_objective(objective_id)
		if definition == null: continue
		var prerequisites_met: bool = true
		for prerequisite: String in definition.prerequisite_ids:
			if not completed_objective_ids.has(prerequisite): prerequisites_met = false
		if prerequisites_met:
			active_objective_ids.append(objective_id)
			active_objective_ids.sort()
			newly_activated.append(objective_id)
	return newly_activated

func _requirement_satisfied(objective: ObjectiveDefinitionResource, event_type: String, target_id: String) -> bool:
	match objective.requirement_kind:
		"encounter_cleared": return event_type == "encounter_cleared" and objective.target_id == target_id
		"enemy_spawn_defeated": return event_type == "enemy_spawn_defeated" and objective.target_id == target_id
		"checkpoint_activated": return event_type == "checkpoint_activated" and objective.target_id == target_id
		"zone_reached": return event_type == "zone_entered" and objective.target_id == target_id
		"location_reached": return event_type == "location_reached" and objective.target_id == target_id
		"item_acquired": return event_type == "item_acquired" and objective.target_id == target_id
		"boss_defeated": return event_type == "boss_defeated" and objective.target_id == target_id
	return false

func _claim_reward(reward_id: String, outcome: Dictionary) -> void:
	if consumed_reward_ids.has(reward_id): return
	var reward: RewardDefinitionResource = catalog.get_reward(reward_id)
	if reward == null: return
	consumed_reward_ids.append(reward_id)
	consumed_reward_ids.sort()
	outcome["claimed_rewards"].append(reward_id)
	outcome["granted_xp"] = int(outcome["granted_xp"]) + reward.experience
	for index: int in range(reward.item_ids.size()):
		outcome["granted_items"].append({"item_id": reward.item_ids[index], "quantity": reward.item_quantities[index]})

func _empty_outcome(ok: bool, error: String) -> Dictionary:
	return {"ok": ok, "error": error, "newly_activated_objectives": PackedStringArray(), "completed_objectives": PackedStringArray(), "claimed_rewards": PackedStringArray(), "granted_xp": 0, "granted_items": []}

func _append_unique(target: PackedStringArray, values: PackedStringArray) -> void:
	for value: String in values:
		if not target.has(value): target.append(value)
	target.sort()

func _merge_outcome(target: Dictionary, source: Dictionary) -> void:
	_append_unique(target["newly_activated_objectives"], source["newly_activated_objectives"])
	_append_unique(target["completed_objectives"], source["completed_objectives"])
	_append_unique(target["claimed_rewards"], source["claimed_rewards"])
	target["granted_xp"] = int(target["granted_xp"]) + int(source["granted_xp"])
	target["granted_items"].append_array(source["granted_items"])

static func _sorted_ids(values: PackedStringArray) -> PackedStringArray:
	var result: PackedStringArray = values.duplicate()
	result.sort()
	return result
