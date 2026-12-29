class_name CampaignCatalog
extends RefCounted

## Fully validated campaign topology with prebuilt per-zone navigation and stable spawn identities.

var _campaign: CampaignDefinitionResource
var _zones: Dictionary = {}
var _nav_grids: Dictionary = {}
var _transitions: Dictionary = {}
var _checkpoints: Dictionary = {}
var _locations: Dictionary = {}
var _encounters: Dictionary = {}
var _spawn_encounters: Dictionary = {}
var _encounter_spawns: Dictionary = {}
var _objectives: Dictionary = {}
var _objective_order: PackedStringArray = []
var _rewards: Dictionary = {}
var _enemies: Dictionary = {}
var _bosses: Dictionary = {}
var _loot_tables: Dictionary = {}
var _recipes: Dictionary = {}

func build_from_registry(registry: ContentRegistry) -> Dictionary:
	_clear()
	if registry == null: return _failure(["campaign_content_registry_missing"])
	var campaign_ids: PackedStringArray = registry.get_ids("campaign")
	if campaign_ids.size() != 1: return _failure(["expected_exactly_one_campaign_manifest:%d" % campaign_ids.size()])
	_campaign = registry.get_definition(campaign_ids[0]) as CampaignDefinitionResource
	if _campaign == null: return _failure(["campaign_manifest_invalid"])
	var issues: PackedStringArray = []
	for namespace_key: String in ["zone", "tr", "chk", "loc", "enc", "obj", "rew", "enemy", "boss", "loot", "recipe"]:
		for content_id: String in registry.get_ids(namespace_key):
			var definition: Resource = registry.get_definition(content_id)
			match namespace_key:
				"zone": _zones[content_id] = definition as ZoneDefinitionResource
				"tr": _transitions[content_id] = definition as ZoneTransitionDefinitionResource
				"chk": _checkpoints[content_id] = definition as CheckpointDefinitionResource
				"loc": _locations[content_id] = definition as LocationTriggerDefinitionResource
				"enc": _encounters[content_id] = definition as EncounterDefinitionResource
				"obj": _objectives[content_id] = definition as ObjectiveDefinitionResource
				"rew": _rewards[content_id] = definition as RewardDefinitionResource
				"enemy": _enemies[content_id] = definition as EnemyDefinitionResource
				"boss": _bosses[content_id] = definition as BossDefinitionResource
				"loot": _loot_tables[content_id] = definition as LootTableDefinitionResource
				"recipe": _recipes[content_id] = definition as CraftingRecipeDefinitionResource
	if _campaign.zone_ids.size() != _zones.size(): issues.append("campaign_zone_count_mismatch")
	var campaign_zone_set: Dictionary = {}
	for zone_id: String in _campaign.zone_ids:
		if campaign_zone_set.has(zone_id): issues.append("campaign_duplicate_zone:%s" % zone_id)
		campaign_zone_set[zone_id] = true
		if not _zones.has(zone_id): issues.append("campaign_zone_missing:%s" % zone_id)
	if not _zones.has(_campaign.starting_zone_id): issues.append("campaign_starting_zone_missing")
	if _campaign.objective_ids.size() != _objectives.size(): issues.append("campaign_objective_count_mismatch")
	for objective_id: String in _campaign.objective_ids:
		if not _objectives.has(objective_id): issues.append("campaign_objective_missing:%s" % objective_id)
	for zone_id: String in _zones:
		var zone: ZoneDefinitionResource = _zones[zone_id] as ZoneDefinitionResource
		if zone == null or zone.navigation == null:
			issues.append("campaign_zone_navigation_missing:%s" % zone_id)
			continue
		var grid: NavGrid2D = NavGrid2D.new()
		var built: Dictionary = grid.build(zone.navigation.bounds_min, zone.navigation.bounds_max, zone.navigation.cell_size, zone.navigation.agent_radius, zone.navigation.max_click_clamp_radius, zone.navigation.obstacles)
		if not bool(built.get("ok", false)):
			issues.append("campaign_zone_navigation_invalid:%s:%s" % [zone_id, str(built.get("error", "unknown"))])
			continue
		_nav_grids[zone_id] = grid
		if not grid.is_world_point_clear(zone.default_entry): issues.append("campaign_zone_default_entry_unwalkable:%s" % zone_id)
		for transition_id: String in zone.transition_ids:
			var transition: ZoneTransitionDefinitionResource = _transitions.get(transition_id) as ZoneTransitionDefinitionResource
			if transition == null: continue
			if transition.source_zone_id != zone_id: issues.append("campaign_transition_source_mismatch:%s" % transition_id)
			if not grid.is_world_point_clear(transition.position): issues.append("campaign_transition_position_unwalkable:%s" % transition_id)
			elif not bool(grid.find_path(zone.default_entry, transition.position).get("ok", false)): issues.append("campaign_transition_unreachable:%s" % transition_id)
			if not _zones.has(transition.destination_zone_id): issues.append("campaign_transition_destination_missing:%s" % transition_id)
			if transition.required_objective_id.is_empty() == false and not _objectives.has(transition.required_objective_id): issues.append("campaign_transition_objective_missing:%s" % transition_id)
			if not zone.connected_zone_ids.has(transition.destination_zone_id): issues.append("campaign_transition_not_connected:%s" % transition_id)
			if _nav_grids.has(transition.destination_zone_id):
				var destination_grid: NavGrid2D = _nav_grids[transition.destination_zone_id]
				if not destination_grid.is_world_point_clear(transition.arrival_point): issues.append("campaign_transition_arrival_unwalkable:%s" % transition_id)
		for checkpoint_id: String in zone.checkpoint_ids:
			var checkpoint: CheckpointDefinitionResource = _checkpoints.get(checkpoint_id) as CheckpointDefinitionResource
			if checkpoint == null: continue
			if checkpoint.zone_id != zone_id: issues.append("campaign_checkpoint_zone_mismatch:%s" % checkpoint_id)
			if not grid.is_world_point_clear(checkpoint.position): issues.append("campaign_checkpoint_unwalkable:%s" % checkpoint_id)
			elif not bool(grid.find_path(zone.default_entry, checkpoint.position).get("ok", false)): issues.append("campaign_checkpoint_unreachable:%s" % checkpoint_id)
		for location_id: String in zone.location_trigger_ids:
			var location: LocationTriggerDefinitionResource = _locations.get(location_id) as LocationTriggerDefinitionResource
			if location == null: continue
			if location.zone_id != zone_id: issues.append("campaign_location_zone_mismatch:%s" % location_id)
			if not grid.is_world_point_clear(location.position): issues.append("campaign_location_unwalkable:%s" % location_id)
			elif not bool(grid.find_path(zone.default_entry, location.position).get("ok", false)): issues.append("campaign_location_unreachable:%s" % location_id)
		for boss_id: String in zone.boss_ids:
			var boss: BossDefinitionResource = _bosses.get(boss_id) as BossDefinitionResource
			if boss == null: continue
			if boss.zone_id != zone_id: issues.append("campaign_boss_zone_mismatch:%s" % boss_id)
			if not grid.is_world_point_clear(boss.spawn_position): issues.append("campaign_boss_spawn_unwalkable:%s" % boss_id)
			elif not bool(grid.find_path(zone.default_entry, boss.spawn_position).get("ok", false)): issues.append("campaign_boss_spawn_unreachable:%s" % boss_id)
			if boss.first_clear_reward_id.is_empty() or not _rewards.has(boss.first_clear_reward_id): issues.append("campaign_boss_reward_missing:%s" % boss_id)
			if boss.echo_altar_location_id.is_empty() or not _locations.has(boss.echo_altar_location_id): issues.append("campaign_boss_echo_location_missing:%s" % boss_id)
			elif not grid.is_world_point_clear((_locations[boss.echo_altar_location_id] as LocationTriggerDefinitionResource).position): issues.append("campaign_boss_echo_altar_unwalkable:%s" % boss_id)
			if boss.echo_loot_table_id.is_empty() or not _loot_tables.has(boss.echo_loot_table_id): issues.append("campaign_boss_echo_loot_missing:%s" % boss_id)
			for attack_id: String in boss.attack_ids:
				var attack: BossAttackDefinitionResource = registry.get_definition(attack_id) as BossAttackDefinitionResource
				if attack == null: issues.append("campaign_boss_attack_missing:%s:%s" % [boss_id, attack_id])
		for encounter_id: String in zone.encounter_ids:
			var encounter: EncounterDefinitionResource = _encounters.get(encounter_id) as EncounterDefinitionResource
			if encounter == null: continue
			if encounter.zone_id != zone_id: issues.append("campaign_encounter_zone_mismatch:%s" % encounter_id)
			if not _enemies.has(encounter.enemy_id): issues.append("campaign_encounter_enemy_missing:%s" % encounter_id)
			var spawn_ids: PackedStringArray = _make_spawn_ids(encounter)
			_encounter_spawns[encounter_id] = spawn_ids
			for spawn_id: String in spawn_ids:
				if _spawn_encounters.has(spawn_id): issues.append("campaign_duplicate_enemy_spawn_id:%s" % spawn_id)
				_spawn_encounters[spawn_id] = encounter_id
	for transition_id: String in _transitions:
		var transition: ZoneTransitionDefinitionResource = _transitions[transition_id]
		if not _zones.has(transition.source_zone_id): issues.append("campaign_transition_source_missing:%s" % transition_id)
		if not _zones.has(transition.destination_zone_id):
			issues.append("campaign_transition_destination_missing:%s" % transition_id)
		elif _nav_grids.has(transition.destination_zone_id):
			var destination_grid: NavGrid2D = _nav_grids[transition.destination_zone_id]
			if not destination_grid.is_world_point_clear(transition.arrival_point): issues.append("campaign_transition_arrival_unwalkable:%s" % transition_id)
			else:
				var destination_zone: ZoneDefinitionResource = _zones[transition.destination_zone_id]
				if not bool(destination_grid.find_path(transition.arrival_point, destination_zone.default_entry).get("ok", false)): issues.append("campaign_transition_arrival_unreachable:%s" % transition_id)
	for checkpoint_id: String in _checkpoints:
		var checkpoint: CheckpointDefinitionResource = _checkpoints[checkpoint_id]
		if not _zones.has(checkpoint.zone_id): issues.append("campaign_checkpoint_zone_missing:%s" % checkpoint_id)
		elif not (_zones[checkpoint.zone_id] as ZoneDefinitionResource).checkpoint_ids.has(checkpoint_id): issues.append("campaign_checkpoint_not_registered:%s" % checkpoint_id)
	for location_id: String in _locations:
		var location: LocationTriggerDefinitionResource = _locations[location_id]
		if not _zones.has(location.zone_id): issues.append("campaign_location_zone_missing:%s" % location_id)
		elif not (_zones[location.zone_id] as ZoneDefinitionResource).location_trigger_ids.has(location_id): issues.append("campaign_location_not_registered:%s" % location_id)
	if not _campaign.starting_checkpoint_id.is_empty():
		if not _checkpoints.has(_campaign.starting_checkpoint_id): issues.append("campaign_starting_checkpoint_missing")
		elif (_checkpoints[_campaign.starting_checkpoint_id] as CheckpointDefinitionResource).zone_id != _campaign.starting_zone_id: issues.append("campaign_starting_checkpoint_wrong_zone")
	if not _campaign.starting_zone_id.is_empty() and _zones.has(_campaign.starting_zone_id):
		var reachable: Dictionary = {_campaign.starting_zone_id: true}
		var queue: Array[String] = [_campaign.starting_zone_id]
		while not queue.is_empty():
			var current: String = queue.pop_front()
			var zone: ZoneDefinitionResource = _zones[current]
			for transition_id: String in zone.transition_ids:
				var transition: ZoneTransitionDefinitionResource = _transitions.get(transition_id) as ZoneTransitionDefinitionResource
				if transition == null or not _zones.has(transition.destination_zone_id) or reachable.has(transition.destination_zone_id): continue
				reachable[transition.destination_zone_id] = true
				queue.append(transition.destination_zone_id)
		for zone_id: String in _campaign.zone_ids:
			if not reachable.has(zone_id): issues.append("campaign_zone_unreachable_from_start:%s" % zone_id)
	var objective_order_result: Dictionary = _build_objective_order()
	if not bool(objective_order_result.get("ok", false)): issues.append_array(objective_order_result.get("issues", PackedStringArray()))
	issues.sort()
	if not issues.is_empty():
		_clear()
		return {"ok": false, "issues": issues}
	return {"ok": true, "catalog": self, "issues": PackedStringArray()}

func get_campaign() -> CampaignDefinitionResource:
	return _campaign.duplicate(true) if _campaign != null else null

func starting_zone_id() -> String:
	return _campaign.starting_zone_id if _campaign != null else ""

func starting_checkpoint_id() -> String:
	return _campaign.starting_checkpoint_id if _campaign != null else ""

func has_zone(zone_id: String) -> bool:
	return _zones.has(zone_id)

func get_all_zone_ids() -> PackedStringArray:
	var ids: Array[String] = []
	for value: Variant in _zones.keys(): ids.append(str(value))
	ids.sort()
	return PackedStringArray(ids)

func get_zone(zone_id: String) -> ZoneDefinitionResource:
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	return zone.duplicate(true) if zone != null else null

func get_nav_grid(zone_id: String) -> NavGrid2D:
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	if zone == null or zone.navigation == null: return null
	var grid: NavGrid2D = NavGrid2D.new()
	var built: Dictionary = grid.build(zone.navigation.bounds_min, zone.navigation.bounds_max, zone.navigation.cell_size, zone.navigation.agent_radius, zone.navigation.max_click_clamp_radius, zone.navigation.obstacles)
	return grid if bool(built.get("ok", false)) else null

func get_transition(transition_id: String) -> ZoneTransitionDefinitionResource:
	var definition: ZoneTransitionDefinitionResource = _transitions.get(transition_id) as ZoneTransitionDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_checkpoint(checkpoint_id: String) -> CheckpointDefinitionResource:
	var definition: CheckpointDefinitionResource = _checkpoints.get(checkpoint_id) as CheckpointDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_location(location_id: String) -> LocationTriggerDefinitionResource:
	var definition: LocationTriggerDefinitionResource = _locations.get(location_id) as LocationTriggerDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_encounter(encounter_id: String) -> EncounterDefinitionResource:
	var definition: EncounterDefinitionResource = _encounters.get(encounter_id) as EncounterDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_objective(objective_id: String) -> ObjectiveDefinitionResource:
	var definition: ObjectiveDefinitionResource = _objectives.get(objective_id) as ObjectiveDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_reward(reward_id: String) -> RewardDefinitionResource:
	var definition: RewardDefinitionResource = _rewards.get(reward_id) as RewardDefinitionResource
	return definition.duplicate(true) if definition != null else null

func get_enemy(enemy_id: String) -> EnemyDefinitionResource:
	var definition: EnemyDefinitionResource = _enemies.get(enemy_id) as EnemyDefinitionResource
	return definition.duplicate(true) if definition != null else null

func transitions_for_zone(zone_id: String) -> Array[ZoneTransitionDefinitionResource]:
	var result: Array[ZoneTransitionDefinitionResource] = []
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	if zone == null: return result
	for transition_id: String in zone.transition_ids:
		var transition: ZoneTransitionDefinitionResource = _transitions.get(transition_id) as ZoneTransitionDefinitionResource
		if transition != null: result.append(transition.duplicate(true))
	return result

func checkpoints_for_zone(zone_id: String) -> Array[CheckpointDefinitionResource]:
	var result: Array[CheckpointDefinitionResource] = []
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	if zone == null: return result
	for checkpoint_id: String in zone.checkpoint_ids:
		var checkpoint: CheckpointDefinitionResource = _checkpoints.get(checkpoint_id) as CheckpointDefinitionResource
		if checkpoint != null: result.append(checkpoint.duplicate(true))
	return result

func locations_for_zone(zone_id: String) -> Array[LocationTriggerDefinitionResource]:
	var result: Array[LocationTriggerDefinitionResource] = []
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	if zone == null: return result
	for location_id: String in zone.location_trigger_ids:
		var location: LocationTriggerDefinitionResource = _locations.get(location_id) as LocationTriggerDefinitionResource
		if location != null: result.append(location.duplicate(true))
	return result

func encounters_for_zone(zone_id: String) -> Array[EncounterDefinitionResource]:
	var result: Array[EncounterDefinitionResource] = []
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	if zone == null: return result
	for encounter_id: String in zone.encounter_ids:
		var encounter: EncounterDefinitionResource = _encounters.get(encounter_id) as EncounterDefinitionResource
		if encounter != null: result.append(encounter.duplicate(true))
	return result

func objective_ids_ordered() -> PackedStringArray:
	return _objective_order.duplicate()

func campaign_objective_ids() -> PackedStringArray:
	return _campaign.objective_ids.duplicate() if _campaign != null else PackedStringArray()

func spawn_ids_for_encounter(encounter_id: String) -> PackedStringArray:
	return (_encounter_spawns.get(encounter_id, PackedStringArray()) as PackedStringArray).duplicate()

func encounter_for_spawn(spawn_id: String) -> String:
	return str(_spawn_encounters.get(spawn_id, ""))

func encounter_ids() -> PackedStringArray:
	var ids: Array[String] = []
	for value: Variant in _encounters.keys(): ids.append(str(value))
	ids.sort()
	return PackedStringArray(ids)

func has_reward(reward_id: String) -> bool:
	return _rewards.has(reward_id)

func get_boss(boss_id: String) -> BossDefinitionResource:
	var boss: BossDefinitionResource = _bosses.get(boss_id) as BossDefinitionResource
	return boss.duplicate(true) if boss != null else null

func bosses_for_zone(zone_id: String) -> Array[BossDefinitionResource]:
	var result: Array[BossDefinitionResource] = []
	var zone: ZoneDefinitionResource = _zones.get(zone_id) as ZoneDefinitionResource
	if zone == null: return result
	for boss_id: String in zone.boss_ids:
		var boss: BossDefinitionResource = _bosses.get(boss_id) as BossDefinitionResource
		if boss != null: result.append(boss.duplicate(true))
	return result

func get_loot_table(loot_id: String) -> LootTableDefinitionResource:
	var loot: LootTableDefinitionResource = _loot_tables.get(loot_id) as LootTableDefinitionResource
	return loot.duplicate(true) if loot != null else null

func get_recipe(recipe_id: String) -> CraftingRecipeDefinitionResource:
	var recipe: CraftingRecipeDefinitionResource = _recipes.get(recipe_id) as CraftingRecipeDefinitionResource
	return recipe.duplicate(true) if recipe != null else null

func replay_seed_u64() -> String:
	return _campaign.replay_seed_u64 if _campaign != null else "0000000000000000"

func _build_objective_order() -> Dictionary:
	var indegree: Dictionary = {}
	var dependents: Dictionary = {}
	for objective_id: String in _objectives:
		var definition: ObjectiveDefinitionResource = _objectives[objective_id]
		indegree[objective_id] = definition.prerequisite_ids.size()
		dependents[objective_id] = []
	for objective_id: String in _objectives:
		var definition: ObjectiveDefinitionResource = _objectives[objective_id]
		for prerequisite: String in definition.prerequisite_ids:
			if not _objectives.has(prerequisite): return {"ok": false, "issues": PackedStringArray(["campaign_objective_prerequisite_missing:%s:%s" % [objective_id, prerequisite]])}
			(dependents[prerequisite] as Array).append(objective_id)
	var ready: Array[String] = []
	for objective_id: String in _objectives:
		if int(indegree[objective_id]) == 0: ready.append(objective_id)
	ready.sort()
	while not ready.is_empty():
		var current: String = ready.pop_front()
		_objective_order.append(current)
		var children: Array = dependents[current]
		children.sort()
		for child_value: Variant in children:
			var child: String = str(child_value)
			indegree[child] = int(indegree[child]) - 1
			if int(indegree[child]) == 0:
				ready.append(child)
				ready.sort()
	if _objective_order.size() != _objectives.size(): return {"ok": false, "issues": PackedStringArray(["campaign_objective_graph_cycle"])}
	return {"ok": true, "issues": PackedStringArray()}

func _make_spawn_ids(encounter: EncounterDefinitionResource) -> PackedStringArray:
	var suffix: String = encounter.content_id.trim_prefix("enc.")
	var result: PackedStringArray = []
	for index: int in range(encounter.spawn_count): result.append("spawn.%s_%02d" % [suffix, index + 1])
	return result

func _failure(values: Array[String]) -> Dictionary:
	values.sort()
	return {"ok": false, "catalog": null, "issues": PackedStringArray(values)}

func _clear() -> void:
	_campaign = null
	_zones.clear()
	_nav_grids.clear()
	_transitions.clear()
	_checkpoints.clear()
	_locations.clear()
	_encounters.clear()
	_spawn_encounters.clear()
	_encounter_spawns.clear()
	_objectives.clear()
	_objective_order.clear()
	_rewards.clear()
	_enemies.clear()
	_bosses.clear()
	_loot_tables.clear()
	_recipes.clear()
