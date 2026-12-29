# Godot Project Structure and Conventions

**Status:** M0, M1 and M2 accepted; M3 navigation and world traversal is in progress.

**Last updated:** 2026-12-17

## Approved runtime

- Engine: **Godot 4.7.2 Standard**.
- Language: **GDScript 2.0**, statically typed by default.
- Godot .NET/C# and .NET runtime dependencies are excluded.
- New runtime root: `godot/`.
- Legacy Rust/Bevy remains under `game/` as reference only.
- Root React/TypeScript/Three.js workbench remains separate and undecided.
- Renderer choice remains open pending a visual/performance benchmark on GTX 970 4 GB.
- Godot 4.8 Standard may be evaluated near completion on a separate branch after the 4.7.2 baseline and regression suite are established.

## Structure

```text
godot/
├── project.godot
├── .gitignore
├── README.md
├── scenes/
│   ├── main/
│   │   └── main.tscn
│   └── world/
│       └── benchmark_forest.tscn
├── scripts/
│   ├── application/
│   ├── domain/
│   ├── gameplay/
│   ├── world/
│   └── presentation/
│       └── camera/
├── resources/
│   ├── definitions/
│   └── zones/
├── assets/
│   ├── models/
│   ├── materials/
│   ├── textures/
│   ├── animations/
│   ├── audio/
│   └── vfx/
└── tests/
```

This is a starting organization, not a requirement to create a script or abstraction for every folder. Keep assets near their owning scenes when that improves maintainability; move shared assets into typed categories only when reuse is real.

## Ownership boundaries

| Area | Responsibility |
|---|---|
| Scenes | Composition, lifecycle, world/actor/UI presentation |
| Application | Startup, transitions and orchestration |
| Domain | Deterministic rules, transactions, IDs, validation and value models |
| Gameplay | Player/enemy runtime integration, input, physics and action coordination |
| Presentation | Camera, animation, audio, UI and VFX presentation |
| Resources | Authored definitions, zone metadata and catalogs |
| Assets | Source/imported visual and audio content with provenance |
| Tests | Domain, resource, persistence and scene/integration tests |

## GDScript conventions

- Type exported properties, fields, parameters and return values wherever practical.
- Use typed arrays such as `Array[ItemDefinition]` when collection element types are known.
- Use explicit types when inference would be ambiguous; `:=` is suitable when the assigned expression clearly determines the type.
- Prefer small cohesive scripts and explicit dependencies.
- Avoid broad mutable global state and unnecessary Autoloads.
- Use signals for decoupled notifications, not hidden authoritative state mutation.
- Do not make deterministic rules depend on scene-tree order or physics callback order.
- Use Resources for authored data when inspector editing and serialization benefits are appropriate; retain explicit stable IDs and catalog validation.

## Naming and input conventions

- Directory names, script filenames, scene filenames and Resource filenames use lowercase `snake_case`.
- GDScript class names and scene node names use `PascalCase`.
- Variables, functions, signals and input-action identifiers use lowercase `snake_case`; constants use `UPPER_SNAKE_CASE`.
- Input actions are named for player intent rather than physical keys (for example, `move_to` or `primary_attack`). M3 uses left mouse press/hold/release for move/retarget/continue; Space and Q remain M1 benchmark combat demonstrations.
- Keep scene names descriptive and role-based (for example, `main.tscn`, `benchmark_forest.tscn`); avoid generic numbered scene names.

## Scene and asset conventions

- Use small scenes with clear ownership. Compose larger scenes from reusable sub-scenes.
- Keep scene-local assets near the scene when they are not genuinely shared.
- Use Blender to GLB/glTF 2.0 as the engine interchange path.
- Preserve source assets and license/provenance records.
- AssetGen is external and engine-neutral; this runtime consumes approved files only and never requires AssetGen to run.
- Do not duplicate the asset-generation/synchronization pipeline already developed in AssetGen or Ashes of the Damned.

## Visual constraints

- Warm fantasy, stylized hand-painted 3D, fixed-angle isometric presentation.
- Lush and inviting environments, ancient/mysterious landmarks, vibrant magic and readable threats.
- Dark/corrupted spaces are contrast, not the default world identity.
- No photorealistic or childish/cartoonish drift.
- GTX 970 4 GB VRAM and 16 GB RAM are important constraints. 1080p/60 FPS remains provisional.
- M1 is an accepted deterministic procedural low-poly migration benchmark, not final hand-painted art or an approved renderer decision. Directional shadows remain disabled pending quality tuning. Sustained performance certification remains deferred.

## Current implementation status

The M2 domain slice includes `ContentId` parsing with legacy `namespace.name` rules, a common `ContentDefinition` Resource header (content version, stable ID and display name), deterministic duplicate/header validation, a fail-closed `ContentCatalog` with stable-ID lookup, and a SplitMix64 `DeterministicRng` matching the legacy Rust sequence and encounter seed derivation. The persistence foundation now includes `SaveDocument`, strict JSON envelope codec, sequential migration runner, staged same-directory replacement through `SaveStore`, and `Unsigned64Codec` for full-width u64 bit patterns. The dependency-free `SceneTree` runner passes 224 assertions, 0 failures. Typed gameplay payload v1, typed SaveStore read/write, 17 authored Resource families, `ContentResourceLoader`, cross-catalog reference/DAG validation and detached catalog-validated restore candidates are implemented. `SaveRuntimeState` adds revision-checked all-or-nothing domain restoration. M3 navigation, M4 health/enemy lifecycle, M5 skills/actions/Evade, M6 item/inventory/equipment/loot/pickup, M7 XP/attributes/passive/stat aggregation and M8 campaign/world progression are implemented in the migration benchmark. `GameSaveProjection` now captures/restores inventory, equipment, progression, campaign, player health and position. M9 boss/crafting/replay integration and export/platform persistence verification remain outstanding; manual native acceptance is pending. Inventory, equipment, campaign and replay save data now use typed nested DTOs with strict payload-shape validation. Godot JSON persistence is a new save lineage; Rust RON import is explicitly out of scope.

The M1 forest clearing remains the accepted procedural playable migration benchmark and now hosts the M3–M8 migration slice. M3 adds deterministic `NavGrid2D` A*, obstacle inflation, connected-component reachability, click clamping, path smoothing, scalar-speed `PlanarMovementState`, held-cursor retargeting, authored `ZoneNavigationDefinitionResource` bounds/obstacles and camera edge-clamped follow. M4–M8 add combat, skills/actions, inventory/equipment/loot, progression/passives, campaign/world traversal, checkpoints, location triggers, death recovery and current-state save/load. M3 tests pass 56 assertions; M4 56; M5 66; M6 102; M7 59; M8 campaign 76 and save/runtime 23. Integrated scene smoke passes 0 failures. Native mouse/keyboard playtest and user acceptance remain pending. `GameSaveProjection` captures/restores the current migrated inventory/equipment/progression/campaign/player state; M9 boss/crafting/replay and export-target persistence verification remain outstanding. The scene remains temporary low-poly art; production animation, imported production art and final lighting/shadows are not implemented. Sustained performance certification is deferred. See `docs/evidence/M1_BENCHMARK_NOTES.md`.

## M0 validation evidence (accepted 2026-12-15)

- Godot Standard version: `4.7.2.stable.official.ed1daf0bf`.
- Native editor opened the project and loaded the main scene and scene tree.
- Native runtime selected Vulkan 1.4 / Forward+ on the GTX 970 and exited 0.
- A clean 1280×720 engine-level viewport capture is stored at `docs/evidence/m0-godot-4.7.2-gtx970.png` (SHA-256: `637b093bd214d21a59fa5beb034785f3bb147d3fb502362eecd587cf8ba78e49`).
- Headless editor import completed; the dependency-free domain test runner passed 50 assertions at M0 acceptance; the current expanded runner passes 224 assertions.
- The headless dummy renderer reproducibly logs `Parameter "material" is null` while exiting 0. Native Vulkan execution and engine-level viewport capture do not reproduce it. Treat it as a headless dummy-renderer diagnostic unless a native reproduction is found.
- X11 desktop captures of the accelerated window showed vertical banding; the engine-level viewport capture was clean, isolating this to the desktop capture/compositing path.
- M0 and M1 are accepted. M1 acceptance is limited to the playable migration test runtime; it does not approve production art, finalize renderer selection, or certify sustained performance.
