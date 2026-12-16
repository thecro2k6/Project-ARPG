# Godot Tests

The project uses a dependency-free GDScript test runner so deterministic domain contracts can be tested without selecting a third-party framework.

Run from the repository root:

```sh
godot --headless --path godot --script res://tests/run_tests.gd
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

The runner currently passes 213 assertions, 0 failures. Coverage includes typed gameplay payload v1, typed SaveStore read/write, 17 authored Resource families, deterministic Resource-file discovery, cross-catalog graph validation, objective/passive cycle checks, detached restore snapshots and revision-checked all-or-nothing domain restore commits. Scene-tree projection, live-state capture orchestration and broader gameplay domain migration remain outstanding. Nested inventory/equipment/campaign/replay DTOs now have strict shape validation. Rust RON import is explicitly out of scope. Add focused tests alongside each new domain contract.
