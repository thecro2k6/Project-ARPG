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
	var enemy: Node3D = world.get_node_or_null("MossGuardian") as Node3D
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
		_key(KEY_SPACE, true)
		_key(KEY_SPACE, false)
		_key(KEY_Q, true)
		await process_frame
		_key(KEY_Q, false)
		await create_timer(0.4).timeout
		var enemy_health: float = float(world.get("_enemy_health").current)
		_check(enemy_health <= 50.0, "explicit melee and arcane actions should damage the selected enemy")
		world.call("_apply_enemy_damage", 100.0)
		_check(world.get("_enemy_health").is_dead(), "lethal combat damage should defeat the enemy")
		_check(world.get("_enemy_runtime").state == EnemyCombatRuntime.State.DEAD, "lethal combat damage should terminate the enemy lifecycle")
		_check(not world.get("_target_selection").has_selection(), "defeated enemy should be removed from target selection")
		await create_timer(0.7).timeout
		_check(not enemy.visible, "death presentation should hide the enemy after its authored duration")
		if camera != null:
			var expected_camera: Vector3 = Vector3(12.5, player.global_position.y + 26.5, 10.0)
			_check(camera.global_position.distance_to(expected_camera) < 0.8, "camera should smoothly follow the player ground position")
			player.global_position.x = 20.0
			for _edge_frame: int in range(30):
				world.call("_update_camera", 0.05)
			_check(absf(camera.global_position.x - 18.0) < 0.1, "camera focus should clamp to the authored zone edge margin")
		print("M1/M3/M4 smoke: click movement distance %.2f; enemy health before death %.1f" % [moved, enemy_health])

	print("M1/M3/M4 benchmark smoke tests: %d failures" % _failures)
	quit(1 if _failures > 0 else 0)

func _check(condition: bool, message: String) -> void:
	if not condition:
		_failures += 1
		push_error("M1/M3/M4 smoke failure: " + message)
