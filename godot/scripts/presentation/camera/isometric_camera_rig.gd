extends Camera3D

## Initial fixed-angle camera rig for the M1 visual benchmark.
## Projection and framing are provisional and must be reviewed on target hardware.

@export var focus_point: Vector3 = Vector3.ZERO

func _ready() -> void:
	look_at(focus_point, Vector3.UP)
