extends SceneTree

const EnemyCombatRuntime = preload("res://scripts/domain/enemy_combat_runtime.gd")

## M1/M3 regression smoke: scene composition, click movement, melee and spell damage.
## Run: godot --headless --path godot --script res://tests/benchmark_smoke.gd

var _failures: int = 0

func _initialize() -> void:
	call_deferred("_run")

func _key(code: Key, pressed: bool) -> void:
	var event: InputEventKey = InputEventKey.new()
	event.physical_keycode = code
	event.pressed = pressed
	Input.parse_input_event(event)

func _run() -> void:
	var packed: PackedScene = load("res://scenes/main/main.tscn") as PackedScene
	_check(packed != null, "main scene should load")
	if packed == null:
		quit(1)
		return

	var world: Node = packed.instantiate()
	root.add_child(world)
	await process_frame
	await process_frame

	var player: CharacterBody3D = world.get_node_or_null("Player") as CharacterBody3D
	var enemy: Node3D = world.get("_enemy") as Node3D
	_check(player != null, "player actor should be present")
	_check(enemy != null, "enemy actor should be present")
	var camera: Camera3D = world.get_node_or_null("IsometricCamera") as Camera3D
	_check(camera != null, "isometric camera should be present")
	_check(world.get_node_or_null("BenchmarkHUD") is CanvasLayer, "benchmark HUD should be present")
	var detail_patches: MultiMeshInstance3D = world.get_node_or_null("MeadowDetailPatches") as MultiMeshInstance3D
	_check(detail_patches != null, "meadow should include deterministic detail patches")
	_check(detail_patches != null and detail_patches.multimesh != null and detail_patches.multimesh.instance_count >= 50, "meadow detail patches should use a bounded MultiMesh batch")
	var grass: MultiMeshInstance3D = world.get_node_or_null("GrassTufts") as MultiMeshInstance3D
	_check(grass != null and grass.material_override is StandardMaterial3D and (grass.material_override as StandardMaterial3D).vertex_color_use_as_albedo, "grass should display per-blade vertex colour variation")

	if player != null and enemy != null:
		var viewport: Viewport = world.get_viewport()
		viewport.warp_mouse(Vector2(640, 360))
		await process_frame
		var projected_ground: Variant = world.call("_mouse_ground_point")
		_check(projected_ground is Vector2, "camera screen ray should project onto the ground plane")
		_check(projected_ground is Vector2 and world.get("_nav_grid").contains_world(projected_ground), "center-screen ground projection should remain inside the authored zone")
		var start: Vector3 = player.global_position
		world.call("_request_move_to", Vector2(2.5, 0.0), false)
		await process_frame
		var active_marker: MeshInstance3D = world.get_node_or_null("ClickMarker") as MeshInstance3D
		_check(active_marker != null and active_marker.visible, "destination marker should be visible while the player is moving")
		await create_timer(1.2).timeout
		var moved: float = player.global_position.distance_to(start)
		_check(moved > 1.0, "click-to-move should move the player along its navigation route")
		_check(world.get_node_or_null("ClickMarker") is MeshInstance3D, "active movement should expose the destination marker")
		_check(player.global_position.distance_to(Vector3(2.5, 0.0, 0.0)) < 0.2, "click-to-move should arrive near the requested destination")

		_check(bool(world.call("_select_enemy")), "living enemy should be explicitly selectable")
		_check(is_equal_approx(float(world.get("_enemy_health").current), 100.0), "selecting a target must not automatically attack")
		var enemy_position: Vector2 = Vector2(enemy.global_position.x, enemy.global_position.z)
		_check(bool(world.call("_begin_skill", "skill.basic_strike", enemy_position)), "Basic Strike should enter its authored action lifecycle")
		_check(world.get("_movement").phase == world.get("_movement").Phase.IDLE, "committed Basic Strike should stop ground movement during windup")
		await create_timer(0.35).timeout
		_check(is_equal_approx(float(world.get("_enemy_health").current), 88.0), "Basic Strike should resolve its 12 damage active window once")
		_check(bool(world.call("_begin_skill", "skill.heavy_strike", enemy_position)), "Heavy Strike should begin after Basic Strike recovery")
		await create_timer(0.95).timeout
		_check(is_equal_approx(float(world.get("_enemy_health").current), 60.0), "Heavy Strike should resolve its committed capsule damage")
		_check(bool(world.call("_begin_skill", "skill.area_burst", enemy_position)), "Area Burst should begin with a ground-targeted committed point")
		await create_timer(0.4).timeout
		var enemy_health: float = float(world.get("_enemy_health").current)
		_check(is_equal_approx(enemy_health, 38.0), "Area Burst should resolve its circular ground-targeted damage")
		var evade_start: Vector3 = player.global_position
		var evade_target: Vector2 = Vector2(player.global_position.x + 4.2, player.global_position.z)
		_check(bool(world.call("_begin_skill", "skill.evade", evade_target)), "Defensive Evade should begin through the action lifecycle")
		await create_timer(0.05).timeout
		_check(world.get("_active_evade") != null and not world.get("_active_evade").grants_invulnerability, "baseline Evade should use a grid-validated dash without automatic invulnerability")
		await create_timer(0.45).timeout
		_check(player.global_position.distance_to(evade_start) > 1.0, "Evade should displace the player along its committed grid-safe plan")
		world.call("_apply_enemy_damage", 100.0)
		_check(world.get("_enemy_health").is_dead(), "lethal combat damage should defeat the enemy")
		_check(world.get("_enemy_runtime").state == EnemyCombatRuntime.State.DEAD, "lethal combat damage should terminate the enemy lifecycle")
		_check(not world.get("_target_selection").has_selection(), "defeated enemy should be removed from target selection")
		_check(world.get("_progression_runtime").progression.level == 2 and world.get("_progression_runtime").progression.xp == 15, "enemy and campaign rewards should award XP exactly once")
		_check(world.get("_progression_runtime").paid_enemy_xp_ids.has("spawn.meadow_vanguard_01"), "enemy XP payout should persist its stable spawn ID")
		var duplicate_xp: Dictionary = world.get("_progression_runtime").award_enemy_xp("spawn.meadow_vanguard_01", 60)
		_check(bool(duplicate_xp.get("duplicate", false)) and world.get("_progression_runtime").progression.level == 2 and world.get("_progression_runtime").progression.xp == 15, "duplicate death event should not award XP twice")
		var bonus_xp: Dictionary = world.get("_progression_runtime").award_enemy_xp("spawn.benchmark_bonus", 185)
		_check(bool(bonus_xp.get("ok", false)) and world.get("_progression_runtime").progression.level == 3, "XP threshold should trigger a second level-up")
		world.call("_toggle_character_panel")
		_check(world.get("_character_panel").visible, "H-key character panel should be toggleable")
		world.call("_on_attribute_allocate_pressed", CharacterProgression.Attribute.MIGHT)
		_check(world.get("_progression_runtime").progression.might == 6, "character panel should allocate earned attribute points")
		world.call("_toggle_passive_panel")
		_check(world.get("_passive_panel").visible, "P-key passive tree should be toggleable")
		world.call("_on_passive_pressed", "passive.battle_origin")
		_check(world.get("_progression_runtime").progression.allocated_passive_ids.has("passive.battle_origin"), "passive tree should allocate an available root node")
		_check(is_equal_approx(float(world.get("_character_stats")["max_health"]), 110.0), "progression and passive modifiers should update effective maximum health")
		var progression_save: Dictionary = InventoryPersistence.capture(world.get("_inventory"), world.get("_equipment"), world.get("_item_id_generator"), world.get("_item_catalog"), world.get("_progression_runtime"), world.get("_passive_catalog"))
		_check(bool(progression_save.get("ok", false)), "full typed save projection should include progression and paid XP IDs")
		var progression_restore: Dictionary = InventoryPersistence.restore(progression_save["state"], world.get("_item_catalog"), SaveGameState.INVENTORY_CAPACITY, world.get("_passive_catalog"))
		_check(bool(progression_restore.get("ok", false)) and progression_restore["progression_runtime"].progression.might == 6, "full save restore should reconstruct progression with inventory/equipment")
		_check(world.get("_pickup_runtime").has_processed_spawn("spawn.meadow_vanguard_01"), "enemy death should roll encounter loot exactly once")
		var world_drops: Array = world.get("_pickup_runtime").get_drops_snapshot()
		_check(world_drops.size() == 2, "fixed encounter seed should produce the expected two world drops")
		_check(world.get("_pickup_visuals").size() == world_drops.size(), "world drops should have visible rarity-coded pickup meshes")
		if not world_drops.is_empty():
			var first_drop: WorldItemDrop = world_drops[0]
			player.global_position = world.call("_ground_point", first_drop.position.x, first_drop.position.y)
			world.call("_request_nearest_pickup")
			_check(world.get("_inventory").used_slots() > 0, "F-key nearest pickup flow should transfer an in-range drop")
			world.call("_sync_pickup_visuals")
			_check(world.get("_pickup_visuals").size() == world_drops.size() - 1, "collected world drop visual should be removed")
		world.call("_toggle_inventory_panel")
		_check(world.get("_inventory_panel").visible, "I-key inventory panel should be toggleable")
		var generated_id: Dictionary = world.get("_item_id_generator").allocate()
		var authored_weapon: Dictionary = ItemInstance.create(generated_id["instance_id_u64"], "item.iron_cleaver", ItemInstance.Rarity.NORMAL, 1, [], world.get("_item_catalog"))
		var inserted_weapon: Dictionary = world.get("_inventory").add_item(authored_weapon["item"], world.get("_item_catalog"))
		_check(bool(inserted_weapon.get("ok", false)), "inventory panel should expose a valid authored weapon item")
		world.call("_on_inventory_slot_pressed", int(inserted_weapon["slot"]))
		world.call("_on_equip_selected_pressed")
		_check(world.get("_equipment").get_item("weapon") != null, "inventory panel equip action should equip selected weapon")
		world.call("_on_unequip_pressed", "weapon")
		_check(world.get("_equipment").get_item("weapon") == null, "inventory panel unequip action should return weapon to inventory")
		await create_timer(0.7).timeout
		_check(not enemy.visible, "death presentation should hide the enemy after its authored duration")
		if camera != null:
			var expected_camera: Vector3 = Vector3(player.global_position.x + 10.0, player.global_position.y + 26.5, player.global_position.z + 10.0)
			_check(camera.global_position.distance_to(expected_camera) < 0.8, "camera should smoothly follow the player ground position")
			player.global_position.x = 20.0
			for _edge_frame: int in range(30):
				world.call("_update_camera", 0.05)
			_check(absf(camera.global_position.x - 18.0) < 0.1, "camera focus should clamp to the authored zone edge margin")

		# M8 campaign traversal, wave encounters, checkpoints, locations, death recovery and quick-save.
		var campaign: CampaignRuntime = world.get("_campaign_runtime")
		world.get("_movement").initialize(Vector2(14, 0))
		world.call("_sync_navigation_visuals")
		world.call("_interact_with_world")
		_check(campaign.current_zone_id == "zone.ancient_ruins", "E interaction should traverse the unlocked meadow-to-ruins transition")
		_check(world.get("_enemy_definition").content_id == "enemy.ancient_warden" and world.get("_current_encounter_spawn_ids").size() == 2, "Ruins zone should load its authored two-spawn Warden encounter")
		world.get("_movement").initialize(Vector2.ZERO)
		world.call("_sync_navigation_visuals")
		world.call("_interact_with_world")
		_check(campaign.active_checkpoint_id == "chk.ruins_shrine", "E interaction should activate the current-zone checkpoint")
		world.get("_movement").initialize(Vector2(0, 8))
		world.call("_sync_navigation_visuals")
		world.call("_check_location_triggers")
		_check(campaign.reached_location_ids.has("loc.ruins_archive"), "entering a location trigger should persist its discovery")
		var first_warden_spawn: String = world.get("_current_enemy_spawn_id")
		world.call("_apply_enemy_damage", 1000.0)
		_check(campaign.completed_objective_ids.has("obj.defeat_warden_first_spawn"), "first Warden spawn should satisfy its spawn-specific objective")
		_check(not campaign.cleared_encounter_ids.has("enc.ruins_warden"), "two-spawn encounter should not clear after its first wave")
		await create_timer(0.75).timeout
		_check(world.get("_current_enemy_spawn_id") == "spawn.ruins_warden_02", "encounter runtime should advance to the second stable spawn after the first dies")
		world.call("_apply_enemy_damage", 1000.0)
		_check(campaign.cleared_encounter_ids.has("enc.ruins_warden") and campaign.completed_objective_ids.has("obj.clear_ruins_warden"), "last Warden spawn should clear encounter and advance campaign objective")
		world.get("_movement").initialize(Vector2(14, 0))
		world.call("_sync_navigation_visuals")
		world.call("_interact_with_world")
		_check(campaign.current_zone_id == "zone.crystal_sanctuary", "cleared Ruins should unlock and load Crystal Sanctuary")
		_check(world.get("_enemy_definition").content_id == "enemy.crystal_sentinel", "sanctuary should load its authored enemy archetype")
		world.get("_movement").initialize(Vector2.ZERO)
		world.call("_sync_navigation_visuals")
		world.call("_interact_with_world")
		_check(campaign.active_checkpoint_id == "chk.sanctuary_altar", "sanctuary checkpoint should become the active death-recovery point")
		world.call("_check_location_triggers")
		_check(campaign.reached_location_ids.has("loc.sanctuary_reliquary"), "sanctuary reliquary trigger should record discovery")
		world.call("_save_game")
		_check(FileAccess.file_exists("user://saves/project_arpg_slot1.json"), "F5 quick-save should write the complete campaign slot")
		world.get("_movement").initialize(Vector2(10, 10))
		world.call("_sync_navigation_visuals")
		world.call("_load_game")
		_check(campaign.current_zone_id == "zone.crystal_sanctuary" and Vector2(world.get("_player").global_position.x, world.get("_player").global_position.z).distance_to(Vector2.ZERO) < 0.1, "F9 quick-load should restore zone and player position")
		world.get("_player_health").apply_damage(1000.0)
		_check(world.get("_player_health").is_dead(), "lethal damage should enter the death state")
		world.call("_respawn_player")
		_check(world.get("_player_health").is_alive() and Vector2(world.get("_player").global_position.x, world.get("_player").global_position.z).distance_to(Vector2.ZERO) < 0.1, "R respawn should restore health at the active sanctuary checkpoint")
		var save_path: String = ProjectSettings.globalize_path("user://saves/project_arpg_slot1.json")
		if FileAccess.file_exists("user://saves/project_arpg_slot1.json"): DirAccess.remove_absolute(save_path)
		print("M1/M3/M4/M5/M6/M7/M8/M9 smoke: click movement %.2f; enemy health before death %.1f; campaign traversal/save/respawn passed" % [moved, enemy_health])

	print("M1/M3/M4/M5/M6/M7/M8/M9 benchmark smoke tests: %d failures" % _failures)
	quit(1 if _failures > 0 else 0)

func _check(condition: bool, message: String) -> void:
	if not condition:
		_failures += 1
		push_error("M1/M3/M4/M5/M6/M7/M8/M9 smoke failure: " + message)
