# Project ARPG — Godot Runtime

Approved migration target: **Godot 4.7.2 Standard + statically typed GDScript 2.0**.

## Engine baseline

- Required development/runtime baseline: Godot **4.7.2 Standard**.
- Godot .NET/C# is explicitly excluded; the .NET SDK is not a project dependency.
- Godot 4.8 Standard may be evaluated near completion through a separate compatibility/regression gate.
- Renderer selection remains deferred until the GTX 970 4 GB visual/performance benchmark.

## Current state

- M0 bootstrap is accepted: Godot 4.7.2 Standard opens the project in the native editor and runs the main scene on Vulkan 1.4 / Forward+ using the NVIDIA GTX 970.
- A clean 1280×720 engine-level GPU viewport capture is stored at `../docs/evidence/m0-godot-4.7.2-gtx970.png`. The native runtime exits 0 without the material diagnostic seen in headless mode.
- The headless editor import succeeds and the dependency-free test runner passes 50 assertions. The headless dummy renderer still emits `Parameter "material" is null` while exiting 0; this has not reproduced in native Vulkan execution or the GPU viewport capture.
- Initial M2 domain port: stable `ContentId`, common `ContentDefinition` Resource header, deterministic `ContentCatalogValidator` and fail-closed `ContentCatalog` lookup, plus Rust-compatible SplitMix64 RNG.
- Gameplay, navigation, combat, inventory, progression, campaign, persistence and production art are not yet ported.
- `game/` remains the untouched Rust/Bevy behavioral reference. The root workbench remains separate.

## Validation on the development PC

Executable: `godot --version` → `4.7.2.stable.official.ed1daf0bf`.

```sh
# Native editor and main scene
godot --path godot --editor
godot --path godot --verbose --quit-after 10

# Headless import and domain tests
godot --headless --path godot --editor --quit-after 10
godot --headless --path godot --script res://tests/run_tests.gd
godot --headless --path godot --quit-after 5
```

The headless editor scan completed successfully. The domain test runner passed **50 assertions, 0 failures**. The native editor opened the project and the main scene ran on Vulkan 1.4 / Forward+ using the GTX 970, exiting 0. A clean 1280×720 engine-level viewport capture is retained under `../docs/evidence/`. The headless dummy renderer still logs a material diagnostic while exiting 0; it does not reproduce in the native Vulkan run. M0 is accepted; M1 performance measurement and visual benchmark approval remain pending.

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
