# Project ARPG — Godot Runtime

Godot 4.7.2 Standard / statically typed GDScript 2.0. Godot .NET/C# is excluded.

## Current state

- M0 bootstrap accepted: native editor/runtime, GTX 970 Vulkan viewport capture, headless import and 50 domain assertions verified.
- M1 accepted as the playable procedural migration test runtime; the user approved the refined scene on 2026-12-15. It generates its geometry locally with no paid assets or external generation services. This is not production-art approval or sustained performance certification.
- M2 domain foundation: stable content IDs, common Resource headers, deterministic validation, fail-closed catalog lookup and Rust-compatible SplitMix64 RNG. Initial persistence infrastructure adds a versioned JSON envelope, strict codec, sequential migration runner, staged save replacement and full-width u64 hex encoding. The combined domain runner passes 96 assertions. Typed gameplay save DTOs and legacy RON import decision remain outstanding.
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

The M1 scene is an accepted migration benchmark, not production art or a completed gameplay port. Renderer selection and sustained target-hardware performance certification remain deferred to later production/optimization work.
