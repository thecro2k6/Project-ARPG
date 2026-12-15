class_name DeterministicRng
extends RefCounted

## SplitMix64 with the same bit-for-bit sequence as the legacy Rust domain layer.
## GDScript stores signed 64-bit integers; values represent the corresponding u64
## two's-complement bit pattern. Persist unsigned seeds as fixed-width hex strings
## when crossing formats that cannot represent the full u64 range.

const GOLDEN_GAMMA: int = -7046029254386353131
const MIX_1: int = -4658895280553007687
const MIX_2: int = -7723592293110705685
const ZERO_SEED_FALLBACK: int = -3335678366873096957

var _state: int

func _init(seed: int) -> void:
	_state = seed

static func encounter_drop_seed(encounter_seed: int, spawn_index: int) -> int:
	## spawn_index is the u32 value represented as a non-negative GDScript int.
	var mixed: int = encounter_seed ^ (spawn_index * GOLDEN_GAMMA)
	return ZERO_SEED_FALLBACK if mixed == 0 else mixed

func next_u64() -> int:
	## Returns a signed int containing the exact u64 bit pattern.
	_state += GOLDEN_GAMMA
	var value: int = _state
	# GDScript right shift is arithmetic; mask each shifted value to emulate u64.
	value = (value ^ ((value >> 30) & 0x3FFFFFFFF)) * MIX_1
	value = (value ^ ((value >> 27) & 0x1FFFFFFFFF)) * MIX_2
	value = value ^ ((value >> 31) & 0x1FFFFFFFF)
	return value

func next_u32_bounded(bound: int) -> int:
	## Matches Rust's multiply-high mapping into [0, bound); zero for bound <= 1.
	if bound <= 1:
		return 0
	assert(bound <= 0xFFFFFFFF, "bound must fit in u32")
	var sample: int = (next_u64() >> 32) & 0xFFFFFFFF
	# Signed overflow intentionally preserves the low 64-bit product.
	var product: int = sample * bound
	return (product >> 32) & 0xFFFFFFFF
