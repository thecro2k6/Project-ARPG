# Project ARPG — Godot Runtime

Godot 4.7.2 Standard / statically typed GDScript 2.0. Godot .NET/C# is excluded.

## Current state

- M0 bootstrap accepted: native editor/runtime, GTX 970 Vulkan viewport capture, headless import and 50 domain assertions verified.
- M1 accepted as the playable procedural migration test runtime; the user approved the refined scene on 2026-12-15. It generates its geometry locally with no paid assets or external generation services. This is not production-art approval or sustained performance certification.
- M5 in progress: validated Basic Strike, Heavy Strike, Area Burst and Evade definitions; explicit action phases, cancellation policies, cooldowns and grid-validated Evade are integrated. Native action-feel review remains pending.
- M4 in progress: validated combat health/damage, explicit target selection, planar attack geometry, committed enemy telegraph lifecycle, chase/leash and benchmark combat integration are implemented; native playtest remains pending.
- M3 in progress: deterministic 2D grid A*, obstacle inflation, click clamping, path smoothing, click-to-move/held retargeting, scalar movement kinematics, authored zone bounds/obstacles and camera edge-clamped follow are implemented. Native mouse playtest and user acceptance remain pending.
- M2 domain foundation: stable content IDs, common Resource headers, deterministic validation, fail-closed catalog lookup and Rust-compatible SplitMix64 RNG. Initial persistence infrastructure adds a versioned JSON envelope, strict codec, sequential migration runner, staged save replacement and full-width u64 hex encoding. The combined domain runner passes 224 assertions, 0 failures. Typed gameplay payload v1 and SaveStore typed read/write are implemented; Rust RON import is explicitly out of scope. Seventeen authored Resource families—including boss/attack and transition/checkpoint/location-trigger definitions—are discovered by `ContentResourceLoader` and validated through a cross-catalog graph. Detached restore candidates and revision-checked all-or-nothing domain restore commit are implemented; typed nested DTOs now cover inventory, equipment, campaign and replay; scene/runtime projection remains outstanding.
- Authoritative navigation, full combat, inventory/progression/campaign runtime systems and scene-tree save/restore projection remain unported; the current M2 persistence layer is a validated domain foundation, not a completed gameplay save/load loop.

## Run

From the repository root: `godot --path godot`

Controls: left mouse button moves; hold and drag to retarget; release continues toward the last valid destination. Right mouse button selects the Guardian without attacking. Space performs Basic Strike; 1 performs Heavy Strike; Q places Area Burst; Shift performs grid-validated Evade. M4/M5 domain behavior is integrated into the benchmark scene; production combatant scenes and final action presentation remain outstanding.

## Validation

```sh
godot --headless --path godot --editor --quit-after 10
godot --headless --path godot --script res://tests/run_tests.gd
godot --headless --path godot --script res://tests/navigation_tests.gd
godot --headless --path godot --script res://tests/benchmark_smoke.gd
godot --headless --path godot --quit-after 5
```

The M1 scene is an accepted visual benchmark and now hosts the in-progress M3 navigation slice; it is not production art or a completed gameplay port. Renderer selection and sustained target-hardware performance certification remain deferred to later production/optimization work.
