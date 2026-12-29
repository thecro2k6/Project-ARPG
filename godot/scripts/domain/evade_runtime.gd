class_name EvadeRuntime
extends RefCounted

## Continuous grid-validated displacement plan and progress for the defensive Evade action.

const MAX_STEP_DT: float = 0.05

var direction: Vector2 = Vector2.ZERO
var start: Vector2 = Vector2.ZERO
var end: Vector2 = Vector2.ZERO
var planned_distance: float = 0.0
var active_duration: float = 0.01
var elapsed: float = 0.0
var grants_invulnerability: bool = false

static func compute_plan(grid: NavGrid2D, origin: Vector2, requested_direction: Vector2, requested_distance: float) -> Dictionary:
	var normalized: Vector2 = CombatTargeting.normalize_planar(requested_direction)
	if normalized == Vector2.ZERO:
		normalized = Vector2(0.0, -1.0)
	if grid == null or not origin.is_finite() or not is_finite(requested_distance) or requested_distance <= 0.0 or not grid.is_world_point_clear(origin):
		return {"ok": false, "direction": normalized, "start": origin, "end": origin, "planned_distance": 0.0}
	var step_length: float = clampf(grid.cell_size * 0.2, 0.05, 0.125)
	var steps: int = maxi(1, ceili(requested_distance / step_length))
	var last_clear: Vector2 = origin
	var travelled: float = 0.0
	for index: int in range(1, steps + 1):
		var distance: float = minf(float(index) * step_length, requested_distance)
		var candidate: Vector2 = origin + normalized * distance
		if not grid.is_world_point_clear(candidate) or not grid.is_world_segment_clear(last_clear, candidate):
			break
		last_clear = candidate
		travelled = distance
	return {"ok": true, "direction": normalized, "start": origin, "end": last_clear, "planned_distance": travelled}

func initialize(plan: Dictionary, duration: float, invulnerable: bool) -> bool:
	if not bool(plan.get("ok", false)) or not is_finite(duration) or duration <= 0.0:
		return false
	direction = plan["direction"]
	start = plan["start"]
	end = plan["end"]
	planned_distance = float(plan["planned_distance"])
	active_duration = duration
	elapsed = 0.0
	grants_invulnerability = invulnerable
	return true

func step(current_position: Vector2, delta: float, grid: NavGrid2D) -> Vector2:
	if not current_position.is_finite() or grid == null:
		return start
	var dt: float = clampf(delta, 0.0, MAX_STEP_DT) if is_finite(delta) and delta > 0.0 else 0.0
	elapsed = minf(elapsed + dt, active_duration)
	if dt <= 0.0 or planned_distance <= 0.00001:
		return current_position
	var progress: float = clampf(elapsed / active_duration, 0.0, 1.0)
	var candidate: Vector2 = start.lerp(end, progress)
	if grid.is_world_point_clear(candidate) and grid.is_world_segment_clear(current_position, candidate):
		return candidate
	return current_position
