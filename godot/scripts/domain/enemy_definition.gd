class_name EnemyDefinitionResource
extends ContentDefinition

@export var max_health: float = 100.0
@export var move_speed: float = 2.0
@export var aggro_radius: float = 8.0
@export var leash_radius: float = 12.0
@export var retarget_threshold: float = 0.75
@export var trigger_range: float = 2.0
@export_enum("Circle", "Melee Sector", "Melee Capsule") var attack_shape: int = CombatTargeting.Shape.MELEE_SECTOR
@export var attack_range: float = 1.9
@export var attack_secondary: float = deg_to_rad(55.0)
@export var damage: float = 10.0
@export var telegraph_seconds: float = 0.6
@export var active_seconds: float = 0.15
@export var recovery_seconds: float = 0.5
@export var cooldown_seconds: float = 1.0
@export_range(1, 100000, 1) var xp_reward: int = 10
@export var loot_table_id: String = ""
@export var skill_ids: Array[String] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	for pair: Array in [["max_health", max_health], ["move_speed", move_speed], ["aggro_radius", aggro_radius], ["trigger_range", trigger_range], ["damage", damage], ["telegraph_seconds", telegraph_seconds], ["active_seconds", active_seconds]]:
		if not is_finite(float(pair[1])) or float(pair[1]) <= 0.0: issues.append("enemy_%s_must_be_positive:%s" % [pair[0], content_id])
	for pair: Array in [["leash_radius", leash_radius, aggro_radius], ["retarget_threshold", retarget_threshold, 0.0], ["recovery_seconds", recovery_seconds, 0.0], ["cooldown_seconds", cooldown_seconds, 0.0]]:
		if not is_finite(float(pair[1])) or float(pair[1]) < float(pair[2]): issues.append("enemy_%s_out_of_range:%s" % [pair[0], content_id])
	if not CombatTargeting.validate_shape(attack_shape, attack_range, attack_secondary): issues.append("invalid_enemy_attack_shape:%s" % content_id)
	if xp_reward < 1 or xp_reward > 100000: issues.append("enemy_xp_reward_out_of_range:%s" % content_id)
	if not loot_table_id.is_empty() and not bool(ContentId.parse_for_namespace(loot_table_id, "loot").get("ok", false)): issues.append("invalid_enemy_loot_table:%s" % content_id)
	for skill_id: String in skill_ids:
		if not bool(ContentId.parse_for_namespace(skill_id, "skill").get("ok", false)): issues.append("invalid_enemy_skill:%s:%s" % [content_id, skill_id])
	return issues
