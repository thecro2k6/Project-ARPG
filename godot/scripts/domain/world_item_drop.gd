class_name WorldItemDrop
extends RefCounted

## Engine-independent world pickup record keyed by the owned item instance ID.

var item: ItemInstance
var position: Vector2 = Vector2.ZERO

func duplicate_drop() -> WorldItemDrop:
	var copy: WorldItemDrop = WorldItemDrop.new()
	copy.item = item.duplicate_instance() if item != null else null
	copy.position = position
	return copy
