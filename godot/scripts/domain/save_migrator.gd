class_name SaveMigrator
extends RefCounted

## Applies explicit one-version-at-a-time migrations to a candidate save dictionary.
## Each migration receives a deep copy and must return the next schema version exactly.

static func migrate_to_version(source: Dictionary, target_version: int, migrations: Dictionary) -> Dictionary:
	var candidate: Dictionary = source.duplicate(true)
	var issues: PackedStringArray = SaveCodec.validate_dictionary(candidate)
	if not issues.is_empty():
		return {"ok": false, "document": {}, "issues": issues}
	var current_version: int = int(candidate["schema_version"])
	if target_version < current_version:
		return {"ok": false, "document": {}, "issues": PackedStringArray(["save_schema_newer_than_runtime:%d:%d" % [current_version, target_version]])}
	while current_version < target_version:
		if not migrations.has(current_version) or not (migrations[current_version] is Callable):
			return {"ok": false, "document": {}, "issues": PackedStringArray(["missing_save_migration:%d_to_%d" % [current_version, current_version + 1]])}
		var migration: Callable = migrations[current_version]
		var migrated: Variant = migration.call(candidate.duplicate(true))
		if not (migrated is Dictionary):
			return {"ok": false, "document": {}, "issues": PackedStringArray(["migration_returned_non_object:%d" % current_version])}
		candidate = migrated
		var migrated_issues: PackedStringArray = SaveCodec.validate_dictionary(candidate)
		if not migrated_issues.is_empty():
			return {"ok": false, "document": {}, "issues": migrated_issues}
		var next_version: int = int(candidate["schema_version"])
		if next_version != current_version + 1:
			return {"ok": false, "document": {}, "issues": PackedStringArray(["migration_version_step_invalid:%d:%d" % [current_version, next_version]])}
		current_version = next_version
	return {"ok": true, "document": candidate, "issues": PackedStringArray()}
