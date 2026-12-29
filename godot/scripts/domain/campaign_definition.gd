class_name CampaignDefinitionResource
extends ContentDefinition

@export var starting_zone_id: String = ""
@export var starting_checkpoint_id: String = ""
@export var zone_ids: Array[String] = []
@export var objective_ids: Array[String] = []
@export var replay_seed_u64: String = "9e3779b97f4a7c15"

func validate() -> PackedStringArray:
	var issues: PackedStringArray = super.validate()
	if not bool(ContentId.parse_for_namespace(starting_zone_id, "zone").get("ok", false)): issues.append("invalid_campaign_starting_zone:%s" % content_id)
	if not bool(Unsigned64Codec.decode(replay_seed_u64).get("ok", false)): issues.append("invalid_campaign_replay_seed:%s" % content_id)
	if not starting_checkpoint_id.is_empty() and not bool(ContentId.parse_for_namespace(starting_checkpoint_id, "chk").get("ok", false)): issues.append("invalid_campaign_starting_checkpoint:%s" % content_id)
	if not zone_ids.has(starting_zone_id): issues.append("campaign_starting_zone_not_in_campaign:%s" % content_id)
	var seen_zones: Dictionary = {}
	for zone_id: String in zone_ids:
		if seen_zones.has(zone_id): issues.append("duplicate_campaign_zone:%s:%s" % [content_id, zone_id])
		seen_zones[zone_id] = true
		if not bool(ContentId.parse_for_namespace(zone_id, "zone").get("ok", false)): issues.append("invalid_campaign_zone:%s:%s" % [content_id, zone_id])
	var seen_objectives: Dictionary = {}
	for objective_id: String in objective_ids:
		if seen_objectives.has(objective_id): issues.append("duplicate_campaign_objective:%s:%s" % [content_id, objective_id])
		seen_objectives[objective_id] = true
		if not bool(ContentId.parse_for_namespace(objective_id, "obj").get("ok", false)): issues.append("invalid_campaign_objective:%s:%s" % [content_id, objective_id])
	return issues
