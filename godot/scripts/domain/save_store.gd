class_name SaveStore
extends RefCounted

## User-data save storage. Writes a validated sibling temp file, flushes it, then replaces
## the destination with a same-directory rename (atomic on filesystems that support it).
## Loading returns a fully parsed/migrated candidate; callers commit gameplay state separately.

const CodecScript = preload("res://scripts/domain/save_codec.gd")
const MigratorScript = preload("res://scripts/domain/save_migrator.gd")

func write_game_state(path: String, state: SaveGameState, metadata: Dictionary = {}) -> Dictionary:
	if state == null:
		return _failure("save_game_state_is_null")
	var state_issues: PackedStringArray = state.validate()
	if not state_issues.is_empty():
		return {"ok": false, "issues": state_issues}
	return write_document(path, SaveDocument.new(state.to_payload(), metadata))

func load_game_state(path: String, migrations: Dictionary = {}) -> Dictionary:
	var loaded: Dictionary = load_document(path, migrations)
	if not bool(loaded.get("ok", false)):
		return {"ok": false, "state": null, "issues": loaded.get("issues", PackedStringArray())}
	var document: SaveDocument = loaded["document"] as SaveDocument
	var decoded: Dictionary = SaveGameState.from_payload(document.payload)
	if not bool(decoded.get("ok", false)):
		return {"ok": false, "state": null, "issues": decoded.get("issues", PackedStringArray())}
	return {"ok": true, "state": decoded["state"], "metadata": document.metadata.duplicate(true), "issues": PackedStringArray()}

func write_document(path: String, document: SaveDocument) -> Dictionary:
	var absolute_path: String = _validated_absolute_path(path)
	if absolute_path.is_empty():
		return _failure("save_path_must_be_user_data_path")
	var encoded: Dictionary = CodecScript.encode_document(document)
	if not bool(encoded["ok"]):
		return {"ok": false, "issues": encoded["issues"]}
	var directory_error: Error = DirAccess.make_dir_recursive_absolute(absolute_path.get_base_dir())
	if directory_error != OK:
		return _failure("save_directory_create_failed:%d" % directory_error)
	var temporary_path: String = absolute_path + ".tmp"
	var file: FileAccess = FileAccess.open(temporary_path, FileAccess.WRITE)
	if file == null:
		return _failure("save_temp_open_failed:%d" % FileAccess.get_open_error())
	file.store_string(str(encoded["text"]))
	file.flush()
	var write_error: Error = file.get_error()
	file.close()
	if write_error != OK:
		DirAccess.remove_absolute(temporary_path)
		return _failure("save_temp_write_failed:%d" % write_error)
	var verify_file: FileAccess = FileAccess.open(temporary_path, FileAccess.READ)
	if verify_file == null:
		DirAccess.remove_absolute(temporary_path)
		return _failure("save_temp_verify_open_failed:%d" % FileAccess.get_open_error())
	var verified_text: String = verify_file.get_as_text()
	var verification: Dictionary = CodecScript.decode_document(verified_text)
	verify_file.close()
	if verified_text != str(encoded["text"]):
		DirAccess.remove_absolute(temporary_path)
		return _failure("save_temp_content_mismatch")
	if not bool(verification["ok"]):
		DirAccess.remove_absolute(temporary_path)
		return {"ok": false, "issues": PackedStringArray(["save_temp_verification_failed"]) + verification["issues"]}
	var rename_error: Error = DirAccess.rename_absolute(temporary_path, absolute_path)
	if rename_error != OK:
		DirAccess.remove_absolute(temporary_path)
		return _failure("save_replace_failed:%d" % rename_error)
	return {"ok": true, "issues": PackedStringArray()}

func load_document(path: String, migrations: Dictionary = {}) -> Dictionary:
	var absolute_path: String = _validated_absolute_path(path)
	if absolute_path.is_empty():
		return _failure_with_document("save_path_must_be_user_data_path")
	var file: FileAccess = FileAccess.open(absolute_path, FileAccess.READ)
	if file == null:
		return _failure_with_document("save_open_failed:%d" % FileAccess.get_open_error())
	var raw_text: String = file.get_as_text()
	file.close()
	var decoded: Dictionary = CodecScript.decode_document(raw_text)
	if not bool(decoded["ok"]):
		return {"ok": false, "document": null, "issues": decoded["issues"]}
	var source_data: Dictionary = decoded["data"] as Dictionary
	var migrated: Dictionary = MigratorScript.migrate_to_version(
		source_data, SaveDocument.CURRENT_SCHEMA_VERSION, migrations
	)
	if not bool(migrated["ok"]):
		return {"ok": false, "document": null, "issues": migrated["issues"]}
	return {
		"ok": true,
		"document": SaveDocument.from_dictionary(migrated["document"]),
		"issues": PackedStringArray(),
	}

func _validated_absolute_path(path: String) -> String:
	if not path.begins_with("user://") or path.ends_with("/") or path.contains(".."):
		return ""
	return ProjectSettings.globalize_path(path)

func _failure(issue: String) -> Dictionary:
	return {"ok": false, "issues": PackedStringArray([issue])}

func _failure_with_document(issue: String) -> Dictionary:
	return {"ok": false, "document": null, "issues": PackedStringArray([issue])}
