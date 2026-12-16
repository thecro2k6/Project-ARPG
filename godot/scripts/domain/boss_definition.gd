class_name BossDefinitionResource
extends ContentDefinition

@export var max_health: float = 1000.0
@export_range(0.01, 0.99, 0.01) var phase_two_threshold: float = 0.70
@export_range(0.01, 0.98, 0.01) var phase_three_threshold: float = 0.35
@export var attack_ids: Array[String] = []

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not is_finite(max_health) or max_health <= 0.0: issues.append("boss_max_health_must_be_positive:%s" % content_id)
	if not is_finite(phase_two_threshold) or not is_finite(phase_three_threshold) or phase_two_threshold <= phase_three_threshold or phase_two_threshold >= 1.0 or phase_three_threshold <= 0.0: issues.append("invalid_boss_phase_thresholds:%s" % content_id)
	if attack_ids.is_empty(): issues.append("boss_requires_attacks:%s" % content_id)
	var seen: Dictionary = {}
	for attack_id: String in attack_ids:
		if not bool(ContentId.parse_for_namespace(attack_id, "boss_attack").get("ok", false)): issues.append("invalid_boss_attack_id:%s:%s" % [content_id, attack_id])
		if seen.has(attack_id): issues.append("duplicate_boss_attack_id:%s:%s" % [content_id, attack_id])
		seen[attack_id] = true
	return issues
