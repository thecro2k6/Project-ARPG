# Project ARPG — Godot Runtime

Approved migration target: **Godot 4.7.2 Standard + statically typed GDScript 2.0**.

## Engine baseline

- Required development/runtime baseline: Godot **4.7.2 Standard**.
- Godot .NET/C# is explicitly excluded; the .NET SDK is not a project dependency.
- Godot 4.8 Standard may be evaluated near completion through a separate compatibility/regression gate.
- Renderer selection remains deferred until the GTX 970 4 GB visual/performance benchmark.

## Current state

- The project imports through the Godot 4.7.2 headless editor scan.
- The primitive warm-fantasy forest scene starts in a headless runtime smoke test; the dummy headless renderer emits a material diagnostic, so this is not visual/GPU validation.
- Initial M2 domain port: stable `ContentId`, common `ContentDefinition` Resource header, deterministic `ContentCatalogValidator` and fail-closed `ContentCatalog` lookup.
- Dependency-free test runner currently passes 50 assertions covering ID parsing, namespace validation, content headers, duplicate rejection, deterministic diagnostics, catalog lookup, SplitMix64 output parity, bounded rolls and encounter seed derivation.
- Gameplay, navigation, combat, inventory, progression, campaign, persistence and production art are not yet ported.
- `game/` remains the untouched Rust/Bevy behavioral reference. The root workbench remains separate.

## Validation on the development PC

Executable: `godot --version` → `4.7.2.stable.official.ed1daf0bf`.

```sh
godot --headless --path godot --editor --quit-after 10
godot --headless --path godot --script res://tests/run_tests.gd
godot --headless --path godot --quit-after 5
```

The editor scan completed successfully. The domain test runner passed **50 assertions, 0 failures**. The headless main-scene smoke test exited 0 but logged a dummy-renderer material diagnostic; native editor launch, actual GPU rendering, GTX 970 performance and human visual review remain pending.

## Structure

- `scenes/` — runtime scene composition.
- `scripts/application/` — startup and orchestration.
- `scripts/domain/` — deterministic gameplay rules, IDs and validation.
- `scripts/gameplay/` — Godot-facing actor/system integration.
- `scripts/presentation/` — camera, UI and visual feedback.
- `resources/` — typed authored definitions and zone data.
- `assets/` — source/imported visual and audio content.
- `tests/` — dependency-free domain test runner and future integration tests.

See `../docs/GODOT_MIGRATION_PLAN.md`, `../docs/GODOT_PROJECT_STRUCTURE.md` and `../docs/MIGRATION_LEDGER.md` before extending the runtime.
