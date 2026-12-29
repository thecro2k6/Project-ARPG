class_name PassiveCatalog
extends RefCounted

## Validated single-component passive DAG with stable topological ordering.

var _nodes: Dictionary = {}
var _ordered_ids: PackedStringArray = []
var _dependents: Dictionary = {}

func build(definitions: Array[Resource]) -> Dictionary:
	_nodes.clear()
	_ordered_ids.clear()
	_dependents.clear()
	var issues: PackedStringArray = []
	for resource: Resource in definitions:
		var definition: PassiveDefinitionResource = resource as PassiveDefinitionResource
		if definition == null:
			issues.append("passive_catalog_non_passive_resource")
			continue
		issues.append_array(definition.validate())
		if _nodes.has(definition.content_id): issues.append("duplicate_passive_id:%s" % definition.content_id)
		else: _nodes[definition.content_id] = definition.duplicate(true)
	if _nodes.is_empty(): issues.append("passive_catalog_empty")
	var indegree: Dictionary = {}
	for node_id: String in _nodes:
		var definition: PassiveDefinitionResource = _nodes[node_id]
		indegree[node_id] = definition.prerequisite_ids.size()
		_dependents[node_id] = []
	for node_id: String in _nodes:
		var definition: PassiveDefinitionResource = _nodes[node_id]
		for prerequisite: String in definition.prerequisite_ids:
			if not _nodes.has(prerequisite):
				issues.append("passive_prerequisite_missing:%s:%s" % [node_id, prerequisite])
			else:
				(_dependents[prerequisite] as Array).append(node_id)
	if not issues.is_empty():
		issues.sort()
		return {"ok": false, "issues": issues}
	var ready: Array[String] = []
	for node_id: String in _nodes:
		if int(indegree[node_id]) == 0: ready.append(node_id)
	ready.sort()
	while not ready.is_empty():
		var current: String = ready.pop_front()
		_ordered_ids.append(current)
		var children: Array = _dependents[current]
		children.sort()
		for child_value: Variant in children:
			var child: String = str(child_value)
			indegree[child] = int(indegree[child]) - 1
			if int(indegree[child]) == 0:
				ready.append(child)
				ready.sort()
	if _ordered_ids.size() != _nodes.size():
		issues.append("passive_graph_contains_cycle")
	var root_ids: Array[String] = []
	for node_id: String in _nodes:
		if (_nodes[node_id] as PassiveDefinitionResource).prerequisite_ids.is_empty(): root_ids.append(node_id)
	root_ids.sort()
	if root_ids.is_empty():
		issues.append("passive_graph_has_no_root")
	elif not issues.has("passive_graph_contains_cycle"):
		var reachable: Dictionary = {}
		var queue: Array[String] = [root_ids[0]]
		while not queue.is_empty():
			var current: String = queue.pop_front()
			if reachable.has(current): continue
			reachable[current] = true
			for prerequisite: String in (_nodes[current] as PassiveDefinitionResource).prerequisite_ids:
				queue.append(prerequisite)
			for child: Variant in _dependents[current]: queue.append(str(child))
		if reachable.size() != _nodes.size(): issues.append("passive_graph_disconnected")
	issues.sort()
	if not issues.is_empty():
		_nodes.clear()
		_ordered_ids.clear()
		_dependents.clear()
		return {"ok": false, "issues": issues}
	return {"ok": true, "issues": PackedStringArray()}

func build_from_registry(registry: ContentRegistry) -> Dictionary:
	if registry == null: return {"ok": false, "issues": PackedStringArray(["content_registry_missing"])}
	var definitions: Array[Resource] = []
	for passive_id: String in registry.get_ids("passive"): definitions.append(registry.get_definition(passive_id))
	return build(definitions)

func get_definition(passive_id: String) -> PassiveDefinitionResource:
	var definition: PassiveDefinitionResource = _nodes.get(passive_id) as PassiveDefinitionResource
	return definition.duplicate(true) if definition != null else null

func ordered_ids() -> PackedStringArray:
	return _ordered_ids.duplicate()

func dependents_of(passive_id: String) -> PackedStringArray:
	var values: Array = _dependents.get(passive_id, [])
	var result: Array[String] = []
	for value: Variant in values: result.append(str(value))
	result.sort()
	return PackedStringArray(result)

func aggregate_modifiers(allocated_ids: PackedStringArray) -> Dictionary:
	var totals: Dictionary = {}
	for passive_id: String in allocated_ids:
		var definition: PassiveDefinitionResource = _nodes.get(passive_id) as PassiveDefinitionResource
		if definition == null: continue
		for modifier: Dictionary in definition.modifiers:
			var stat: String = str(modifier.get("stat", ""))
			totals[stat] = float(totals.get(stat, 0.0)) + float(modifier.get("value", 0.0))
	return totals

func size() -> int:
	return _nodes.size()

static func build_baseline() -> Dictionary:
	var definitions: Array[Resource] = []
	definitions.append(_make("passive.battle_origin", "Battle Origin", "Foundational combat conditioning at the start of the passive path.", [], [{"stat": "max_health_bonus", "value": 10.0}, {"stat": "flat_strike_damage", "value": 1.0}]))
	definitions.append(_make("passive.heavy_impact", "Heavy Impact", "Channels decisive force behind melee and area strikes.", ["passive.battle_origin"], [{"stat": "flat_strike_damage", "value": 2.5}, {"stat": "percent_strike_damage", "value": 0.10}]))
	definitions.append(_make("passive.keen_edge", "Keen Edge", "Sharpens follow-through and offensive strike scaling.", ["passive.heavy_impact"], [{"stat": "percent_strike_damage", "value": 0.15}, {"stat": "action_speed_percent", "value": 0.05}]))
	definitions.append(_make("passive.iron_constitution", "Iron Constitution", "Bolsters maximum vitality to withstand heavy enemy telegraphs.", ["passive.battle_origin"], [{"stat": "max_health_bonus", "value": 24.0}]))
	definitions.append(_make("passive.unyielding_frame", "Unyielding Frame", "Hardens posture and durability while retaining offensive leverage.", ["passive.iron_constitution"], [{"stat": "max_health_bonus", "value": 36.0}, {"stat": "percent_strike_damage", "value": 0.08}]))
	definitions.append(_make("passive.fleet_footwork", "Fleet Footwork", "Improves repositioning speed and responsiveness during combat.", ["passive.battle_origin"], [{"stat": "movement_speed_percent", "value": 0.10}, {"stat": "action_speed_percent", "value": 0.04}]))
	definitions.append(_make("passive.combat_tempo", "Combat Tempo", "Unites footwork and strike power for rapid committed execution.", ["passive.fleet_footwork", "passive.heavy_impact"], [{"stat": "action_speed_percent", "value": 0.10}, {"stat": "flat_strike_damage", "value": 2.0}]))
	var catalog: PassiveCatalog = PassiveCatalog.new()
	var result: Dictionary = catalog.build(definitions)
	result["catalog"] = catalog
	return result

static func _make(passive_id: String, name: String, description: String, prerequisites: Array[String], modifiers: Array[Dictionary]) -> PassiveDefinitionResource:
	var definition: PassiveDefinitionResource = PassiveDefinitionResource.new()
	definition.content_id = passive_id
	definition.display_name = name
	definition.description = description
	definition.point_cost = 1
	definition.prerequisite_ids = prerequisites
	definition.modifiers = modifiers
	return definition
