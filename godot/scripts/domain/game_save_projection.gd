class_name GameSaveProjection
extends RefCounted

## Complete detached projection for the currently migrated gameplay state.

static func capture(inventory: InventoryState, equipment: EquipmentState, item_ids: ItemInstanceIdGenerator, item_catalog: ItemCatalog, progression: ProgressionRuntime, passive_catalog: PassiveCatalog, campaign: CampaignRuntime, player_health: CombatHealth, player_position: Vector2) -> Dictionary:
	if player_health == null or not player_position.is_finite(): return {"ok": false, "error": "player_save_state_invalid"}
	var combined: Dictionary = InventoryPersistence.capture(inventory, equipment, item_ids, item_catalog, progression, passive_catalog, campaign)
	if not bool(combined.get("ok", false)): return combined
	var state: SaveGameState = combined["state"] as SaveGameState
	state.player_current_health = player_health.current
	state.player_position = player_position
	var issues: PackedStringArray = state.validate()
	if not issues.is_empty(): return {"ok": false, "error": "game_save_state_invalid", "issues": issues}
	return {"ok": true, "state": state}

static func restore(state: SaveGameState, item_catalog: ItemCatalog, passive_catalog: PassiveCatalog, campaign_catalog: CampaignCatalog) -> Dictionary:
	if state == null or item_catalog == null or passive_catalog == null or campaign_catalog == null:
		return {"ok": false, "error": "game_restore_dependency_missing"}
	var issues: PackedStringArray = state.validate()
	if not issues.is_empty(): return {"ok": false, "error": "game_save_state_invalid", "issues": issues}
	var ownership: Dictionary = InventoryPersistence.restore(state, item_catalog, SaveGameState.INVENTORY_CAPACITY, passive_catalog, campaign_catalog)
	if not bool(ownership.get("ok", false)): return {"ok": false, "error": "game_ownership_restore_failed", "details": ownership}
	var progression: ProgressionRuntime = ownership["progression_runtime"] as ProgressionRuntime
	var equipment: EquipmentState = ownership["equipment"] as EquipmentState
	var stats: Dictionary = CharacterStatsRuntime.aggregate(progression.progression.stat_modifiers(passive_catalog), {}, equipment, item_catalog)
	var health_result: Dictionary = CombatHealth.from_parts(state.player_current_health, float(stats.get("max_health", 100.0)))
	if not bool(health_result.get("ok", false)): return {"ok": false, "error": "saved_player_health_incompatible_with_derived_maximum", "details": health_result}
	var campaign: CampaignRuntime = ownership["campaign_runtime"] as CampaignRuntime
	var grid: NavGrid2D = campaign_catalog.get_nav_grid(campaign.current_zone_id)
	if grid == null or not grid.is_world_point_clear(state.player_position):
		return {"ok": false, "error": "saved_player_position_not_walkable_in_current_zone"}
	return {
		"ok": true,
		"inventory": ownership["inventory"],
		"equipment": equipment,
		"item_id_generator": ownership["id_generator"],
		"progression_runtime": progression,
		"campaign_runtime": campaign,
		"player_health": health_result["health"],
		"player_position": state.player_position,
		"character_stats": stats,
	}

static func write_slot(path: String, state: SaveGameState) -> Dictionary:
	var metadata: Dictionary = {"game": "Project-ARPG", "saved_at": Time.get_datetime_string_from_system(true)}
	return SaveStore.new().write_game_state(path, state, metadata)

static func load_slot(path: String) -> Dictionary:
	return SaveStore.new().load_game_state(path)
