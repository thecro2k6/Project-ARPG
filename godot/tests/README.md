# Godot Tests

The project uses a dependency-free GDScript test runner so deterministic domain contracts can be tested without selecting a third-party framework.

Run from the repository root:

```sh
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
```

Tests inherit from `SceneTree` and return a non-zero process exit code on failure. Domain tests must not depend on scene-tree ordering, physics callback ordering, renderer output or wall-clock time.

Current coverage:

- Strict stable `ContentId` parsing, namespace extraction and typed namespace checks.
- Common authored `ContentDefinition` header validation, including content version and display name.
- Duplicate content ID detection and deterministic validation diagnostics.
- Fail-closed catalog construction, stable sorted ID enumeration and lookup by stable ID.
- SplitMix64 known-answer sequence, bounded integer mapping (including the maximum u32 bound), and encounter-drop seed derivation/fallback.
- Full-width u64 hexadecimal encoding/decoding, including signed GDScript representations of high-bit u64 values.
- Save envelope JSON round trips, malformed/root/payload/schema rejection, sequential migration chains, migration source immutability, skipped/missing/future migration rejection, and staged file write/replace/load behavior.

The M2 domain runner currently passes 224 assertions, 0 failures. The M3 navigation runner passes 56 assertions, 0 failures, covering authored zone config, invalid geometry, bounds, obstacle inflation, deterministic A*, line-of-sight, path smoothing, click clamping, disconnected regions, invalid-input route preservation, held retarget throttling, same-cell typed waypoints, arrival and zero-lateral-momentum reversal.

The M4 combat runner passes 56 assertions, 0 failures, covering health bounds, damage outcomes, one-time death transitions, planar hit geometry, target selection, committed enemy telegraphs, leash and lifecycle transitions.

The M5 action runner passes 66 assertions, 0 failures, covering four baseline skill definitions, action phases, one-shot Active resolution, cooldown timing, action-speed scaling, cancellation matrix and grid-validated Evade.

The M2 runner passes 224 assertions, 0 failures, covering typed gameplay payload v1, typed SaveStore read/write, 17 authored Resource families, deterministic Resource-file discovery, cross-catalog graph validation, objective/passive cycle checks, detached restore snapshots and revision-checked all-or-nothing domain restore commits. `GameSaveProjection` now captures/restores the current migrated inventory/equipment/progression/campaign/player state; M9 boss/crafting/replay projection and export/platform persistence verification remain outstanding. Nested inventory/equipment/campaign/replay DTOs have strict shape validation. Rust RON import is explicitly out of scope.

The integrated M1–M8 scene smoke verifies click movement, marker lifecycle, explicit target selection without auto-attack, Basic Strike, Heavy Strike, Area Burst, Evade, lethal damage and delayed death presentation. The M8 scene smoke additionally verifies three-zone traversal, sequential two-spawn encounter progression, checkpoint/location activation, F5/F9 save/load and R checkpoint respawn. Add focused tests alongside each new domain contract.

The M6 item/inventory/loot runner passes 102 assertions, 0 failures, covering authored Resource loading, item/affix validation, u64 instance ID allocation, stack transactions, move/split/consume, equipment swaps and comparison, deterministic weighted loot, world pickup approach/collection, full-inventory retention, roll-once encounter drops and typed SaveGameState capture/restore.

The M7 progression/stat runner passes 59 assertions, 0 failures, covering authored passive DAG loading/validation, deterministic topological order, XP thresholds/multi-level clamping, attribute point conservation, passive prerequisite/dependent refund rules, respec, enemy XP idempotency, typed progression save/restore and combined item/equipment/progression stat aggregation.

The M8 campaign/world runner passes 76 assertions, 0 failures, covering the three-zone Eldersong manifest, detached navigation grids, zone reachability, objective DAG, spawn-specific objectives, multi-spawn encounter completion, transition gates/ranges, checkpoints, location triggers, death recovery, idempotent rewards, paid-XP reconciliation and campaign DTO compatibility. The M8 complete save/runtime runner passes 23 assertions, 0 failures, covering integrated inventory/equipment/progression/campaign/player capture, versioned JSON envelope roundtrip, atomic SaveStore slot write/load and fail-closed detached restore.


The M9 boss/crafting/replay suite passes 63 assertions, 0 failures. It covers authored boss/attack/recipe content, deterministic phase transitions and attack lifecycle, first-clear idempotency, station-gated crafting/material/rarity validation, deterministic affix/sequence behavior, Echo run identity/seed/entry cost, replay boss modifiers, completion/reward idempotency, no duplicate campaign XP/rewards, and legacy typed-save defaults. The M9 integrated scene smoke verifies boss engagement/selection/player skill damage/first clear, anvil tempering, Echo entry, active-run F5/F9 reconstruction and replay completion. The complete M1–M9 benchmark scene smoke passes with 0 failures.
