class_name PlanarMovementState
extends RefCounted

## Deterministic scalar-speed locomotion. Velocity is always aligned to the
## active path segment; retargeting cannot retain lateral/reversing momentum.

enum Phase { IDLE, MOVING }

const BASE_SPEED: float = 3.7
const ACCELERATION: float = 80.0
const DECELERATION: float = 120.0
const ARRIVAL_TOLERANCE: float = 0.10
const WAYPOINT_TOLERANCE: float = 0.15
const TURN_RATE: float = 18.0
const MAX_STEP_DT: float = 0.05
const RETARGET_THRESHOLD: float = 0.15

var position: Vector2 = Vector2.ZERO
var phase: Phase = Phase.IDLE
var current_speed: float = 0.0
var active_direction: Vector2 = Vector2.ZERO
var facing_yaw: float = 0.0
var waypoints: Array[Vector2] = []
var final_destination: Vector2 = Vector2.ZERO
var has_destination: bool = false
var target_cell: Vector2i = Vector2i(-1, -1)
var movement_speed_multiplier: float = 1.0
var action_speed_multiplier: float = 1.0

func initialize(spawn: Vector2) -> void:
	position = spawn if spawn.is_finite() else Vector2.ZERO
	stop()

func stop() -> void:
	phase = Phase.IDLE
	current_speed = 0.0
	active_direction = Vector2.ZERO
	waypoints.clear()
	has_destination = false
	target_cell = Vector2i(-1, -1)

func retarget(grid: NavGrid2D, requested: Vector2, held: bool) -> String:
	var resolution: Dictionary = grid.resolve_destination(position, requested)
	if not bool(resolution.get("ok", false)):
		return "ignored"
	var destination: Vector2 = resolution["point"]
	var cell: Vector2i = resolution["cell"]
	if position.distance_to(destination) <= ARRIVAL_TOLERANCE:
		stop()
		return "arrived"
	if held and phase == Phase.MOVING and cell == target_cell:
		if has_destination and final_destination.distance_to(destination) < RETARGET_THRESHOLD:
			return "skipped"
		var anchor: Vector2 = waypoints[waypoints.size() - 2] if waypoints.size() >= 2 else position
		if grid.has_line_of_sight(anchor, destination):
			if waypoints.is_empty():
				waypoints.append(destination)
			else:
				waypoints[waypoints.size() - 1] = destination
			final_destination = destination
			if waypoints.size() == 1:
				_reorient((destination - position).normalized())
			return "same_cell"
	var path_result: Dictionary = grid.find_path(position, destination)
	if not bool(path_result.get("ok", false)):
		return "ignored"
	var path: Array[Vector2] = []
	for waypoint: Variant in path_result["path"]:
		if waypoint is Vector2:
			path.append(waypoint as Vector2)
	if path.is_empty():
		stop()
		return "arrived"
	var new_direction: Vector2 = (path[0] - position).normalized()
	_reorient(new_direction)
	waypoints = path
	final_destination = destination
	has_destination = true
	target_cell = cell
	phase = Phase.MOVING
	return "replanned"

func step(delta: float, grid: NavGrid2D) -> String:
	if phase != Phase.MOVING or waypoints.is_empty():
		return "idle"
	if not is_finite(delta) or delta <= 0.0:
		return "moving"
	var remaining_dt: float = minf(delta, MAX_STEP_DT)
	var target_speed: float = _safe_non_negative(BASE_SPEED) * _safe_non_negative(movement_speed_multiplier) * _safe_non_negative(action_speed_multiplier)
	if not is_finite(target_speed) or target_speed <= 0.0:
		current_speed = 0.0
		return "halted"
	for _segment: int in range(waypoints.size() + 2):
		if remaining_dt <= 0.000001 or waypoints.is_empty():
			break
		var target: Vector2 = waypoints[0]
		var is_final: bool = waypoints.size() == 1
		var distance: float = position.distance_to(target)
		if not is_final and distance <= WAYPOINT_TOLERANCE:
			waypoints.pop_front()
			if not waypoints.is_empty():
				_reorient((waypoints[0] - position).normalized())
			continue
		if is_final and distance <= ARRIVAL_TOLERANCE:
			if grid.is_world_point_clear(target):
				position = target
			stop()
			return "arrived"
		var direction: Vector2 = (target - position).normalized()
		_reorient(direction)
		var desired_speed: float = target_speed
		if is_final:
			var brake_distance: float = target_speed * target_speed / (2.0 * DECELERATION)
			if distance <= brake_distance:
				desired_speed = minf(target_speed, maxf(sqrt(2.0 * DECELERATION * distance), target_speed * 0.5))
		current_speed = move_toward(current_speed, desired_speed, (ACCELERATION if desired_speed >= current_speed else DECELERATION) * remaining_dt)
		if current_speed <= 0.000001:
			break
		var step_distance: float = current_speed * remaining_dt
		if step_distance >= distance:
			if not grid.has_line_of_sight(position, target):
				current_speed = 0.0
				return "blocked"
			var consumed: float = minf(distance / current_speed, remaining_dt)
			facing_yaw = rotate_toward(facing_yaw, atan2(direction.x, -direction.y), TURN_RATE * consumed)
			position = target
			remaining_dt = maxf(0.0, remaining_dt - consumed)
			waypoints.pop_front()
			if is_final:
				stop()
				return "arrived"
			if not waypoints.is_empty():
				_reorient((waypoints[0] - position).normalized())
		else:
			var candidate: Vector2 = position + direction * step_distance
			if not grid.is_world_segment_clear(position, candidate):
				current_speed = 0.0
				return "blocked"
			facing_yaw = rotate_toward(facing_yaw, atan2(direction.x, -direction.y), TURN_RATE * remaining_dt)
			position = candidate
			remaining_dt = 0.0
			if is_final and position.distance_to(target) <= ARRIVAL_TOLERANCE:
				if grid.is_world_point_clear(target):
					position = target
				stop()
				return "arrived"
	return "moving"

func _reorient(new_direction: Vector2) -> void:
	if new_direction.length_squared() <= 0.000001:
		return
	if active_direction.length_squared() > 0.000001:
		current_speed *= maxf(0.0, active_direction.dot(new_direction))
	active_direction = new_direction

func _safe_non_negative(value: float) -> float:
	return value if is_finite(value) and value >= 0.0 else 0.0
