class_name NavGrid2D
extends RefCounted

## Deterministic row-major planar grid with agent-radius obstacle inflation.
## Coordinates are world metres on X/Z; authored obstacle dictionaries are:
## {"kind":"circle","center":Vector2,"radius":float} or
## {"kind":"aabb","center":Vector2,"half_extents":Vector2}.

const CARDINAL_COST: int = 1000
const DIAGONAL_COST: int = 1414

var min_x: float
var min_z: float
var width: int
var height: int
var cell_size: float
var agent_radius: float
var max_click_clamp_radius: float
var _obstacles: Array[Dictionary] = []
var _walkable: PackedByteArray = PackedByteArray()
var _components: PackedInt32Array = PackedInt32Array()

func build(bounds_min: Vector2, bounds_max: Vector2, cell_size_value: float, agent_radius_value: float, clamp_radius: float, obstacles: Array[Dictionary]) -> Dictionary:
	if not bounds_min.is_finite() or not bounds_max.is_finite() or not is_finite(cell_size_value) or cell_size_value <= 0.0:
		return {"ok": false, "error": "invalid_grid_bounds_or_cell_size"}
	if bounds_max.x <= bounds_min.x or bounds_max.y <= bounds_min.y or not is_finite(agent_radius_value) or agent_radius_value < 0.0 or not is_finite(clamp_radius) or clamp_radius < 0.0:
		return {"ok": false, "error": "invalid_grid_dimensions_or_radii"}
	min_x = bounds_min.x
	min_z = bounds_min.y
	cell_size = cell_size_value
	agent_radius = agent_radius_value
	max_click_clamp_radius = clamp_radius
	var exact_width: float = (bounds_max.x - bounds_min.x) / cell_size
	var exact_height: float = (bounds_max.y - bounds_min.y) / cell_size
	if not is_equal_approx(exact_width, roundf(exact_width)) or not is_equal_approx(exact_height, roundf(exact_height)):
		return {"ok": false, "error": "bounds_must_align_to_cell_size"}
	if exact_width < 1.0 or exact_height < 1.0 or exact_width * exact_height > 65536.0:
		return {"ok": false, "error": "grid_dimensions_out_of_range"}
	width = roundi(exact_width)
	height = roundi(exact_height)
	if width < 1 or height < 1 or width * height > 65536:
		return {"ok": false, "error": "grid_dimensions_out_of_range"}
	_obstacles.clear()
	for obstacle: Dictionary in obstacles:
		var kind: String = str(obstacle.get("kind", ""))
		if typeof(obstacle.get("center", null)) != TYPE_VECTOR2:
			return {"ok": false, "error": "invalid_obstacle_center_type"}
		var center: Vector2 = obstacle["center"]
		if not center.is_finite():
			return {"ok": false, "error": "invalid_obstacle_center"}
		if kind == "circle":
			var radius: float = float(obstacle.get("radius", -1.0))
			if not is_finite(radius) or radius < 0.0:
				return {"ok": false, "error": "invalid_circle_radius"}
		elif kind == "aabb":
			if typeof(obstacle.get("half_extents", null)) != TYPE_VECTOR2:
				return {"ok": false, "error": "invalid_aabb_half_extents_type"}
			var half_extents: Vector2 = obstacle["half_extents"]
			if not half_extents.is_finite() or half_extents.x < 0.0 or half_extents.y < 0.0:
				return {"ok": false, "error": "invalid_aabb_half_extents"}
		else:
			return {"ok": false, "error": "unknown_obstacle_kind"}
		_obstacles.append(obstacle.duplicate(true))
	_walkable.resize(width * height)
	_walkable.fill(1)
	for z: int in range(height):
		for x: int in range(width):
			var index: int = z * width + x
			var point: Vector2 = cell_center(Vector2i(x, z))
			for shape: Dictionary in _obstacles:
				if _contains_inflated(shape, point):
					_walkable[index] = 0
					break
	_build_components()
	return {"ok": true, "width": width, "height": height, "walkable_cells": _count_walkable()}

func contains_world(point: Vector2) -> bool:
	return point.is_finite() and point.x >= min_x and point.x <= min_x + width * cell_size and point.y >= min_z and point.y <= min_z + height * cell_size

func world_to_cell(point: Vector2) -> Vector2i:
	if not contains_world(point):
		return Vector2i(-1, -1)
	return Vector2i(clampi(floori((point.x - min_x) / cell_size), 0, width - 1), clampi(floori((point.y - min_z) / cell_size), 0, height - 1))

func cell_center(cell: Vector2i) -> Vector2:
	return Vector2(min_x + (float(cell.x) + 0.5) * cell_size, min_z + (float(cell.y) + 0.5) * cell_size)

func is_cell_walkable(cell: Vector2i) -> bool:
	return _inside_cell(cell) and _walkable[cell.y * width + cell.x] == 1

func is_world_point_clear(point: Vector2) -> bool:
	if not contains_world(point):
		return false
	var cell: Vector2i = world_to_cell(point)
	if not is_cell_walkable(cell):
		return false
	for shape: Dictionary in _obstacles:
		if _contains_inflated(shape, point):
			return false
	return true

func resolve_destination(start: Vector2, requested: Vector2) -> Dictionary:
	if not contains_world(requested) or not contains_world(start):
		return {"ok": false, "reason": "out_of_bounds"}
	var start_cell: Vector2i = _nearest_walkable_start(world_to_cell(start))
	if start_cell.x < 0:
		return {"ok": false, "reason": "invalid_start"}
	var start_component: int = _components[start_cell.y * width + start_cell.x]
	var requested_cell: Vector2i = world_to_cell(requested)
	if is_cell_walkable(requested_cell):
		if _components[requested_cell.y * width + requested_cell.x] != start_component:
			return {"ok": false, "reason": "unreachable"}
		if is_world_point_clear(requested):
			return {"ok": true, "point": requested, "cell": requested_cell, "clamped": false}
	var best_distance: float = INF
	var best_index: int = 2147483647
	var best_cell: Vector2i = Vector2i(-1, -1)
	var limit_sq: float = max_click_clamp_radius * max_click_clamp_radius
	for z: int in range(height):
		for x: int in range(width):
			var cell := Vector2i(x, z)
			var index: int = z * width + x
			if _components[index] != start_component or _walkable[index] == 0:
				continue
			var center: Vector2 = cell_center(cell)
			if not is_world_point_clear(center):
				continue
			var distance_sq: float = center.distance_squared_to(requested)
			if distance_sq > limit_sq:
				continue
			if distance_sq < best_distance or (is_equal_approx(distance_sq, best_distance) and index < best_index):
				best_distance = distance_sq
				best_index = index
				best_cell = cell
	if best_cell.x < 0:
		return {"ok": false, "reason": "unreachable"}
	return {"ok": true, "point": cell_center(best_cell), "cell": best_cell, "clamped": true}

func find_path(start: Vector2, goal: Vector2) -> Dictionary:
	if not is_world_point_clear(start) or not is_world_point_clear(goal):
		return {"ok": false, "path": []}
	var start_cell: Vector2i = _nearest_walkable_start(world_to_cell(start))
	var goal_cell: Vector2i = world_to_cell(goal)
	if start_cell.x < 0 or not is_cell_walkable(goal_cell):
		return {"ok": false, "path": []}
	var start_index: int = start_cell.y * width + start_cell.x
	var goal_index: int = goal_cell.y * width + goal_cell.x
	if _components[start_index] != _components[goal_index]:
		return {"ok": false, "path": []}
	if start_index == goal_index:
		return {"ok": true, "path": [goal]} if has_line_of_sight(start, goal) else {"ok": false, "path": []}
	var count: int = width * height
	var g_cost := PackedInt32Array()
	g_cost.resize(count)
	g_cost.fill(2147483647)
	var parents := PackedInt32Array()
	parents.resize(count)
	parents.fill(-1)
	var closed := PackedByteArray()
	closed.resize(count)
	closed.fill(0)
	var heap: Array[Vector3i] = []
	g_cost[start_index] = 0
	_heap_push(heap, Vector3i(_heuristic(start_cell, goal_cell), _heuristic(start_cell, goal_cell), start_index))
	var offsets: Array[Vector2i] = [Vector2i(-1,-1), Vector2i(0,-1), Vector2i(1,-1), Vector2i(-1,0), Vector2i(1,0), Vector2i(-1,1), Vector2i(0,1), Vector2i(1,1)]
	while not heap.is_empty():
		var entry: Vector3i = _heap_pop(heap)
		var current_index: int = entry.z
		if closed[current_index] == 1:
			continue
		closed[current_index] = 1
		if current_index == goal_index:
			break
		var current := Vector2i(current_index % width, current_index / width)
		for offset: Vector2i in offsets:
			var next := current + offset
			if not is_cell_walkable(next):
				continue
			if offset.x != 0 and offset.y != 0 and (not is_cell_walkable(current + Vector2i(offset.x, 0)) or not is_cell_walkable(current + Vector2i(0, offset.y))):
				continue
			var next_index: int = next.y * width + next.x
			if closed[next_index] == 1:
				continue
			var step_cost: int = DIAGONAL_COST if offset.x != 0 and offset.y != 0 else CARDINAL_COST
			var tentative: int = g_cost[current_index] + step_cost
			if tentative < g_cost[next_index]:
				g_cost[next_index] = tentative
				parents[next_index] = current_index
				var h: int = _heuristic(next, goal_cell)
				_heap_push(heap, Vector3i(tentative + h, h, next_index))
	if parents[goal_index] < 0:
		return {"ok": false, "path": []}
	var reverse_cells: Array[Vector2i] = []
	var cursor: int = goal_index
	while cursor != start_index and cursor >= 0:
		reverse_cells.append(Vector2i(cursor % width, cursor / width))
		cursor = parents[cursor]
	reverse_cells.reverse()
	var raw: Array[Vector2] = []
	for cell: Vector2i in reverse_cells:
		raw.append(cell_center(cell))
	if not raw.is_empty():
		raw[raw.size() - 1] = goal
	return {"ok": true, "path": _smooth_path(start, raw)}

func has_line_of_sight(from_point: Vector2, to_point: Vector2) -> bool:
	if not contains_world(from_point) or not contains_world(to_point) or not is_world_point_clear(from_point):
		return false
	var a: Vector2i = world_to_cell(from_point)
	var b: Vector2i = world_to_cell(to_point)
	var dx: int = abs(b.x - a.x)
	var dz: int = abs(b.y - a.y)
	var sx: int = 1 if b.x > a.x else -1
	var sz: int = 1 if b.y > a.y else -1
	var x: int = a.x
	var z: int = a.y
	var ix: int = 0
	var iz: int = 0
	while ix < dx or iz < dz:
		var lhs: int = (1 + 2 * ix) * dz
		var rhs: int = (1 + 2 * iz) * dx
		if lhs == rhs:
			if dx > 0 and dz > 0 and (not is_cell_walkable(Vector2i(x + sx, z)) or not is_cell_walkable(Vector2i(x, z + sz))):
				return false
			x += sx
			z += sz
			ix += 1
			iz += 1
		elif lhs < rhs:
			x += sx
			ix += 1
		else:
			z += sz
			iz += 1
		if not is_cell_walkable(Vector2i(x, z)):
			return false
	var segment: Vector2 = to_point - from_point
	var distance: float = segment.length()
	var sample_count: int = maxi(1, ceili(distance / maxf(cell_size * 0.25, 0.05)))
	for sample_index: int in range(1, sample_count):
		var sample: Vector2 = from_point + segment * (float(sample_index) / float(sample_count))
		if not is_world_point_clear(sample):
			return false
	return is_world_point_clear(to_point)

func is_world_segment_clear(from_point: Vector2, to_point: Vector2) -> bool:
	return has_line_of_sight(from_point, to_point) and is_world_point_clear(to_point)

func _smooth_path(start: Vector2, raw: Array[Vector2]) -> Array[Vector2]:
	var result: Array[Vector2] = []
	var anchor: Vector2 = start
	var index: int = 0
	while index < raw.size():
		var farthest: int = index
		for candidate: int in range(raw.size() - 1, index - 1, -1):
			if has_line_of_sight(anchor, raw[candidate]):
				farthest = candidate
				break
		result.append(raw[farthest])
		anchor = raw[farthest]
		index = farthest + 1
	return result

func _contains_inflated(shape: Dictionary, point: Vector2) -> bool:
	var center: Vector2 = shape["center"]
	if shape["kind"] == "circle":
		var radius: float = float(shape["radius"]) + agent_radius
		return point.distance_squared_to(center) <= radius * radius
	var half: Vector2 = shape["half_extents"]
	var delta: Vector2 = (point - center).abs() - half
	return delta.max(Vector2.ZERO).length_squared() <= agent_radius * agent_radius

func _build_components() -> void:
	_components.resize(width * height)
	_components.fill(0)
	var component: int = 0
	var queue: Array[int] = []
	for index: int in range(width * height):
		if _walkable[index] == 0 or _components[index] != 0:
			continue
		component += 1
		_components[index] = component
		queue.clear()
		queue.append(index)
		var head: int = 0
		while head < queue.size():
			var current_index: int = queue[head]
			head += 1
			var current := Vector2i(current_index % width, current_index / width)
			for offset: Vector2i in [Vector2i(1,0), Vector2i(-1,0), Vector2i(0,1), Vector2i(0,-1)]:
				var next: Vector2i = current + offset
				if is_cell_walkable(next):
					var next_index: int = next.y * width + next.x
					if _components[next_index] == 0:
						_components[next_index] = component
						queue.append(next_index)

func _nearest_walkable_start(cell: Vector2i) -> Vector2i:
	if is_cell_walkable(cell):
		return cell
	var best := Vector2i(-1, -1)
	var best_distance: int = 2147483647
	for radius: int in range(1, 2):
		for z: int in range(maxi(0, cell.y - radius), mini(height, cell.y + radius + 1)):
			for x: int in range(maxi(0, cell.x - radius), mini(width, cell.x + radius + 1)):
				var candidate := Vector2i(x, z)
				if not is_cell_walkable(candidate):
					continue
				var distance: int = absi(x - cell.x) + absi(z - cell.y)
				if distance < best_distance:
					best = candidate
					best_distance = distance
		if best.x >= 0:
			return best
	return best

func _heuristic(a: Vector2i, b: Vector2i) -> int:
	var dx: int = absi(a.x - b.x)
	var dz: int = absi(a.y - b.y)
	var diagonal: int = mini(dx, dz)
	return diagonal * DIAGONAL_COST + (maxi(dx, dz) - diagonal) * CARDINAL_COST

func _heap_push(heap: Array[Vector3i], value: Vector3i) -> void:
	heap.append(value)
	var index: int = heap.size() - 1
	while index > 0:
		var parent: int = (index - 1) / 2
		if _heap_less(heap[parent], heap[index]):
			break
		var swap: Vector3i = heap[parent]
		heap[parent] = heap[index]
		heap[index] = swap
		index = parent

func _heap_pop(heap: Array[Vector3i]) -> Vector3i:
	var result: Vector3i = heap[0]
	var last: Vector3i = heap.pop_back()
	if heap.is_empty():
		return result
	heap[0] = last
	var index: int = 0
	while true:
		var left: int = index * 2 + 1
		var right: int = left + 1
		var smallest: int = index
		if left < heap.size() and _heap_less(heap[left], heap[smallest]):
			smallest = left
		if right < heap.size() and _heap_less(heap[right], heap[smallest]):
			smallest = right
		if smallest == index:
			break
		var swap: Vector3i = heap[index]
		heap[index] = heap[smallest]
		heap[smallest] = swap
		index = smallest
	return result

func _heap_less(a: Vector3i, b: Vector3i) -> bool:
	if a.x != b.x:
		return a.x < b.x
	if a.y != b.y:
		return a.y < b.y
	return a.z < b.z

func _inside_cell(cell: Vector2i) -> bool:
	return cell.x >= 0 and cell.y >= 0 and cell.x < width and cell.y < height

func _count_walkable() -> int:
	var total: int = 0
	for value: int in _walkable:
		total += value
	return total
