class_name BossDefinitionResource
extends ContentDefinition

@export var max_health: float = 1000.0
@export_range(0.01, 0.99, 0.01) var phase_two_threshold: float = 0.70
@export_range(0.01, 0.98, 0.01) var phase_three_threshold: float = 0.35
@export var attack_ids: Array[String] = []
@export var zone_id: String = ""
@export var spawn_id: String = ""
@export var spawn_position: Vector2 = Vector2(5.0, 0.0)
@export var spawn_facing_yaw: float = PI
@export var first_clear_reward_id: String = ""
@export var echo_altar_location_id: String = ""
@export var echo_loot_table_id: String = ""
@export_range(1.0, 2.0, 0.05) var replay_health_multiplier: float = 1.5
@export_range(0.5, 1.0, 0.05) var replay_recovery_multiplier: float = 0.8
@export_range(1, 20, 1) var echo_entry_cost: int = 1

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not is_finite(max_health) or max_health <= 0.0: issues.append("boss_max_health_must_be_positive:%s" % content_id)
	if not is_finite(phase_two_threshold) or not is_finite(phase_three_threshold) or phase_two_threshold <= phase_three_threshold or phase_two_threshold >= 1.0 or phase_three_threshold <= 0.0: issues.append("invalid_boss_phase_thresholds:%s" % content_id)
	if attack_ids.is_empty(): issues.append("boss_requires_attacks:%s" % content_id)
	var seen_attacks: Dictionary = {}
	for attack_id: String in attack_ids:
		if seen_attacks.has(attack_id): issues.append("boss_duplicate_attack_id:%s:%s" % [content_id, attack_id])
		seen_attacks[attack_id] = true
	if not zone_id.is_empty() and not bool(ContentId.parse_for_namespace(zone_id, "zone").get("ok", false)): issues.append("boss_zone_id_invalid:%s" % content_id)
	if not spawn_id.is_empty() and not bool(ContentId.parse_for_namespace(spawn_id, "spawn").get("ok", false)): issues.append("boss_spawn_id_invalid:%s" % content_id)
	if not spawn_position.is_finite() or not is_finite(spawn_facing_yaw): issues.append("boss_spawn_transform_invalid:%s" % content_id)
	if not first_clear_reward_id.is_empty() and not bool(ContentId.parse_for_namespace(first_clear_reward_id, "rew").get("ok", false)): issues.append("boss_first_clear_reward_invalid:%s" % content_id)
	if not echo_altar_location_id.is_empty() and not bool(ContentId.parse_for_namespace(echo_altar_location_id, "loc").get("ok", false)): issues.append("boss_echo_location_invalid:%s" % content_id)
	if not echo_loot_table_id.is_empty() and not bool(ContentId.parse_for_namespace(echo_loot_table_id, "loot").get("ok", false)): issues.append("boss_echo_loot_table_invalid:%s" % content_id)
	if not is_finite(replay_health_multiplier) or replay_health_multiplier < 1.0 or replay_health_multiplier > 2.0: issues.append("boss_replay_health_multiplier_invalid:%s" % content_id)
	if not is_finite(replay_recovery_multiplier) or replay_recovery_multiplier < 0.5 or replay_recovery_multiplier > 1.0: issues.append("boss_replay_recovery_multiplier_invalid:%s" % content_id)
	if echo_entry_cost < 1 or echo_entry_cost > 20: issues.append("boss_echo_entry_cost_invalid:%s" % content_id)
	var seen: Dictionary = {}
	for attack_id: String in attack_ids:
		if not bool(ContentId.parse_for_namespace(attack_id, "boss_attack").get("ok", false)): issues.append("invalid_boss_attack_id:%s:%s" % [content_id, attack_id])
		if seen.has(attack_id): issues.append("duplicate_boss_attack_id:%s:%s" % [content_id, attack_id])
		seen[attack_id] = true
	return issues
