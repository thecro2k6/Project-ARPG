class_name EnemyCombatRuntime
extends RefCounted

## Deterministic enemy aggro, leash, telegraph, committed strike and recovery state.

enum State { IDLE, CHASING, TELEGRAPHING, ATTACKING, RECOVERY, RETURNING, DEAD }

const MAX_STEP_DELTA: float = 0.05
const ARRIVAL_DISTANCE: float = 0.45

var state: State = State.IDLE
var home_position: Vector2 = Vector2.ZERO
var phase_remaining: float = 0.0
var cooldown_remaining: float = 0.0
var committed_origin: Vector2 = Vector2.ZERO
var committed_yaw: float = 0.0
var committed_shape: int = CombatTargeting.Shape.MELEE_SECTOR
var committed_range: float = 1.9
var committed_secondary: float = deg_to_rad(55.0)
var has_resolved_strike: bool = false

func initialize(home: Vector2, initial_shape: int = CombatTargeting.Shape.MELEE_SECTOR, range_value: float = 1.9, secondary_value: float = deg_to_rad(55.0)) -> bool:
	if not home.is_finite() or not CombatTargeting.validate_shape(initial_shape, range_value, secondary_value):
		return false
	home_position = home
	committed_origin = home
	committed_shape = initial_shape
	committed_range = range_value
	committed_secondary = secondary_value
	return true

func mark_dead() -> void:
	state = State.DEAD
	phase_remaining = 0.0
	cooldown_remaining = 0.0
	has_resolved_strike = false

func step_lifecycle(delta: float, enemy_alive: bool, enemy_position: Vector2, enemy_yaw: float, player_alive: bool, player_position: Vector2, config: EnemyDefinitionResource) -> Dictionary:
	var before: State = state
	var outcome: Dictionary = {"state_before": before, "state_after": before, "entered_telegraph": false, "resolve_strike": false}
	if not enemy_alive or state == State.DEAD:
		mark_dead()
		outcome["state_after"] = state
		return outcome
	if config == null or not config.validate().is_empty():
		outcome["error"] = "invalid_enemy_config"
		return outcome
	var dt: float = clampf(delta, 0.0, MAX_STEP_DELTA) if is_finite(delta) and delta > 0.0 else 0.0
	if dt > 0.0 and cooldown_remaining > 0.0:
		cooldown_remaining = maxf(cooldown_remaining - dt, 0.0)
	if not player_alive or not enemy_position.is_finite() or not player_position.is_finite():
		if state != State.IDLE and state != State.RETURNING:
			phase_remaining = 0.0
			has_resolved_strike = false
			state = State.IDLE if enemy_position.distance_to(home_position) <= ARRIVAL_DISTANCE else State.RETURNING
		outcome["state_after"] = state
		return outcome
	var distance_to_player: float = enemy_position.distance_to(player_position)
	var distance_from_home: float = enemy_position.distance_to(home_position)
	match state:
		State.IDLE:
			if distance_to_player <= config.aggro_radius:
				if distance_to_player <= config.trigger_range and cooldown_remaining <= 0.0:
					_begin_telegraph(enemy_position, player_position, enemy_yaw, config)
					outcome["entered_telegraph"] = true
				else:
					state = State.CHASING
		State.CHASING:
			if distance_from_home > config.leash_radius or distance_to_player > config.leash_radius:
				state = State.RETURNING
			elif distance_to_player <= config.trigger_range and cooldown_remaining <= 0.0:
				_begin_telegraph(enemy_position, player_position, enemy_yaw, config)
				outcome["entered_telegraph"] = true
		State.RETURNING:
			if distance_to_player <= config.aggro_radius and distance_from_home <= config.leash_radius * 0.75:
				state = State.CHASING
			elif distance_from_home <= ARRIVAL_DISTANCE:
				state = State.IDLE
		State.TELEGRAPHING:
			if dt > 0.0:
				phase_remaining = maxf(phase_remaining - dt, 0.0)
				if phase_remaining <= 0.0:
					state = State.ATTACKING
					phase_remaining = config.active_seconds
					if not has_resolved_strike:
						has_resolved_strike = true
						outcome["resolve_strike"] = true
		State.ATTACKING:
			if dt > 0.0:
				phase_remaining = maxf(phase_remaining - dt, 0.0)
				if phase_remaining <= 0.0:
					cooldown_remaining = config.cooldown_seconds
					if config.recovery_seconds > 0.0:
						state = State.RECOVERY
						phase_remaining = config.recovery_seconds
					else:
						state = State.CHASING
		State.RECOVERY:
			if dt > 0.0:
				phase_remaining = maxf(phase_remaining - dt, 0.0)
				if phase_remaining <= 0.0:
					state = State.RETURNING if distance_from_home > config.leash_radius or distance_to_player > config.leash_radius else State.CHASING
	outcome["state_after"] = state
	return outcome

func committed_strike_hits_target(target_position: Vector2, target_radius: float, target_invulnerable: bool) -> bool:
	if target_invulnerable:
		return false
	return CombatTargeting.shape_hits_target(committed_origin, committed_yaw, target_position, target_radius, committed_shape, committed_range, committed_secondary)

func _begin_telegraph(enemy_position: Vector2, player_position: Vector2, fallback_yaw: float, config: EnemyDefinitionResource) -> void:
	state = State.TELEGRAPHING
	phase_remaining = config.telegraph_seconds
	committed_origin = enemy_position
	committed_yaw = CombatTargeting.yaw_toward_point(enemy_position, player_position, fallback_yaw)
	committed_shape = config.attack_shape
	committed_range = config.attack_range
	committed_secondary = config.attack_secondary
	has_resolved_strike = false
