# Technical Architecture

**Status:** Approved architectural direction; implementation details subject to phase validation  
**Last updated:** 2026-12-11

## 1. Repository and runtime boundaries

This repository contains two related but distinct applications:

1. **Development workbench at repository root:** existing React, TypeScript, Vite, and Three.js application used for prototyping and development support.
2. **Game runtime under `/game`:** Rust workspace containing the Bevy game and supporting crates.

The workbench must not become a runtime dependency of the game. Three.js prototype behavior is reference material only; gameplay behavior is implemented and validated in Bevy.

The embedded repository explorer under `src/data/` is a frozen Phase 0 bootstrap snapshot, not a synchronized mirror of `/game`. Its archive export is disabled because it omitted later Rust phases and previously carried obsolete licence metadata. The live `/game` tree is authoritative; do not use the explorer snapshot as implementation source.

## 2. Rust workspace under `/game`

The implemented workspace layout is:

```text
game/
├── Cargo.toml              # Workspace manifest (Bevy =0.20.1, edition 2024, MSRV 1.97.1)
├── rust-toolchain.toml     # Pinned Rust 1.100.1 toolchain (rustfmt, clippy; MSRV 1.97.1)
├── README.md               # Game build, run, and platform prerequisites
├── LICENSE
├── crates/
│   ├── arpg_app/           # Bevy application, plugins, combat, loot/pickup/UI, save/load orchestration
│   ├── arpg_domain/        # Pure Rust IDs & rules (no Bevy dependency)
│   ├── arpg_content/       # RON schemas, loader, and bundle validation
│   └── arpg_content_check/ # CLI RON validation binary
├── assets/
│   └── data/
│       ├── zones/          # RON zone metadata definitions
│       ├── skills/         # Phase 3 RON skill definitions
│       ├── enemies/        # Phase 3/4 RON enemy archetype definitions
│       ├── modifiers/      # Phase 4 RON item modifier definitions
│       ├── items/          # Phase 4 RON item base definitions
│       ├── loot_tables/    # Deterministic loot table definitions
│       ├── passives/       # Connected passive skill graph nodes
│       ├── campaigns/      # Campaign manifests and progression definitions
│       ├── objectives/     # Campaign objective definitions
│       ├── bosses/         # Boss encounter definitions
│       └── recipes/        # Crafting recipe definitions
├── Cargo.lock              # Cargo-generated workspace dependency lockfile
└── tests/
    └── fixtures/           # Valid and invalid RON regression fixtures
```

`game/Cargo.lock` is committed and is the reproducible dependency resolution for the game workspace.

Crate responsibilities:

| Crate | Responsibility | Dependency constraints |
|---|---|---|
| `arpg_app` | Bevy application, plugins, ECS systems, rendering, input, action/combat/AI, loot/pickup/inventory UI, progression/XP/UI, save/load | Depends on `bevy =0.20.1`, `arpg_domain`, `arpg_content`, `ron` |
| `arpg_domain` | Pure domain types (`ids`, `navigation`, `movement`, `combat`, `targeting`, `action`, `skills`, `evade`, `item`, `inventory`, `equipment`, `stats`, `loot`, `attributes`, `passives`, `progression`, `boss`, `crafting`, `replay`, `save`) and deterministic rules | Must not depend on Bevy or rendering/runtime crates |
| `arpg_content` | Content schemas (`zones`, `skills`, `enemies`, `modifiers`, `items`, `loot_tables`, `passives`, `campaigns`, `objectives`, `bosses`, `recipes`), RON parsing, loading, validation interfaces | Depends on `arpg_domain`, `ron`, `serde`; no Bevy ECS systems |
| `arpg_content_check` | CLI content validation entry point | Depends on `arpg_content`; no Bevy runtime required |

This is the initial boundary, not a mandate to create empty abstractions. Add crates only when they provide a clear ownership or testing benefit.

## 3. Dependency and version policy

- **Pinned Rust toolchain:** `1.100.1` in `game/rust-toolchain.toml`; the workspace minimum supported Rust version remains `1.97.1` in `game/Cargo.toml`.
- **Pinned Bevy version:** `bevy = "=0.20.1"` in `game/Cargo.toml` (with `ron = "0.12"` and `serde = "1.0"`).
- Do not copy API examples from a different Bevy release without checking them against `0.20.1`.
- Keep dependencies minimal. Add a dependency only when it solves a concrete requirement.
- Keep the committed `game/Cargo.lock` in sync with dependency changes; regenerate it with Cargo, never by hand.
- The root workbench uses Bun `1.4.5` and the committed `bun.lock`; the game uses Cargo and `game/Cargo.lock`. The two dependency graphs remain independent.

## 4. Domain and ECS separation

The domain layer owns rules and concepts that can be expressed independently of Bevy: stable IDs, attributes, item/skill definitions, damage calculations, progression rules, and other deterministic logic.

The Bevy application owns runtime concerns: entities, components, resources, schedules, input, transforms, rendering, physics integration, and system orchestration.

Do not serialize Bevy's live ECS world as the save format. Define explicit, versioned save DTOs and map between runtime state and those DTOs.

## 5. Content and data

Content should be data-driven where iteration benefits from it. RON is used for human-authored structured game content and, starting in Phase 4 (`ADR-P022`, superseding `ADR-P003`'s provisional JSON choice; bumped to `SaveFileV2` with explicit `SaveFileV1 -> SaveFileV2` migration in Phase 5 per `ADR-P027`), for versioned save snapshots using the existing `ron` dependency without adding extra serialization crates.

Requirements:
- Stable, explicit IDs; do not use array positions or display names as persistent identity.
- Schema/content versioning where compatibility matters.
- Validation before content is used by the runtime.
- Useful error messages with file, field, and offending value where possible.
- Deterministic interpretation of gameplay-relevant content.
- No silent fallback for invalid required data.
- Separate authored source assets from generated/imported build artifacts.

glTF/GLB is the initial 3D asset interchange target. Asset pipeline details will be specified when production assets are introduced.

Phase 7 extends the existing domain/content boundaries with pure-domain boss phase and attack state, atomic crafting operations over existing inventory/equipment/item models, and deterministic replay-run identity. Boss/recipe definitions remain authored RON content and must be validated before runtime use. SaveFileV5 now adds crafting sequence and replay state through explicit DTOs and V1–V4 migrations; live boss/ECS entities and renderer state are never serialized. Active replay reconstruction remains a runtime integration requirement.

## 6. Save/load

- Save data must be explicit DTOs, not a dump of Bevy entities/components/resources.
- Include a save schema version.
- Define migration behavior before making incompatible save changes.
- Treat missing, malformed, or future-version save files as recoverable errors with clear user-facing diagnostics.
- Do not claim save compatibility until migration and round-trip tests exist.

## 7. Testing strategy

- Unit-test pure domain rules in `arpg_domain`.
- Test content parsing and validation without launching the renderer.
- Add integration tests for cross-crate contracts and save/load.
- Use focused Bevy app tests for runtime systems where practical.
- Reserve manual smoke tests for rendering, input, camera, and end-to-end interaction.
- Every phase specification must identify automated and manual acceptance checks.

## 8. Asset and performance architecture

Prefer efficient, reusable materials and meshes; control shadow-casting lights, particle effects, texture memory, and simultaneous active entities. Profile representative scenes before setting hard budgets. Avoid premature optimization without measurements, but do not ignore the known modest-GPU target.

## 9. Architecture change control

A material change to crate boundaries, runtime engine, save strategy, content format, or repository layout requires:
1. A concise rationale.
2. Trade-offs and migration impact.
3. An entry in [Decision Log](DECISIONS.md).
4. Updates to affected phase specifications and documentation in the same change.
