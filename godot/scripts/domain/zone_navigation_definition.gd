class_name ZoneNavigationDefinitionResource
extends Resource

## Authored planar navigation geometry for one zone. Coordinates are world X/Z.

@export var bounds_min: Vector2 = Vector2(-32.0, -32.0)
@export var bounds_max: Vector2 = Vector2(32.0, 32.0)
@export var cell_size: float = 0.5
@export var agent_radius: float = 0.45
@export var max_click_clamp_radius: float = 4.0
@export var obstacles: Array[Dictionary] = []

func validate() -> PackedStringArray:
	var issues := PackedStringArray()
	if not bounds_min.is_finite() or not bounds_max.is_finite() or bounds_max.x <= bounds_min.x or bounds_max.y <= bounds_min.y:
		issues.append("zone_navigation_invalid_bounds")
	if not is_finite(cell_size) or cell_size <= 0.0:
		issues.append("zone_navigation_invalid_cell_size")
	if not is_finite(agent_radius) or agent_radius < 0.0:
		issues.append("zone_navigation_invalid_agent_radius")
	if not is_finite(max_click_clamp_radius) or max_click_clamp_radius < 0.0:
		issues.append("zone_navigation_invalid_click_clamp_radius")
	if issues.is_empty():
		var grid_width: float = (bounds_max.x - bounds_min.x) / cell_size
		var grid_height: float = (bounds_max.y - bounds_min.y) / cell_size
		if not is_equal_approx(grid_width, roundf(grid_width)) or not is_equal_approx(grid_height, roundf(grid_height)) or grid_width * grid_height > 65536.0:
			issues.append("zone_navigation_grid_dimensions_invalid")
	for index: int in range(obstacles.size()):
		var obstacle: Dictionary = obstacles[index]
		var kind: String = str(obstacle.get("kind", ""))
		var expected_keys: Array = ["kind", "center", "radius"] if kind == "circle" else ["kind", "center", "half_extents"] if kind == "aabb" else []
		var keys: Array = obstacle.keys()
		keys.sort()
		expected_keys.sort()
		if expected_keys.is_empty() or keys != expected_keys:
			issues.append("zone_navigation_obstacle_shape_invalid:%d" % index)
			continue
		if not obstacle["center"] is Vector2 or not (obstacle["center"] as Vector2).is_finite():
			issues.append("zone_navigation_obstacle_center_invalid:%d" % index)
		if kind == "circle":
			if typeof(obstacle["radius"]) not in [TYPE_INT, TYPE_FLOAT] or not is_finite(float(obstacle["radius"])) or float(obstacle["radius"]) < 0.0:
				issues.append("zone_navigation_obstacle_radius_invalid:%d" % index)
		else:
			if not obstacle["half_extents"] is Vector2 or not (obstacle["half_extents"] as Vector2).is_finite() or (obstacle["half_extents"] as Vector2).x < 0.0 or (obstacle["half_extents"] as Vector2).y < 0.0:
				issues.append("zone_navigation_obstacle_extents_invalid:%d" % index)
	issues.sort()
	return issues
