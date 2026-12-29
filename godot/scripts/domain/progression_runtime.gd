class_name ProgressionRuntime
extends RefCounted

## Character progression plus stable spawn-ID XP payout idempotency.

var progression: CharacterProgression = CharacterProgression.new()
var paid_enemy_xp_ids: PackedStringArray = []

func award_enemy_xp(spawn_id: String, amount: int) -> Dictionary:
	if not bool(ContentId.parse_for_namespace(spawn_id, "spawn").get("ok", false)):
		return {"ok": false, "error": "invalid_enemy_spawn_id"}
	if paid_enemy_xp_ids.has(spawn_id):
		return {"ok": true, "duplicate": true, "outcome": {"awarded_xp": 0, "levels_gained": 0, "new_level": progression.level}}
	var outcome: Dictionary = progression.award_xp(amount)
	if not bool(outcome.get("ok", false)): return outcome
	paid_enemy_xp_ids.append(spawn_id)
	paid_enemy_xp_ids.sort()
	return {"ok": true, "duplicate": false, "outcome": outcome}

func reset_paid_xp_ids() -> void:
	paid_enemy_xp_ids.clear()
