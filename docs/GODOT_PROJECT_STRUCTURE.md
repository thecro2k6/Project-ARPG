# Godot Project Structure and Conventions

**Status:** Initial scaffold committed on `migration/godot-gdscript-warm-fantasy`; editor validation pending  
**Last updated:** 2026-12-14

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

## Current scaffold limitations

The forest clearing uses primitive meshes and flat materials only. It has no player controller, navigation, collision, input routing, enemy AI, combat, UI, save system, imported art or production lighting. It exists to establish project loading and an initial framing target, not to represent a playable milestone.

## M0 validation still required

1. Confirm the installed executable reports Godot 4.7.2 Standard (not the .NET build).
2. Open `godot/project.godot` in the editor and confirm the project imports.
3. Run the configured main scene natively.
4. Run the verified headless project/editor check and record exact command/output.
5. Inspect scene errors, resource warnings and renderer startup on the GTX 970.
6. Capture the initial scene and record actual camera framing/performance.
7. Update the migration ledger only with observed evidence.
