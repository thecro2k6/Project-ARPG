extends SceneTree

const NavGrid2D = preload("res://scripts/domain/nav_grid_2d.gd")
const PlanarMovementState = preload("res://scripts/domain/planar_movement_state.gd")
const BENCHMARK_ZONE: ZoneDefinitionResource = preload("res://resources/zones/benchmark_meadow_zone.tres")

var _assertions: int = 0
var _failures: int = 0

func _initialize() -> void:
	_test_authored_zone_navigation_contract()
	_test_grid_validation_and_bounds()
	_test_obstacle_inflation_and_deterministic_path()
	_test_click_clamping_and_unreachable_regions()
	_test_movement_arrival_and_invalid_retarget()
	_test_same_cell_path_uses_typed_waypoints()
	_test_retarget_throttling_and_reversal()
	print("M3 navigation tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _grid(obstacles: Array[Dictionary] = []) -> NavGrid2D:
	var grid := NavGrid2D.new()
	var result: Dictionary = grid.build(Vector2(-8, -8), Vector2(8, 8), 0.5, 0.45, 4.0, obstacles)
	_check(bool(result.get("ok", false)), "valid grid fixture should build")
	return grid

func _test_authored_zone_navigation_contract() -> void:
	_check(BENCHMARK_ZONE.content_id == "zone.benchmark_meadow", "benchmark zone should expose a stable authored content ID")
	_check(BENCHMARK_ZONE.validate().is_empty(), "authored benchmark zone and navigation config should validate")
	var navigation: ZoneNavigationDefinitionResource = BENCHMARK_ZONE.navigation
	_check(navigation.bounds_min == Vector2(-16, -16) and navigation.bounds_max == Vector2(16, 16), "authored navigation resource should own zone bounds")
	_check(navigation.obstacles.size() == 10, "authored navigation resource should register tree and waygate obstacle footprints")
	var grid := NavGrid2D.new()
	var result: Dictionary = grid.build(navigation.bounds_min, navigation.bounds_max, navigation.cell_size, navigation.agent_radius, navigation.max_click_clamp_radius, navigation.obstacles)
	_check(bool(result.get("ok", false)) and result["width"] == 64 and result["height"] == 64, "authored zone config should bake into its deterministic 64x64 grid")
	var malformed: ZoneNavigationDefinitionResource = navigation.duplicate(true) as ZoneNavigationDefinitionResource
	malformed.obstacles[0]["unexpected"] = true
	_check(malformed.validate().has("zone_navigation_obstacle_shape_invalid:0"), "authored obstacle dictionaries must reject unknown fields")

func _test_grid_validation_and_bounds() -> void:
	var grid := _grid()
	_check(grid.width == 32 and grid.height == 32, "grid dimensions should derive from bounds and cell size")
	_check(grid.contains_world(Vector2(-8, 8)), "inclusive world maximum should remain addressable")
	_check(not grid.contains_world(Vector2(8.01, 0)), "out-of-bounds world positions should be rejected")
	_check(grid.world_to_cell(Vector2(0.1, -0.1)) == Vector2i(16, 15), "world-to-cell conversion should be row-major and stable")
	var invalid := NavGrid2D.new()
	_check(not bool(invalid.build(Vector2.ZERO, Vector2(4, 4), 0, 0.45, 4, []).get("ok", false)), "zero cell size should fail closed")
	_check(not bool(invalid.build(Vector2.ZERO, Vector2(4, 4), 0.5, -0.1, 4, []).get("ok", false)), "negative agent radius should fail closed")
	_check(not bool(invalid.build(Vector2.ZERO, Vector2(4, 4), 0.5, 0.45, 4, [{ "kind": "circle", "center": Vector2.ZERO, "radius": INF }]).get("ok", false)), "non-finite obstacle radius should fail closed")
	_check(not bool(invalid.build(Vector2.ZERO, Vector2(4, 4), 0.5, 0.45, 4, [{ "kind": "circle", "center": "zero", "radius": 1.0 }]).get("ok", false)), "wrong obstacle vector types should fail closed")

func _test_obstacle_inflation_and_deterministic_path() -> void:
	var obstacles: Array[Dictionary] = [{ "kind": "circle", "center": Vector2.ZERO, "radius": 0.9 }]
	var grid := _grid(obstacles)
	_check(not grid.is_world_point_clear(Vector2.ZERO), "obstacle center should be blocked")
	_check(not grid.is_world_point_clear(Vector2(1.2, 0)), "agent radius should inflate circular obstacles")
	_check(grid.is_world_point_clear(Vector2(1.6, 0)), "point beyond inflated obstacle should be walkable")
	_check(not grid.has_line_of_sight(Vector2(-2, 0), Vector2(2, 0)), "line-of-sight must reject segments crossing exact inflated obstacle footprints")
	_check(grid.has_line_of_sight(Vector2(-2, 2), Vector2(2, 2)), "line-of-sight should accept clear segments")
	_check(not grid.find_path(Vector2(-0.2, 0), Vector2(0.2, 0)).get("ok", false), "same-cell direct routes must not cross exact obstacle footprints")
	var first: Dictionary = grid.find_path(Vector2(-4, 0), Vector2(4, 0))
	var second: Dictionary = grid.find_path(Vector2(-4, 0), Vector2(4, 0))
	_check(bool(first.get("ok", false)), "A* should route around a blocking obstacle")
	_check(first.get("path", []) == second.get("path", []), "identical queries should produce identical waypoint arrays")
	var points: Array = first.get("path", [])
	_check(not points.is_empty() and points[points.size() - 1].is_equal_approx(Vector2(4, 0)), "smoothed path should retain the exact requested endpoint")
	var previous: Vector2 = Vector2(-4, 0)
	for point: Vector2 in points:
		_check(grid.has_line_of_sight(previous, point), "every smoothed path segment should remain in grid line of sight")
		previous = point

func _test_click_clamping_and_unreachable_regions() -> void:
	var obstacle_grid := _grid([{ "kind": "circle", "center": Vector2.ZERO, "radius": 0.9 }])
	var clamped: Dictionary = obstacle_grid.resolve_destination(Vector2(-4, 0), Vector2.ZERO)
	_check(bool(clamped.get("ok", false)) and bool(clamped.get("clamped", false)), "obstacle clicks should clamp to a nearby walkable cell")
	_check(obstacle_grid.is_world_point_clear(clamped["point"]), "clamped destination must be walkable")
	_check(Vector2(-4, 0).distance_to(clamped["point"]) < 4.0, "clamped destination must remain within the configured click radius")
	var barrier: Array[Dictionary] = [{ "kind": "aabb", "center": Vector2.ZERO, "half_extents": Vector2(0.3, 8.0) }]
	var split_grid := _grid(barrier)
	var unreachable: Dictionary = split_grid.resolve_destination(Vector2(-4, 0), Vector2(4, 0))
	_check(not bool(unreachable.get("ok", false)) and unreachable.get("reason") == "unreachable", "disconnected navigation components should reject destination")
	_check(not bool(split_grid.find_path(Vector2(-4, 0), Vector2(4, 0)).get("ok", false)), "A* should not cross disconnected components")
	var nearby_unreachable: Dictionary = split_grid.resolve_destination(Vector2(-1.1, 0), Vector2(1.1, 0))
	_check(not bool(nearby_unreachable.get("ok", false)), "a walkable but disconnected destination must not be silently clamped into another region")

func _test_movement_arrival_and_invalid_retarget() -> void:
	var grid := _grid()
	var movement := PlanarMovementState.new()
	movement.initialize(Vector2(-4, 0))
	_check(movement.retarget(grid, Vector2(3, 0), false) == "replanned", "short click should establish a route")
	var valid_destination: Vector2 = movement.final_destination
	_check(movement.retarget(grid, Vector2(20, 0), true) == "ignored", "out-of-bounds held cursor samples should be ignored")
	_check(movement.final_destination == valid_destination, "invalid cursor sample must preserve the previous valid destination")
	var outcome: String = "moving"
	for _frame: int in range(240):
		outcome = movement.step(1.0 / 60.0, grid)
		if outcome == "arrived":
			break
	_check(outcome == "arrived", "movement should complete within the bounded simulation")
	_check(movement.phase == PlanarMovementState.Phase.IDLE and movement.position.is_equal_approx(Vector2(3, 0)), "arrival should snap exactly to destination and become idle")
	_check(movement.current_speed == 0.0 and not movement.has_destination, "arrival should clear speed and destination state")


func _test_same_cell_path_uses_typed_waypoints() -> void:
	var grid: NavGrid2D = _grid()
	var movement: PlanarMovementState = PlanarMovementState.new()
	movement.initialize(Vector2.ZERO)
	var result: String = movement.retarget(grid, Vector2(0.2, 0.2), false)
	_check(result == "replanned", "same-cell click farther than arrival tolerance should produce a direct route")
	_check(movement.waypoints.size() == 1 and movement.waypoints[0] == Vector2(0.2, 0.2), "same-cell direct path should be converted into typed Vector2 waypoints")

func _test_retarget_throttling_and_reversal() -> void:
	var grid := _grid()
	var movement := PlanarMovementState.new()
	movement.initialize(Vector2(-4, -4))
	_check(movement.retarget(grid, Vector2(5, 5), false) == "replanned", "initial route should use A*")
	_check(movement.retarget(grid, Vector2(5.05, 5.05), true) == "skipped", "small same-cell cursor changes should be throttled")
	_check(movement.retarget(grid, Vector2(5.2, 5.2), true) == "same_cell", "same-cell line-of-sight retarget should avoid A*")
	movement.initialize(Vector2.ZERO)
	_check(movement.retarget(grid, Vector2(6, 0), false) == "replanned", "eastward route should initialize")
	for _frame: int in range(20):
		movement.step(1.0 / 60.0, grid)
	_check(movement.current_speed > 1.0, "movement should accelerate along its active segment")
	_check(movement.retarget(grid, Vector2(-6, 0), false) == "replanned", "reverse destination should replace route")
	_check(movement.current_speed == 0.0, "180-degree retarget must immediately discard opposing scalar speed")
	var before: Vector2 = movement.position
	movement.step(1.0 / 60.0, grid)
	_check(movement.position.x < before.x and absf(movement.position.y - before.y) < 0.00001, "reversal should move immediately without lateral drift")
	movement.initialize(Vector2.ZERO)
	movement.retarget(grid, Vector2(0, 5), false)
	for _turn_frame: int in range(15):
		movement.step(1.0 / 60.0, grid)
	_check(absf(absf(movement.facing_yaw) - PI) < 0.05, "positive-Z travel should face away from Godot's default negative-Z forward axis")

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("M3 navigation failure: " + message)
