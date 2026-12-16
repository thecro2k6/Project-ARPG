class_name EncounterDefinitionResource
extends ContentDefinition

@export var zone_id: String = ""
@export var enemy_id: String = ""
@export_range(1, 100, 1) var spawn_count: int = 1
@export var reward_id: String = ""
@export var seed_salt: int = 0

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not bool(ContentId.parse_for_namespace(zone_id, "zone").get("ok", false)): issues.append("invalid_encounter_zone:%s" % content_id)
	if not bool(ContentId.parse_for_namespace(enemy_id, "enemy").get("ok", false)): issues.append("invalid_encounter_enemy:%s" % content_id)
	if spawn_count < 1 or spawn_count > 100: issues.append("encounter_spawn_count_out_of_range:%s" % content_id)
	if not reward_id.is_empty() and not bool(ContentId.parse_for_namespace(reward_id, "rew").get("ok", false)): issues.append("invalid_encounter_reward:%s" % content_id)
	return issues
