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

These are initial M2 foundations, not completion of domain, content catalog or persistence migration. Add focused tests alongside each new domain contract.
