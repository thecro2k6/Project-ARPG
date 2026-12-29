class_name CampaignPersistence
extends RefCounted

## Typed M2 campaign DTO projection and detached restore.

static func capture(runtime: CampaignRuntime) -> Dictionary:
	if runtime == null or runtime.catalog == null: return {"ok": false, "error": "campaign_runtime_missing"}
	var saved: SavedCampaignState = runtime.to_saved_state()
	var issues: PackedStringArray = runtime.validate()
	issues.append_array(saved.validate())
	if not issues.is_empty(): return {"ok": false, "error": "campaign_state_invalid", "issues": issues}
	return {"ok": true, "campaign": saved}

static func restore(saved: SavedCampaignState, catalog: CampaignCatalog, paid_enemy_xp_ids: PackedStringArray = []) -> Dictionary:
	var runtime: CampaignRuntime = CampaignRuntime.new()
	return runtime.restore_from_saved_state(saved, catalog, paid_enemy_xp_ids)
