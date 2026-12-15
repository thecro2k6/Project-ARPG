# Godot Project Structure and Conventions

**Status:** Godot 4.7.2 headless editor scan and initial domain tests verified; native visual validation pending

**Last updated:** 2026-12-15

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
- The first scene is only a primitive visual shell. It is not a final art benchmark or approved renderer decision.

## Current implementation status

The initial M2 domain slice includes `ContentId` parsing with the legacy `namespace.name` rules, a common `ContentDefinition` Resource header (content version, stable ID and display name), deterministic duplicate/header validation, a fail-closed `ContentCatalog` with stable-ID lookup, and a SplitMix64 `DeterministicRng` that matches the legacy Rust sequence and encounter seed derivation. A dependency-free `SceneTree` test runner currently passes 50 assertions across these contracts. This does not yet port domain combat, navigation, inventory, progression, campaign or persistence.

The forest clearing still uses primitive meshes and flat materials only. It has no player controller, navigation, collision, input routing, enemy AI, combat, UI, save system, imported art or production lighting. It is a startup shell, not a playable or approved visual benchmark.

## M0 validation still required

1. Confirm the installed executable reports Godot 4.7.2 Standard (not the .NET build).
2. Open `godot/project.godot` in the editor and confirm the project imports.
3. Run the configured main scene natively.
4. Keep the verified headless editor scan (`godot --headless --path godot --editor --quit-after 10`) and domain test runner (`godot --headless --path godot --script res://tests/run_tests.gd`) in the local validation workflow.
5. Inspect scene errors, resource warnings and renderer startup on the GTX 970; the headless dummy renderer currently logs a material diagnostic and is not visual evidence.
6. Capture the initial scene and record actual camera framing/performance.
7. Update the migration ledger only with observed evidence.
