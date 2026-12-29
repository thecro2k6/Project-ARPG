# Project ARPG — Godot Runtime

Godot 4.7.2 Standard / statically typed GDScript 2.0. Godot .NET/C# is excluded.

## Current state

- M0 bootstrap accepted: native editor/runtime, GTX 970 Vulkan viewport capture, headless import and 50 domain assertions verified.
- M1 accepted as the playable procedural migration test runtime; the user approved the refined scene on 2026-12-15. It generates its geometry locally with no paid assets or external generation services. This is not production-art approval or sustained performance certification.
- M8 campaign and M9 boss/crafting/Echo replay implementation are automated-test verified. Eldersong spans Verdant Meadow, Ancient Ruins, Crystal Sanctuary and the Obsidian Sanctum finale. Boss phases, first-clear rewards, Wayfarer’s Anvil tempering, Echo replay entry/save/resume/completion and replay loot are integrated. Native playtest remains pending.
- M7 in progress: enemy XP/idempotency, leveling, attribute allocation/refunds, seven-node passive DAG, passive allocation/refunds/respec, derived stats and typed progression persistence are integrated. H opens Character; P opens Passive Path; C opens Crafting at the unlocked Wayfarer’s Anvil. Native UI review remains pending.
- M6 item systems: six authored item Resources, five modifier Resources, three loot tables, item instance IDs, inventory/equipment transactions, deterministic loot, world pickups and typed save projection are integrated. Automated tests pass; native UI/interaction review remains pending.
- M5 in progress: validated Basic Strike, Heavy Strike, Area Burst and Evade definitions; explicit action phases, cancellation policies, cooldowns and grid-validated Evade are integrated. Native action-feel review remains pending.
- M4 in progress: validated combat health/damage, explicit target selection, planar attack geometry, committed enemy telegraph lifecycle, chase/leash and benchmark combat integration are implemented; native playtest remains pending.
- M3 in progress: deterministic 2D grid A*, obstacle inflation, click clamping, path smoothing, click-to-move/held retargeting, scalar movement kinematics, authored zone bounds/obstacles and camera edge-clamped follow are implemented. Native mouse playtest and user acceptance remain pending.
- M2 domain foundation: stable content IDs, common Resource headers, deterministic validation, fail-closed catalog lookup and Rust-compatible SplitMix64 RNG. Initial persistence infrastructure adds a versioned JSON envelope, strict codec, sequential migration runner, staged save replacement and full-width u64 hex encoding. The combined domain runner passes 224 assertions, 0 failures. Typed gameplay payload v1 and SaveStore typed read/write are implemented; Rust RON import is explicitly out of scope. Seventeen authored Resource families—including boss/attack and transition/checkpoint/location-trigger definitions—are discovered by `ContentResourceLoader` and validated through a cross-catalog graph. Detached restore candidates and revision-checked all-or-nothing domain restore commit are implemented; typed nested DTOs now cover inventory, equipment, campaign and replay. `GameSaveProjection` integrates the current migrated inventory/equipment/progression/campaign/player state; M9 boss/crafting/replay state and export/platform persistence verification remain outstanding.
- M3–M9 navigation, combat, skill actions, inventory, equipment, loot, progression, campaign/world progression, boss, crafting, replay and current-state save/restore projection are implemented in the migration benchmark. Automated regression and integrated scene tests pass. Native acceptance and export/platform persistence verification remain outstanding.

## Run

From the repository root: `godot --path godot`

Controls: left-click ground to move (hold to retarget), left-click the current enemy to select, right-click or 1 for Basic Strike, Q for Heavy Strike, W for Area Burst, Space for Evade, F to pick up the nearest item, I for Inventory, C for Character, P for Passive Path, E to interact with transitions/checkpoints, R to respawn, F5 to quick-save and F9 to quick-load. M3–M9 domain behavior is integrated into the benchmark scene; native control/UX acceptance remains pending.

## Validation

```sh
godot --headless --path godot --editor --quit-after 10
godot --headless --path godot --script res://tests/run_tests.gd
godot --headless --path godot --script res://tests/navigation_tests.gd
godot --headless --path godot --script res://tests/combat_tests.gd
godot --headless --path godot --script res://tests/action_tests.gd
godot --headless --path godot --script res://tests/item_tests.gd
godot --headless --path godot --script res://tests/progression_tests.gd
godot --headless --path godot --script res://tests/campaign_tests.gd
godot --headless --path godot --script res://tests/save_runtime_tests.gd
godot --headless --path godot --script res://tests/m9_tests.gd
godot --headless --path godot --script res://tests/benchmark_smoke.gd
godot --headless --path godot --script res://tests/m9_scene_smoke.gd
godot --headless --path godot --quit-after 5
```

The M1 scene is an accepted visual benchmark and now hosts the in-progress M3–M8 gameplay migration slice; it is not production art or a completed release build. Renderer selection and sustained target-hardware performance certification remain deferred to later production/optimization work.
