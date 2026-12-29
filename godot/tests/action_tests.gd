extends SceneTree

const NavGrid2D = preload("res://scripts/domain/nav_grid_2d.gd")

var _assertions: int = 0
var _failures: int = 0

func _initialize() -> void:
	_test_baseline_skill_catalog()
	_test_action_phase_lifecycle()
	_test_cooldowns_and_speed_scaling()
	_test_interrupt_matrix()
	_test_grid_validated_evade()
	print("Godot M5 action/skill tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_baseline_skill_catalog() -> void:
	var catalog: Dictionary = SkillCatalog.build_baseline()
	_check(bool(catalog.get("ok", false)), "four baseline Rust skills should validate in the Godot catalog")
	var skills: Dictionary = catalog.get("skills", {})
	_check(skills.size() == 4, "baseline catalog should contain exactly four skills")
	for skill_id: String in ["skill.basic_strike", "skill.heavy_strike", "skill.area_burst", "skill.evade"]:
		_check(skills.has(skill_id), "baseline catalog should include " + skill_id)
		_check((skills[skill_id] as SkillDefinitionResource).validate().is_empty(), "baseline definition should validate: " + skill_id)
	var evade: SkillDefinitionResource = skills["skill.evade"]
	_check(evade.active_movement == SkillDefinitionResource.MovementPolicy.MOVEMENT_PRODUCING, "Evade should produce movement only during Active")
	_check(not evade.evade_grants_invulnerability, "baseline Evade must not grant automatic invulnerability")

func _test_action_phase_lifecycle() -> void:
	var skills: Dictionary = SkillCatalog.build_baseline()["skills"]
	var basic: SkillDefinitionResource = skills["skill.basic_strike"]
	var runtime: ActionRuntime = ActionRuntime.new()
	var target: Dictionary = {"facing_yaw": 1.2, "target_point": Vector2(2, 0), "target_id": "enemy.ashen_stalker"}
	var started: Dictionary = runtime.try_begin_action(basic, null, ActionRuntime.InterruptReason.SKILL_REPLACE, target)
	_check(bool(started["ok"]) and runtime.phase == ActionRuntime.Phase.WINDUP, "Basic Strike should begin in Windup")
	_check(runtime.committed_target == target, "action should snapshot committed targeting at begin")
	var windup: Dictionary = runtime.tick(0.05, 1.0, basic)
	_check(runtime.phase == ActionRuntime.Phase.WINDUP and not bool(windup["resolve_strike_window"]), "windup should not resolve a strike early")
	runtime.tick(0.05, 1.0, basic)
	runtime.tick(0.05, 1.0, basic)
	var active: Dictionary = runtime.tick(0.05, 1.0, basic)
	_check(runtime.phase == ActionRuntime.Phase.ACTIVE and bool(active["entered_active"]), "windup expiry should enter Active")
	_check(bool(active["resolve_strike_window"]) and runtime.has_resolved_active_window, "active window should resolve exactly once on entry")
	var active_tick: Dictionary = runtime.tick(0.05, 1.0, basic)
	_check(not bool(active_tick["resolve_strike_window"]), "active window must not resolve twice")
	var recovery: Dictionary = runtime.tick(0.05, 1.0, basic)
	_check(runtime.phase == ActionRuntime.Phase.RECOVERY and bool(recovery["entered_recovery"]), "active expiry should enter Recovery")
	for _frame: int in range(5):
		runtime.tick(0.05, 1.0, basic)
	_check(runtime.phase == ActionRuntime.Phase.COMPLETED, "recovery expiry should complete the action")
	runtime.tick(0.016, 1.0, basic)
	_check(runtime.phase == ActionRuntime.Phase.IDLE and runtime.active_skill_id.is_empty(), "completed action should reset to Idle on the next tick")
	_check(runtime.committed_target.is_empty(), "completed action should clear committed target")

func _test_cooldowns_and_speed_scaling() -> void:
	var skills: Dictionary = SkillCatalog.build_baseline()["skills"]
	var heavy: SkillDefinitionResource = skills["skill.heavy_strike"]
	var evade: SkillDefinitionResource = skills["skill.evade"]
	var runtime: ActionRuntime = ActionRuntime.new()
	var target: Dictionary = {"facing_yaw": 0.0, "target_point": Vector2(0, -2)}
	_check(bool(runtime.try_begin_action(heavy, null, ActionRuntime.InterruptReason.SKILL_REPLACE, target)["ok"]), "Heavy Strike should start")
	_check(is_equal_approx(runtime.cooldown_remaining(heavy.content_id), 0.0), "Heavy Strike cooldown should begin at Active by default")
	for _frame: int in range(9):
		runtime.tick(0.05, 1.0, heavy)
	_check(runtime.phase == ActionRuntime.Phase.ACTIVE, "Heavy Strike should enter Active after its authored windup")
	_check(runtime.cooldown_remaining(heavy.content_id) > 1.0, "Heavy Strike cooldown should start on Active entry")
	var before: float = runtime.phase_remaining
	runtime.tick(0.05, 0.5, heavy)
	_check(runtime.phase_remaining < before, "action speed multiplier should scale action phase progression")
	var cooldown_before: float = runtime.cooldown_remaining(heavy.content_id)
	runtime.tick(0.05, 0.5, heavy)
	_check(runtime.cooldown_remaining(heavy.content_id) < cooldown_before, "cooldowns should tick in real time independently of action speed")
	var second: Dictionary = runtime.try_begin_action(heavy, heavy, ActionRuntime.InterruptReason.SKILL_REPLACE, target)
	_check(not bool(second["ok"]) and second["error"] == "skill_on_cooldown", "cooldown should reject a repeated Heavy Strike")
	runtime.reset_all()
	var evade_start: Dictionary = runtime.try_begin_action(evade, null, ActionRuntime.InterruptReason.EVADE, target)
	_check(bool(evade_start["ok"]) and runtime.phase == ActionRuntime.Phase.WINDUP, "Evade should start and its cooldown should begin immediately")
	_check(runtime.cooldown_remaining(evade.content_id) > 1.0, "Evade cooldown should start at action begin")

func _test_interrupt_matrix() -> void:
	var skills: Dictionary = SkillCatalog.build_baseline()["skills"]
	var basic: SkillDefinitionResource = skills["skill.basic_strike"]
	var heavy: SkillDefinitionResource = skills["skill.heavy_strike"]
	var target: Dictionary = {"facing_yaw": 0.0, "target_point": Vector2(0, -1)}
	var runtime: ActionRuntime = ActionRuntime.new()
	runtime.try_begin_action(heavy, null, ActionRuntime.InterruptReason.SKILL_REPLACE, target)
	_check(not runtime.can_interrupt(heavy, ActionRuntime.InterruptReason.PLAYER_MOVE), "Heavy Strike windup should ignore movement cancellation")
	_check(runtime.can_interrupt(heavy, ActionRuntime.InterruptReason.EVADE), "Heavy Strike windup should allow Evade cancellation")
	_check(not runtime.can_interrupt(heavy, ActionRuntime.InterruptReason.SKILL_REPLACE), "Heavy Strike windup should reject skill replacement")
	_check(runtime.can_interrupt(heavy, ActionRuntime.InterruptReason.COMBATANT_DIED), "death must always interrupt an action")
	_check(runtime.try_interrupt(heavy, ActionRuntime.InterruptReason.EVADE), "allowed Evade should interrupt Heavy Strike windup")
	_check(runtime.phase == ActionRuntime.Phase.INTERRUPTED and runtime.committed_target.is_empty(), "interruption should clear committed target")
	runtime.tick(0.016, 1.0, heavy)
	runtime.try_begin_action(basic, null, ActionRuntime.InterruptReason.SKILL_REPLACE, target)
	for _frame: int in range(6): runtime.tick(0.05, 1.0, basic)
	_check(runtime.phase == ActionRuntime.Phase.RECOVERY, "Basic Strike should reach recovery")
	_check(runtime.can_interrupt(basic, ActionRuntime.InterruptReason.PLAYER_MOVE), "Basic Strike recovery should allow movement cancellation")
	_check(not runtime.can_interrupt(basic, ActionRuntime.InterruptReason.INCOMING_DAMAGE), "non-lethal incoming damage should not interrupt recovery")

func _test_grid_validated_evade() -> void:
	var grid: NavGrid2D = NavGrid2D.new()
	var obstacles: Array[Dictionary] = [{"kind": "circle", "center": Vector2.ZERO, "radius": 1.35}]
	var built: Dictionary = grid.build(Vector2(-16, -16), Vector2(16, 16), 0.5, 0.45, 4.0, obstacles)
	_check(bool(built.get("ok", false)), "Evade test navigation grid should build")
	var plan: Dictionary = EvadeRuntime.compute_plan(grid, Vector2(0, 4), Vector2(1, 0), 4.2)
	_check(bool(plan.get("ok", false)) and is_equal_approx(float(plan["planned_distance"]), 4.2), "open-space Evade should plan full requested distance")
	var runtime: EvadeRuntime = EvadeRuntime.new()
	_check(runtime.initialize(plan, 0.22, false), "Evade runtime should initialize from valid plan")
	var position: Vector2 = Vector2(0, 4)
	for _frame: int in range(20):
		position = runtime.step(position, 1.0 / 60.0, grid)
		_check(grid.is_world_point_clear(position), "Evade movement must remain inside walkable geometry")
	_check(position.distance_to(Vector2(4.2, 4)) < 0.001, "Evade should finish at its committed endpoint")
	var blocked: Dictionary = EvadeRuntime.compute_plan(grid, Vector2(0, 0), Vector2.RIGHT, 4.2)
	_check(not bool(blocked.get("ok", false)) and is_equal_approx(float(blocked["planned_distance"]), 0.0), "Evade from blocked origin must fail closed")
	var obstacle_plan: Dictionary = EvadeRuntime.compute_plan(grid, Vector2(0, 3), Vector2(0, -1), 6.0)
	_check(float(obstacle_plan["planned_distance"]) < 2.0 and grid.is_world_point_clear(obstacle_plan["end"]), "Evade should stop before obstacles instead of crossing them")

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
