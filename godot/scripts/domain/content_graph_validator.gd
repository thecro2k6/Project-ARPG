class_name ContentGraphValidator
extends RefCounted

## Cross-catalog validation for the authored gameplay graph. All IDs remain stable strings.

static func validate(items: Array[Resource], modifiers: Array[Resource], skills: Array[Resource], passives: Array[Resource], enemies: Array[Resource], zones: Array[Resource], encounters: Array[Resource], objectives: Array[Resource], rewards: Array[Resource], campaigns: Array[Resource], loot_tables: Array[Resource], recipes: Array[Resource], bosses: Array[Resource] = [], boss_attacks: Array[Resource] = [], transitions: Array[Resource] = [], checkpoints: Array[Resource] = [], location_triggers: Array[Resource] = []) -> PackedStringArray:
	var issues: Array[String] = []
	var maps: Dictionary = {}
	var groups: Dictionary = {
		"item": items, "mod": modifiers, "skill": skills, "passive": passives,
		"enemy": enemies, "zone": zones, "enc": encounters, "obj": objectives,
		"rew": rewards, "campaign": campaigns, "loot": loot_tables, "recipe": recipes,
		"boss": bosses, "boss_attack": boss_attacks, "tr": transitions, "chk": checkpoints, "loc": location_triggers,
	}
	var expected_types: Dictionary = {
		"item": ItemDefinitionResource, "mod": ModifierDefinition, "skill": SkillDefinitionResource,
		"passive": PassiveDefinitionResource, "enemy": EnemyDefinitionResource, "zone": ZoneDefinitionResource,
		"enc": EncounterDefinitionResource, "obj": ObjectiveDefinitionResource, "rew": RewardDefinitionResource,
		"campaign": CampaignDefinitionResource, "loot": LootTableDefinitionResource, "recipe": CraftingRecipeDefinitionResource,
		"boss": BossDefinitionResource, "boss_attack": BossAttackDefinitionResource,
		"tr": ZoneTransitionDefinitionResource, "chk": CheckpointDefinitionResource, "loc": LocationTriggerDefinitionResource,
	}
	for namespace_key: String in groups.keys():
		var id_map: Dictionary = {}
		var definitions: Array = groups[namespace_key]
		for index: int in range(definitions.size()):
			var resource: Variant = definitions[index]
			if resource == null or not resource is ContentDefinition or not is_instance_of(resource, expected_types[namespace_key]):
				issues.append("%s_definition_%d_invalid_type" % [namespace_key, index])
				continue
			var definition: ContentDefinition = resource as ContentDefinition
			for issue: String in definition.validate(): issues.append(issue)
			if not bool(ContentId.parse_for_namespace(definition.content_id, namespace_key).get("ok", false)):
				issues.append("%s_definition_namespace_mismatch:%s" % [namespace_key, definition.content_id])
			if id_map.has(definition.content_id): issues.append("duplicate_%s_id:%s" % [namespace_key, definition.content_id])
			id_map[definition.content_id] = definition
		maps[namespace_key] = id_map

	for item_resource: Resource in items:
		if not item_resource is ItemDefinitionResource: continue
		var item: ItemDefinitionResource = item_resource as ItemDefinitionResource
		for modifier_id: String in item.allowed_modifier_ids:
			if not maps["mod"].has(modifier_id): issues.append("item_references_missing_modifier:%s:%s" % [item.content_id, modifier_id])
			elif not (maps["mod"][modifier_id] as ModifierDefinition).allowed_categories.has(item.category_key()): issues.append("item_modifier_category_incompatible:%s:%s" % [item.content_id, modifier_id])

	for enemy_resource: Resource in enemies:
		if not enemy_resource is EnemyDefinitionResource: continue
		var enemy: EnemyDefinitionResource = enemy_resource as EnemyDefinitionResource
		if not enemy.loot_table_id.is_empty() and not maps["loot"].has(enemy.loot_table_id): issues.append("enemy_references_missing_loot_table:%s:%s" % [enemy.content_id, enemy.loot_table_id])
		for skill_id: String in enemy.skill_ids:
			if not maps["skill"].has(skill_id): issues.append("enemy_references_missing_skill:%s:%s" % [enemy.content_id, skill_id])

	for boss_resource: Resource in bosses:
		if not boss_resource is BossDefinitionResource: continue
		var boss: BossDefinitionResource = boss_resource as BossDefinitionResource
		for attack_id: String in boss.attack_ids:
			if not maps["boss_attack"].has(attack_id): issues.append("boss_references_missing_attack:%s:%s" % [boss.content_id, attack_id])
		if not boss.zone_id.is_empty():
			if not maps["zone"].has(boss.zone_id): issues.append("boss_references_missing_zone:%s:%s" % [boss.content_id, boss.zone_id])
			elif not (maps["zone"][boss.zone_id] as ZoneDefinitionResource).boss_ids.has(boss.content_id): issues.append("boss_not_registered_in_zone:%s" % boss.content_id)
			var phase_coverage: Dictionary = {"phase_one": false, "phase_two": false, "phase_three": false}
			for attack_id: String in boss.attack_ids:
				var attack: BossAttackDefinitionResource = maps["boss_attack"].get(attack_id) as BossAttackDefinitionResource
				if attack == null: continue
				for phase: String in attack.phases: phase_coverage[phase] = true
			for phase: String in phase_coverage:
				if not phase_coverage[phase]: issues.append("boss_phase_without_attack:%s:%s" % [boss.content_id, phase])
		if not boss.first_clear_reward_id.is_empty() and not maps["rew"].has(boss.first_clear_reward_id): issues.append("boss_references_missing_first_clear_reward:%s:%s" % [boss.content_id, boss.first_clear_reward_id])
		if not boss.echo_altar_location_id.is_empty() and not maps["loc"].has(boss.echo_altar_location_id): issues.append("boss_references_missing_echo_altar:%s:%s" % [boss.content_id, boss.echo_altar_location_id])
		if not boss.echo_loot_table_id.is_empty() and not maps["loot"].has(boss.echo_loot_table_id): issues.append("boss_references_missing_echo_loot:%s:%s" % [boss.content_id, boss.echo_loot_table_id])

	for transition_resource: Resource in transitions:
		if not transition_resource is ZoneTransitionDefinitionResource: continue
		var transition: ZoneTransitionDefinitionResource = transition_resource as ZoneTransitionDefinitionResource
		if not maps["zone"].has(transition.source_zone_id):
			issues.append("transition_references_missing_source_zone:%s:%s" % [transition.content_id, transition.source_zone_id])
		else:
			var source_zone: ZoneDefinitionResource = maps["zone"][transition.source_zone_id] as ZoneDefinitionResource
			if not source_zone.transition_ids.has(transition.content_id): issues.append("transition_not_registered_in_source_zone:%s" % transition.content_id)
			if not source_zone.connected_zone_ids.has(transition.destination_zone_id): issues.append("transition_destination_not_connected:%s:%s" % [transition.content_id, transition.destination_zone_id])
		if not maps["zone"].has(transition.destination_zone_id): issues.append("transition_references_missing_destination_zone:%s:%s" % [transition.content_id, transition.destination_zone_id])
		if not transition.required_objective_id.is_empty() and not maps["obj"].has(transition.required_objective_id): issues.append("transition_references_missing_objective:%s:%s" % [transition.content_id, transition.required_objective_id])

	for checkpoint_resource: Resource in checkpoints:
		if not checkpoint_resource is CheckpointDefinitionResource: continue
		var checkpoint: CheckpointDefinitionResource = checkpoint_resource as CheckpointDefinitionResource
		if not maps["zone"].has(checkpoint.zone_id): issues.append("checkpoint_references_missing_zone:%s:%s" % [checkpoint.content_id, checkpoint.zone_id])
		elif not (maps["zone"][checkpoint.zone_id] as ZoneDefinitionResource).checkpoint_ids.has(checkpoint.content_id): issues.append("checkpoint_not_registered_in_zone:%s" % checkpoint.content_id)

	for location_resource: Resource in location_triggers:
		if not location_resource is LocationTriggerDefinitionResource: continue
		var location: LocationTriggerDefinitionResource = location_resource as LocationTriggerDefinitionResource
		if not maps["zone"].has(location.zone_id): issues.append("location_trigger_references_missing_zone:%s:%s" % [location.content_id, location.zone_id])
		elif not (maps["zone"][location.zone_id] as ZoneDefinitionResource).location_trigger_ids.has(location.content_id): issues.append("location_trigger_not_registered_in_zone:%s" % location.content_id)

	for zone_resource: Resource in zones:
		if not zone_resource is ZoneDefinitionResource: continue
		var zone: ZoneDefinitionResource = zone_resource as ZoneDefinitionResource
		for pair: Array in [["zone", zone.connected_zone_ids], ["enemy", zone.enemy_ids], ["boss", zone.boss_ids], ["enc", zone.encounter_ids], ["obj", zone.objective_ids], ["tr", zone.transition_ids], ["chk", zone.checkpoint_ids], ["loc", zone.location_trigger_ids]]:
			for reference_id: String in pair[1]:
				if not maps[pair[0]].has(reference_id): issues.append("zone_references_missing_%s:%s:%s" % [pair[0], zone.content_id, reference_id])

	for encounter_resource: Resource in encounters:
		if not encounter_resource is EncounterDefinitionResource: continue
		var encounter: EncounterDefinitionResource = encounter_resource as EncounterDefinitionResource
		if not maps["zone"].has(encounter.zone_id):
			issues.append("encounter_references_missing_zone:%s:%s" % [encounter.content_id, encounter.zone_id])
		elif not (maps["zone"][encounter.zone_id] as ZoneDefinitionResource).encounter_ids.has(encounter.content_id):
			issues.append("encounter_not_registered_in_zone:%s:%s" % [encounter.content_id, encounter.zone_id])
		if not maps["enemy"].has(encounter.enemy_id): issues.append("encounter_references_missing_enemy:%s:%s" % [encounter.content_id, encounter.enemy_id])
		if not encounter.reward_id.is_empty() and not maps["rew"].has(encounter.reward_id): issues.append("encounter_references_missing_reward:%s:%s" % [encounter.content_id, encounter.reward_id])

	for objective_resource: Resource in objectives:
		if not objective_resource is ObjectiveDefinitionResource: continue
		var objective: ObjectiveDefinitionResource = objective_resource as ObjectiveDefinitionResource
		var target_namespace_key: String = {"encounter_cleared": "enc", "enemy_spawn_defeated": "spawn", "checkpoint_activated": "chk", "item_acquired": "item", "zone_reached": "zone", "boss_defeated": "boss", "location_reached": "loc"}.get(objective.requirement_kind, "")
		if target_namespace_key == "spawn":
			var spawn_found: bool = false
			for encounter_resource: Resource in encounters:
				if not encounter_resource is EncounterDefinitionResource: continue
				var encounter: EncounterDefinitionResource = encounter_resource as EncounterDefinitionResource
				var spawn_prefix: String = "spawn." + encounter.content_id.trim_prefix("enc.") + "_"
				for spawn_index: int in range(encounter.spawn_count):
					if objective.target_id == "%s%02d" % [spawn_prefix, spawn_index + 1]: spawn_found = true
			if not spawn_found: issues.append("objective_references_missing_target:%s:%s" % [objective.content_id, objective.target_id])
		elif target_namespace_key.is_empty() or not maps.has(target_namespace_key) or not maps[target_namespace_key].has(objective.target_id): issues.append("objective_references_missing_target:%s:%s" % [objective.content_id, objective.target_id])
		if not objective.reward_id.is_empty() and not maps["rew"].has(objective.reward_id): issues.append("objective_references_missing_reward:%s:%s" % [objective.content_id, objective.reward_id])
		for prerequisite: String in objective.prerequisite_ids:
			if not maps["obj"].has(prerequisite): issues.append("objective_references_missing_prerequisite:%s:%s" % [objective.content_id, prerequisite])

	for reward_resource: Resource in rewards:
		if not reward_resource is RewardDefinitionResource: continue
		var reward: RewardDefinitionResource = reward_resource as RewardDefinitionResource
		for item_id: String in reward.item_ids:
			if not maps["item"].has(item_id): issues.append("reward_references_missing_item:%s:%s" % [reward.content_id, item_id])

	for campaign_resource: Resource in campaigns:
		if not campaign_resource is CampaignDefinitionResource: continue
		var campaign: CampaignDefinitionResource = campaign_resource as CampaignDefinitionResource
		if not maps["zone"].has(campaign.starting_zone_id): issues.append("campaign_references_missing_starting_zone:%s" % campaign.content_id)
		if not campaign.starting_checkpoint_id.is_empty() and not campaign.starting_zone_id.is_empty() and maps["zone"].has(campaign.starting_zone_id):
			if not (maps["zone"][campaign.starting_zone_id] as ZoneDefinitionResource).checkpoint_ids.has(campaign.starting_checkpoint_id): issues.append("campaign_starting_checkpoint_not_in_start_zone:%s" % campaign.content_id)
		for zone_id: String in campaign.zone_ids:
			if not maps["zone"].has(zone_id): issues.append("campaign_references_missing_zone:%s:%s" % [campaign.content_id, zone_id])
		for objective_id: String in campaign.objective_ids:
			if not maps["obj"].has(objective_id): issues.append("campaign_references_missing_objective:%s:%s" % [campaign.content_id, objective_id])

	for loot_resource: Resource in loot_tables:
		if not loot_resource is LootTableDefinitionResource: continue
		var loot: LootTableDefinitionResource = loot_resource as LootTableDefinitionResource
		for item_id: String in loot.item_ids:
			if not maps["item"].has(item_id): issues.append("loot_references_missing_item:%s:%s" % [loot.content_id, item_id])

	for recipe_resource: Resource in recipes:
		if not recipe_resource is CraftingRecipeDefinitionResource: continue
		var recipe: CraftingRecipeDefinitionResource = recipe_resource as CraftingRecipeDefinitionResource
		if not maps["item"].has(recipe.material_item_id): issues.append("recipe_references_missing_material:%s:%s" % [recipe.content_id, recipe.material_item_id])
		else:
			var material: ItemDefinitionResource = maps["item"][recipe.material_item_id] as ItemDefinitionResource
			if material.category != ItemDefinitionResource.Category.SUPPLY: issues.append("recipe_material_not_supply:%s" % recipe.content_id)
		for category: String in recipe.allowed_categories:
			var has_affix: bool = false
			for modifier_resource: Resource in modifiers:
				if modifier_resource is ModifierDefinition and (modifier_resource as ModifierDefinition).allowed_categories.has(category): has_affix = true
			if not has_affix: issues.append("recipe_category_has_no_eligible_affix:%s:%s" % [recipe.content_id, category])

	_validate_acyclic_objectives(objectives, maps.get("obj", {}), issues)
	_validate_acyclic_passives(passives, maps.get("passive", {}), issues)
	issues.sort()
	return PackedStringArray(issues)

static func _validate_acyclic_objectives(definitions: Array[Resource], by_id: Dictionary, issues: Array[String]) -> void:
	var visiting: Dictionary = {}
	var visited: Dictionary = {}
	for resource: Resource in definitions:
		if resource is ObjectiveDefinitionResource:
			_visit_objective(resource as ObjectiveDefinitionResource, by_id, visiting, visited, issues)

static func _visit_objective(definition: ObjectiveDefinitionResource, by_id: Dictionary, visiting: Dictionary, visited: Dictionary, issues: Array[String]) -> void:
	if visited.has(definition.content_id): return
	if visiting.has(definition.content_id):
		issues.append("objective_dependency_cycle:%s" % definition.content_id)
		return
	visiting[definition.content_id] = true
	for prerequisite: String in definition.prerequisite_ids:
		if by_id.has(prerequisite): _visit_objective(by_id[prerequisite] as ObjectiveDefinitionResource, by_id, visiting, visited, issues)
	visiting.erase(definition.content_id)
	visited[definition.content_id] = true

static func _validate_acyclic_passives(definitions: Array[Resource], by_id: Dictionary, issues: Array[String]) -> void:
	var visiting: Dictionary = {}
	var visited: Dictionary = {}
	for resource: Resource in definitions:
		if resource is PassiveDefinitionResource:
			_visit_passive(resource as PassiveDefinitionResource, by_id, visiting, visited, issues)

static func _visit_passive(definition: PassiveDefinitionResource, by_id: Dictionary, visiting: Dictionary, visited: Dictionary, issues: Array[String]) -> void:
	if visited.has(definition.content_id): return
	if visiting.has(definition.content_id):
		issues.append("passive_dependency_cycle:%s" % definition.content_id)
		return
	visiting[definition.content_id] = true
	for prerequisite: String in definition.prerequisite_ids:
		if by_id.has(prerequisite): _visit_passive(by_id[prerequisite] as PassiveDefinitionResource, by_id, visiting, visited, issues)
	visiting.erase(definition.content_id)
	visited[definition.content_id] = true
