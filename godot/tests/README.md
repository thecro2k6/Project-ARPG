# Godot Tests

The project uses a dependency-free GDScript test runner so deterministic domain contracts can be tested without selecting a third-party framework.

Run from the repository root:

```sh
godot --headless --path godot --script res://tests/run_tests.gd
godot --headless --path godot --script res://tests/navigation_tests.gd
godot --headless --path godot --script res://tests/combat_tests.gd
godot --headless --path godot --script res://tests/action_tests.gd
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

The M2 runner passes 224 assertions, 0 failures, covering typed gameplay payload v1, typed SaveStore read/write, 17 authored Resource families, deterministic Resource-file discovery, cross-catalog graph validation, objective/passive cycle checks, detached restore snapshots and revision-checked all-or-nothing domain restore commits. Scene-tree save projection, live-state capture orchestration and broader gameplay domain migration remain outstanding. Nested inventory/equipment/campaign/replay DTOs have strict shape validation. Rust RON import is explicitly out of scope.

The integrated M1/M3/M4/M5/M6/M7 scene smoke verifies click movement, marker lifecycle, explicit target selection without auto-attack, Basic Strike, Heavy Strike, Area Burst, Evade, lethal damage and delayed death presentation. Add focused tests alongside each new domain contract.

The M6 item/inventory/loot runner passes 99 assertions, 0 failures, covering authored Resource loading, item/affix validation, u64 instance ID allocation, stack transactions, move/split/consume, equipment swaps and comparison, deterministic weighted loot, world pickup approach/collection, full-inventory retention, roll-once encounter drops and typed SaveGameState capture/restore.

The M7 progression/stat runner passes 59 assertions, 0 failures, covering authored passive DAG loading/validation, deterministic topological order, XP thresholds/multi-level clamping, attribute point conservation, passive prerequisite/dependent refund rules, respec, enemy XP idempotency, typed progression save/restore and combined item/equipment/progression stat aggregation.
