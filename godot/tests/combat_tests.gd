extends SceneTree

var _assertions: int = 0
var _failures: int = 0

func _initialize() -> void:
	_test_health_contract()
	_test_target_selection_is_not_an_attack()
	_test_targeting_geometry()
	_test_enemy_definition_validation()
	_test_enemy_telegraph_is_committed_and_resolves_once()
	_test_enemy_leash_death_and_player_death()
	print("Godot M4 combat tests: %d assertions, %d failures" % [_assertions, _failures])
	quit(1 if _failures > 0 else 0)

func _test_health_contract() -> void:
	_check(not bool(CombatHealth.create(0.0).get("ok", false)), "zero maximum health must be rejected")
	_check(not bool(CombatHealth.create(INF).get("ok", false)), "infinite maximum health must be rejected")
	_check(not bool(CombatHealth.from_parts(-1.0, 10.0).get("ok", false)), "negative current health must be rejected")
	_check(not bool(CombatHealth.from_parts(11.0, 10.0).get("ok", false)), "current health above maximum must be rejected")
	var created: Dictionary = CombatHealth.create(100.0)
	_check(bool(created.get("ok", false)), "valid health pool should construct")
	var health: CombatHealth = created["health"] as CombatHealth
	_check(health.is_alive() and is_equal_approx(health.fraction(), 1.0), "new health pool should be full and alive")
	var invalid: Dictionary = health.apply_damage(-1.0)
	_check(invalid["status"] == CombatHealth.STATUS_INVALID_AMOUNT and is_equal_approx(health.current, 100.0), "negative damage must not mutate health")
	var nan_result: Dictionary = health.apply_damage(NAN)
	_check(nan_result["status"] == CombatHealth.STATUS_INVALID_AMOUNT, "NaN damage must be rejected")
	var zero: Dictionary = health.apply_damage(0.0)
	_check(zero["status"] == CombatHealth.STATUS_ZERO_DAMAGE and is_equal_approx(health.current, 100.0), "zero damage must preserve health")
	var applied: Dictionary = health.apply_damage(35.0)
	_check(applied["status"] == CombatHealth.STATUS_APPLIED and is_equal_approx(applied["applied_amount"], 35.0), "positive damage should report the applied amount")
	_check(is_equal_approx(health.current, 65.0) and not bool(applied["became_dead"]), "nonlethal damage should leave bounded health")
	_check(health.reconcile_maximum(50.0) and is_equal_approx(health.current, 50.0), "lowering maximum should clamp current health without healing")
	_check(not health.reconcile_maximum(0.0) and is_equal_approx(health.maximum, 50.0), "invalid maximum update must not mutate health")
	var lethal: Dictionary = health.apply_damage(500.0)
	_check(bool(lethal["became_dead"]) and is_equal_approx(health.current, 0.0), "lethal damage should produce one death edge")
	var after_death: Dictionary = health.apply_damage(1.0)
	_check(after_death["status"] == CombatHealth.STATUS_ALREADY_DEAD and not bool(after_death["became_dead"]), "dead health must not transition to dead twice")
	health.restore_full()
	_check(health.is_alive() and is_equal_approx(health.current, 50.0), "explicit restore should restore maximum health")


func _test_target_selection_is_not_an_attack() -> void:
	var selection: CombatTargetSelection = CombatTargetSelection.new()
	_check(not selection.has_selection(), "target selection should begin empty")
	_check(not selection.select("enemy.invalid id", true), "invalid stable target IDs must be rejected")
	_check(not selection.select("enemy.dead_target", false), "dead enemies must not be selectable")
	_check(not selection.select("enemy.hidden_target", true, false), "non-targetable enemies must not be selectable")
	_check(selection.select("enemy.ashen_stalker", true), "living targetable enemy should be selectable")
	_check(selection.is_selected("enemy.ashen_stalker"), "selection should retain the stable target ID")
	_check(selection.select("enemy.ashen_mauler", true), "selection should switch to a newly requested target")
	_check(not selection.is_selected("enemy.ashen_stalker") and selection.is_selected("enemy.ashen_mauler"), "selection should identify only the latest explicit target")
	selection.clear()
	_check(not selection.has_selection(), "clear should remove target selection")

func _test_targeting_geometry() -> void:
	_check(CombatTargeting.yaw_to_direction(0.0).distance_to(Vector2(0, -1)) < 0.0001, "zero yaw should face Godot negative Z")
	_check(CombatTargeting.yaw_to_direction(PI).distance_to(Vector2(0, 1)) < 0.0001, "pi yaw should face positive Z")
	_check(CombatTargeting.normalize_planar(Vector2.ZERO) == Vector2.ZERO, "zero direction should remain zero")
	var aim: Vector2 = CombatTargeting.resolve_aim_direction(Vector2.ZERO, Vector2(3, 0), Vector2(0, -2), 0.0)
	_check(aim.distance_to(Vector2.RIGHT) < 0.0001, "cursor aim should take priority over selected target")
	var fallback: Vector2 = CombatTargeting.resolve_aim_direction(Vector2.ZERO, Vector2.ZERO, Vector2(0, 2), 0.0)
	_check(fallback.distance_to(Vector2.DOWN) < 0.0001, "selected target should resolve aim when cursor is coincident")
	var ground: Vector2 = CombatTargeting.resolve_ground_target(Vector2.ZERO, Vector2(0, -20), 7.5, 0.0)
	_check(ground.distance_to(Vector2(0, -7.5)) < 0.0001, "ground target should clamp to maximum cast range")
	var sector: int = CombatTargeting.Shape.MELEE_SECTOR
	_check(CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(0, -1.8), 0.35, sector, 2.1, deg_to_rad(55.0)), "melee sector should hit a target in front")
	_check(not CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(1.5, 0), 0.35, sector, 2.1, deg_to_rad(55.0)), "melee sector should miss a lateral target")
	_check(not CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(0, 1.5), 0.35, sector, 2.1, deg_to_rad(55.0)), "melee sector should miss a target behind")
	_check(CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(0.4, -2.5), 0.35, CombatTargeting.Shape.MELEE_CAPSULE, 2.7, 0.75), "melee capsule should hit along its swept forward segment")
	_check(not CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(1.5, -1.5), 0.35, CombatTargeting.Shape.MELEE_CAPSULE, 2.7, 0.75), "melee capsule should reject a distant lateral target")
	_check(CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(1.5, 0), 0.35, CombatTargeting.Shape.CIRCLE, 2.2, 0.0), "circle hit volume should include target body radius")
	_check(not CombatTargeting.shape_hits_target(Vector2.ZERO, 0.0, Vector2(3.5, 0), 0.35, CombatTargeting.Shape.CIRCLE, 2.2, 0.0), "circle hit volume should reject targets outside reach")
	_check(not CombatTargeting.validate_shape(CombatTargeting.Shape.MELEE_SECTOR, 1.0, PI + 0.1), "invalid sector angle must fail validation")

func _test_enemy_definition_validation() -> void:
	var config: EnemyDefinitionResource = _make_enemy_config()
	_check(config.validate().is_empty(), "valid enemy definition should pass validation")
	config.attack_range = NAN
	_check(not config.validate().is_empty(), "non-finite attack geometry must fail enemy definition validation")

func _test_enemy_telegraph_is_committed_and_resolves_once() -> void:
	var config: EnemyDefinitionResource = _make_enemy_config()
	var runtime: EnemyCombatRuntime = EnemyCombatRuntime.new()
	_check(runtime.initialize(Vector2.ZERO, config.attack_shape, config.attack_range, config.attack_secondary), "enemy runtime should initialize with valid home and attack shape")
	var entered: Dictionary = runtime.step_lifecycle(1.0 / 60.0, true, Vector2.ZERO, 0.0, true, Vector2(0, -1.0), config)
	_check(bool(entered["entered_telegraph"]) and runtime.state == EnemyCombatRuntime.State.TELEGRAPHING, "enemy inside trigger range should begin telegraph")
	_check(runtime.committed_origin == Vector2.ZERO and absf(runtime.committed_yaw) < 0.001, "telegraph should commit origin and facing")
	var moved_player: Vector2 = Vector2(5, 5)
	runtime.step_lifecycle(0.05, true, Vector2(1, 0), 1.0, true, moved_player, config)
	_check(runtime.committed_origin == Vector2.ZERO and absf(runtime.committed_yaw) < 0.001, "committed telegraph must not home after the player moves")
	var resolve_first: Dictionary = runtime.step_lifecycle(0.05, true, Vector2(1, 0), 1.0, true, moved_player, config)
	_check(bool(resolve_first["resolve_strike"]) and runtime.state == EnemyCombatRuntime.State.ATTACKING, "telegraph expiry should resolve exactly one strike")
	var resolve_second: Dictionary = runtime.step_lifecycle(0.01, true, Vector2(1, 0), 1.0, true, moved_player, config)
	_check(not bool(resolve_second["resolve_strike"]), "active attack must not resolve the same strike twice")
	_check(runtime.committed_strike_hits_target(Vector2(0, -1.5), 0.35, false), "committed sector should hit the original target location")
	_check(not runtime.committed_strike_hits_target(Vector2(0, -1.5), 0.35, true), "invulnerable targets should not be hit")
	_check(not runtime.committed_strike_hits_target(Vector2(0, 1.5), 0.35, false), "committed sector should not hit behind the committed facing")

func _test_enemy_leash_death_and_player_death() -> void:
	var config: EnemyDefinitionResource = _make_enemy_config()
	var runtime: EnemyCombatRuntime = EnemyCombatRuntime.new()
	runtime.initialize(Vector2.ZERO, config.attack_shape, config.attack_range, config.attack_secondary)
	var chase: Dictionary = runtime.step_lifecycle(0.016, true, Vector2.ZERO, 0.0, true, Vector2(0, -5), config)
	_check(runtime.state == EnemyCombatRuntime.State.CHASING, "enemy should chase when player enters aggro range outside trigger range")
	var leash: Dictionary = runtime.step_lifecycle(0.016, true, Vector2(25, 0), 0.0, true, Vector2(0, -5), config)
	_check(runtime.state == EnemyCombatRuntime.State.RETURNING, "enemy beyond leash should return home")
	var reacquire: Dictionary = runtime.step_lifecycle(0.016, true, Vector2(1, 0), 0.0, true, Vector2(0, -5), config)
	_check(runtime.state == EnemyCombatRuntime.State.CHASING, "returning enemy near home should reacquire player inside aggro range")
	var player_dead: Dictionary = runtime.step_lifecycle(0.016, true, Vector2(0, 0), 0.0, false, Vector2.ZERO, config)
	_check(runtime.state == EnemyCombatRuntime.State.IDLE, "enemy should stop and idle when player is dead at home")
	var dead: Dictionary = runtime.step_lifecycle(0.016, false, Vector2.ZERO, 0.0, true, Vector2(0, -2), config)
	_check(runtime.state == EnemyCombatRuntime.State.DEAD, "enemy with no health should enter permanent dead state")
	_check(is_equal_approx(runtime.phase_remaining, 0.0) and not runtime.has_resolved_strike, "death should clear attack phase and strike guard")

func _make_enemy_config() -> EnemyDefinitionResource:
	var config: EnemyDefinitionResource = EnemyDefinitionResource.new()
	config.content_id = "enemy.test_stalker"
	config.display_name = "Test Stalker"
	config.max_health = 50.0
	config.move_speed = 2.8
	config.aggro_radius = 9.0
	config.leash_radius = 18.0
	config.retarget_threshold = 0.75
	config.trigger_range = 1.75
	config.damage = 8.0
	config.telegraph_seconds = 0.1
	config.active_seconds = 0.05
	config.recovery_seconds = 0.05
	config.cooldown_seconds = 0.1
	config.attack_shape = CombatTargeting.Shape.MELEE_SECTOR
	config.attack_range = 1.9
	config.attack_secondary = deg_to_rad(55.0)
	config.xp_reward = 60
	return config

func _check(condition: bool, message: String) -> void:
	_assertions += 1
	if not condition:
		_failures += 1
		push_error("FAIL: " + message)
