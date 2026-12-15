# Project ARPG — Godot Runtime

Godot 4.7.2 Standard / statically typed GDScript 2.0. Godot .NET/C# is excluded.

## Current state

- M0 bootstrap accepted: native editor/runtime, GTX 970 Vulkan viewport capture, headless import and 50 domain assertions verified.
- M1 first procedural playable benchmark slice is implemented and under visual/performance review. The scene generates its geometry locally with no paid assets or external generation services.
- M2 domain foundation: stable content IDs, common Resource headers, deterministic validation, fail-closed catalog lookup and Rust-compatible SplitMix64 RNG.
- Navigation, full combat, inventory, progression, campaign and persistence remain unported.

## Run

From the repository root: `godot --path godot`

Controls: WASD move, Space basic strike, Q arcane bolt.

## Validation

```sh
godot --headless --path godot --editor --quit-after 10
godot --headless --path godot --script res://tests/run_tests.gd
godot --headless --path godot --script res://tests/benchmark_smoke.gd
godot --headless --path godot --quit-after 5
```

The M1 scene is a benchmark slice, not production art or a completed gameplay port. Renderer selection and the visual/performance gate remain open until target-hardware review.
