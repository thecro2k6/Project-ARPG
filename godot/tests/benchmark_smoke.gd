extends SceneTree

## M1 runtime smoke test: scene composition, movement, melee and spell damage.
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
	_check(world.get_node_or_null("IsometricCamera") is Camera3D, "isometric camera should be present")
	_check(world.get_node_or_null("BenchmarkHUD") is CanvasLayer, "benchmark HUD should be present")
	var detail_patches: MultiMeshInstance3D = world.get_node_or_null("MeadowDetailPatches") as MultiMeshInstance3D
	_check(detail_patches != null, "meadow should include deterministic detail patches")
	_check(detail_patches != null and detail_patches.multimesh != null and detail_patches.multimesh.instance_count >= 50, "meadow detail patches should use a bounded MultiMesh batch")
	var grass: MultiMeshInstance3D = world.get_node_or_null("GrassTufts") as MultiMeshInstance3D
	_check(grass != null and grass.material_override is StandardMaterial3D and (grass.material_override as StandardMaterial3D).vertex_color_use_as_albedo, "grass should display per-blade vertex colour variation")

	if player != null and enemy != null:
		var start: Vector3 = player.global_position
		_key(KEY_D, true)
		await create_timer(0.6).timeout
		_key(KEY_D, false)
		var moved: float = player.global_position.distance_to(start)
		_check(moved > 1.0, "WASD movement should move the player")

		_key(KEY_SPACE, true)
		await process_frame
		_key(KEY_SPACE, false)
		_key(KEY_Q, true)
		await process_frame
		_key(KEY_Q, false)
		await create_timer(0.4).timeout
		var enemy_health: float = float(world.get("_enemy_hp"))
		_check(enemy_health < 100.0, "melee and arcane attacks should damage the enemy")
		print("M1 smoke: movement distance %.2f; enemy health %.1f" % [moved, enemy_health])

	print("M1 benchmark smoke tests: %d failures" % _failures)
	quit(1 if _failures > 0 else 0)

func _check(condition: bool, message: String) -> void:
	if not condition:
		_failures += 1
		push_error("M1 smoke failure: " + message)
