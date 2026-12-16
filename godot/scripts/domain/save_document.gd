class_name SaveDocument
extends RefCounted

## Explicit, versioned save DTO envelope. Gameplay-specific state belongs in payload DTOs.
## The envelope is intentionally independent of Nodes, Resources and scene-tree state.

const CURRENT_SCHEMA_VERSION: int = 2
const FORMAT_ID: String = "project_arpg_save"

var schema_version: int = CURRENT_SCHEMA_VERSION
var payload: Dictionary = {}
var metadata: Dictionary = {}

func _init(initial_payload: Dictionary = {}, initial_metadata: Dictionary = {}) -> void:
	payload = initial_payload.duplicate(true)
	metadata = initial_metadata.duplicate(true)

func to_dictionary() -> Dictionary:
	return {
		"format": FORMAT_ID,
		"schema_version": schema_version,
		"metadata": metadata.duplicate(true),
		"payload": payload.duplicate(true),
	}

static func from_dictionary(value: Dictionary) -> SaveDocument:
	var document: SaveDocument = SaveDocument.new(
		value.get("payload", {}) as Dictionary,
		value.get("metadata", {}) as Dictionary
	)
	document.schema_version = int(value.get("schema_version", 0))
	return document
