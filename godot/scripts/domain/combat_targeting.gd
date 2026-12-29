class_name CombatTargeting
extends RefCounted

## Pure planar aim resolution and hit-volume geometry. Yaw zero faces Godot's -Z.

enum Shape { CIRCLE, MELEE_SECTOR, MELEE_CAPSULE }

static func normalize_planar(direction: Vector2) -> Vector2:
	if not direction.is_finite() or direction.length_squared() <= 0.00000001:
		return Vector2.ZERO
	return direction.normalized()

static func yaw_to_direction(yaw: float) -> Vector2:
	if not is_finite(yaw):
		return Vector2(0.0, -1.0)
	return Vector2(sin(yaw), -cos(yaw))

static func direction_to_yaw(direction: Vector2, fallback_yaw: float = 0.0) -> float:
	var normalized: Vector2 = normalize_planar(direction)
	if normalized == Vector2.ZERO:
		return fallback_yaw if is_finite(fallback_yaw) else 0.0
	return atan2(normalized.x, -normalized.y)

static func yaw_toward_point(origin: Vector2, target: Vector2, current_yaw: float) -> float:
	return direction_to_yaw(target - origin, current_yaw)

static func resolve_aim_direction(actor: Vector2, cursor: Variant, selected_target: Variant, fallback_yaw: float) -> Vector2:
	if actor.is_finite():
		if cursor is Vector2 and cursor.is_finite():
			var cursor_direction: Vector2 = normalize_planar(cursor - actor)
			if cursor_direction != Vector2.ZERO:
				return cursor_direction
		if selected_target is Vector2 and selected_target.is_finite():
			var target_direction: Vector2 = normalize_planar(selected_target - actor)
			if target_direction != Vector2.ZERO:
				return target_direction
	return yaw_to_direction(fallback_yaw)

static func resolve_ground_target(actor: Vector2, cursor: Variant, maximum_range: float, fallback_yaw: float) -> Vector2:
	var safe_actor: Vector2 = actor if actor.is_finite() else Vector2.ZERO
	var safe_range: float = maximum_range if is_finite(maximum_range) and maximum_range > 0.0 else 0.0
	if cursor is Vector2 and cursor.is_finite():
		var offset: Vector2 = cursor - safe_actor
		if offset.length_squared() <= safe_range * safe_range:
			return cursor
		var direction: Vector2 = normalize_planar(offset)
		if direction != Vector2.ZERO:
			return safe_actor + direction * safe_range
	return safe_actor + yaw_to_direction(fallback_yaw) * minf(safe_range, 3.5)

static func validate_shape(shape: int, range_value: float, secondary_value: float) -> bool:
	if not is_finite(range_value) or range_value <= 0.0:
		return false
	match shape:
		Shape.CIRCLE:
			return true
		Shape.MELEE_SECTOR:
			return is_finite(secondary_value) and secondary_value > 0.0 and secondary_value <= PI
		Shape.MELEE_CAPSULE:
			return is_finite(secondary_value) and secondary_value > 0.0
	return false

static func shape_hits_target(origin: Vector2, facing_yaw: float, target_center: Vector2, target_radius: float, shape: int, range_value: float, secondary_value: float) -> bool:
	if not origin.is_finite() or not is_finite(facing_yaw) or not target_center.is_finite() or not is_finite(target_radius) or target_radius < 0.0 or not validate_shape(shape, range_value, secondary_value):
		return false
	var forward: Vector2 = yaw_to_direction(facing_yaw)
	match shape:
		Shape.CIRCLE:
			var reach: float = range_value + target_radius
			return origin.distance_squared_to(target_center) <= reach * reach
		Shape.MELEE_SECTOR:
			var offset: Vector2 = target_center - origin
			var distance_squared: float = offset.length_squared()
			var reach: float = range_value + target_radius
			if distance_squared > reach * reach:
				return false
			var distance: float = sqrt(distance_squared)
			if distance <= 0.25:
				return true
			return offset.dot(forward) / distance >= cos(secondary_value) - 0.0001
		Shape.MELEE_CAPSULE:
			var end: Vector2 = origin + forward * range_value
			var hit_radius: float = secondary_value + target_radius
			return _distance_point_to_segment_squared(target_center, origin, end) <= hit_radius * hit_radius
	return false

static func _distance_point_to_segment_squared(point: Vector2, start: Vector2, end: Vector2) -> float:
	var segment: Vector2 = end - start
	var length_squared: float = segment.length_squared()
	if length_squared <= 0.00000001:
		return point.distance_squared_to(start)
	var amount: float = clampf((point - start).dot(segment) / length_squared, 0.0, 1.0)
	return point.distance_squared_to(start + segment * amount)
