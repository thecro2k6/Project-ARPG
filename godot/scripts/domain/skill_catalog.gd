class_name SkillCatalog
extends RefCounted

## Deterministic, validated baseline skill definitions ported from the Rust Phase 3 catalog.

static func build_baseline() -> Dictionary:
	var definitions: Array[SkillDefinitionResource] = [basic_strike(), heavy_strike(), area_burst(), evade()]
	var by_id: Dictionary = {}
	var issues: PackedStringArray = PackedStringArray()
	for definition: SkillDefinitionResource in definitions:
		issues.append_array(definition.validate())
		if by_id.has(definition.content_id):
			issues.append("duplicate_skill_id:%s" % definition.content_id)
		else:
			by_id[definition.content_id] = definition
	if not issues.is_empty():
		issues.sort()
		return {"ok": false, "issues": issues, "skills": {}}
	return {"ok": true, "issues": PackedStringArray(), "skills": by_id}

static func basic_strike() -> SkillDefinitionResource:
	var skill: SkillDefinitionResource = _base("skill.basic_strike", "Basic Strike")
	skill.shape = SkillDefinitionResource.Shape.MELEE_SECTOR
	skill.shape_range = 2.1
	skill.shape_secondary = deg_to_rad(55.0)
	skill.damage = 12.0
	skill.max_cast_range = 2.1
	skill.windup_seconds = 0.16
	skill.active_seconds = 0.08
	skill.recovery_seconds = 0.22
	skill.cooldown_seconds = 0.0
	skill.windup_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.active_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.recovery_movement = SkillDefinitionResource.MovementPolicy.MOVEMENT_REDUCED
	skill.recovery_speed_multiplier = 0.55
	skill.move_cancels_recovery = true
	skill.evade_cancels_windup = true
	skill.evade_cancels_recovery = true
	skill.skill_cancels_recovery = true
	return skill

static func heavy_strike() -> SkillDefinitionResource:
	var skill: SkillDefinitionResource = _base("skill.heavy_strike", "Heavy Strike")
	skill.shape = SkillDefinitionResource.Shape.MELEE_CAPSULE
	skill.shape_range = 2.7
	skill.shape_secondary = 0.75
	skill.damage = 28.0
	skill.max_cast_range = 2.7
	skill.windup_seconds = 0.42
	skill.active_seconds = 0.10
	skill.recovery_seconds = 0.38
	skill.cooldown_seconds = 1.40
	skill.windup_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.active_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.recovery_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.evade_cancels_windup = true
	skill.evade_cancels_recovery = true
	skill.skill_cancels_recovery = false
	return skill

static func area_burst() -> SkillDefinitionResource:
	var skill: SkillDefinitionResource = _base("skill.area_burst", "Area Burst")
	skill.targeting = SkillDefinitionResource.Targeting.GROUND_TARGETED
	skill.shape = SkillDefinitionResource.Shape.CIRCLE
	skill.shape_range = 2.2
	skill.shape_secondary = 0.0
	skill.damage = 22.0
	skill.max_cast_range = 7.5
	skill.windup_seconds = 0.28
	skill.active_seconds = 0.10
	skill.recovery_seconds = 0.28
	skill.cooldown_seconds = 2.60
	skill.windup_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.active_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.recovery_movement = SkillDefinitionResource.MovementPolicy.MOVEMENT_REDUCED
	skill.recovery_speed_multiplier = 0.45
	skill.move_cancels_recovery = true
	skill.evade_cancels_windup = true
	skill.evade_cancels_recovery = true
	skill.skill_cancels_recovery = true
	return skill

static func evade() -> SkillDefinitionResource:
	var skill: SkillDefinitionResource = _base("skill.evade", "Evade")
	skill.shape = SkillDefinitionResource.Shape.CIRCLE
	skill.shape_range = 0.05
	skill.shape_secondary = 0.0
	skill.damage = 0.0
	skill.max_cast_range = 4.2
	skill.windup_seconds = 0.02
	skill.active_seconds = 0.22
	skill.recovery_seconds = 0.14
	skill.cooldown_seconds = 1.10
	skill.windup_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.active_movement = SkillDefinitionResource.MovementPolicy.MOVEMENT_PRODUCING
	skill.recovery_movement = SkillDefinitionResource.MovementPolicy.STATIONARY_COMMITTED
	skill.produces_evade_movement = true
	skill.evade_distance = 4.2
	skill.evade_grants_invulnerability = false
	skill.scales_with_action_speed = false
	skill.cooldown_starts_on_begin = true
	skill.move_cancels_windup = false
	skill.move_cancels_active = false
	skill.move_cancels_recovery = false
	skill.evade_cancels_windup = false
	skill.evade_cancels_active = false
	skill.evade_cancels_recovery = false
	skill.skill_cancels_windup = false
	skill.skill_cancels_active = false
	skill.skill_cancels_recovery = false
	return skill

static func _base(content_id: String, display_name: String) -> SkillDefinitionResource:
	var skill: SkillDefinitionResource = SkillDefinitionResource.new()
	skill.content_id = content_id
	skill.display_name = display_name
	return skill
