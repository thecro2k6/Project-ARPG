class_name GameSaveProjection
extends RefCounted

## Complete detached projection for the currently migrated gameplay state.

static func capture(inventory: InventoryState, equipment: EquipmentState, item_ids: ItemInstanceIdGenerator, item_catalog: ItemCatalog, progression: ProgressionRuntime, passive_catalog: PassiveCatalog, campaign: CampaignRuntime, player_health: CombatHealth, player_position: Vector2, crafting_sequence_u64: String = "0000000000000001", replay_runtime: ReplayRuntime = null) -> Dictionary:
	if player_health == null or not player_position.is_finite(): return {"ok": false, "error": "player_save_state_invalid"}
	var combined: Dictionary = InventoryPersistence.capture(inventory, equipment, item_ids, item_catalog, progression, passive_catalog, campaign)
	if not bool(combined.get("ok", false)): return combined
	var state: SaveGameState = combined["state"] as SaveGameState
	state.player_current_health = player_health.current
	state.player_position = player_position
	state.crafting_sequence_u64 = crafting_sequence_u64
	if replay_runtime != null: state.replay = replay_runtime.to_saved_state()
	if state.replay.active_run != null:
		var active_boss: BossDefinitionResource = campaign.catalog.get_boss("boss.obsidian_warden") if campaign != null and campaign.catalog != null else null
		if active_boss == null or campaign.current_zone_id != active_boss.zone_id: return {"ok": false, "error": "active_replay_run_outside_boss_zone"}
		if state.replay.active_run.entry_cost != active_boss.echo_entry_cost or state.replay.active_run.seed_u64 != ReplayRuntime.expected_seed_u64(campaign.catalog.replay_seed_u64(), state.replay.active_run.id_u64): return {"ok": false, "error": "active_replay_run_contract_mismatch"}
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
	var replay_runtime: ReplayRuntime = ReplayRuntime.new()
	var replay_result: Dictionary = replay_runtime.restore_from_saved_state(state.replay)
	if not bool(replay_result.get("ok", false)): return {"ok": false, "error": "saved_replay_restore_failed", "details": replay_result}
	if replay_runtime.active_run != null:
		var active_boss: BossDefinitionResource = campaign_catalog.get_boss("boss.obsidian_warden")
		if active_boss == null or campaign.current_zone_id != active_boss.zone_id: return {"ok": false, "error": "saved_active_replay_outside_boss_zone"}
		if replay_runtime.active_run.entry_cost != active_boss.echo_entry_cost or replay_runtime.active_run.seed_u64 != ReplayRuntime.expected_seed_u64(campaign_catalog.replay_seed_u64(), replay_runtime.active_run.id_u64): return {"ok": false, "error": "saved_active_replay_contract_mismatch"}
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
		"crafting_sequence_u64": state.crafting_sequence_u64,
		"replay_runtime": replay_runtime,
	}

static func write_slot(path: String, state: SaveGameState) -> Dictionary:
	var metadata: Dictionary = {"game": "Project-ARPG", "saved_at": Time.get_datetime_string_from_system(true)}
	return SaveStore.new().write_game_state(path, state, metadata)

static func load_slot(path: String) -> Dictionary:
	return SaveStore.new().load_game_state(path)
