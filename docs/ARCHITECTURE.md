# Technical Architecture

**Status:** Approved architectural direction; implementation details subject to phase validation  
**Last updated:** 2026-12-09

## 1. Repository and runtime boundaries

This repository contains two related but distinct applications:

1. **Development workbench at repository root:** existing React, TypeScript, Vite, and Three.js application used for prototyping and development support.
2. **Game runtime under `/game`:** Rust workspace containing the Bevy game and supporting crates.

The workbench must not become a runtime dependency of the game. Three.js prototype behavior is reference material only; gameplay behavior is implemented and validated in Bevy.

## 2. Intended Rust workspace

The initial workspace is planned as:

```text
game/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── crates/
│   ├── arpg_app/
│   ├── arpg_domain/
│   ├── arpg_content/
│   └── arpg_content_check/
├── assets/
├── docs/
└── tests/
```

Crate responsibilities:

| Crate | Responsibility | Dependency constraints |
|---|---|---|
| `arpg_app` | Bevy application, plugins, ECS systems, rendering, input, runtime orchestration | May depend on the other game crates and Bevy |
| `arpg_domain` | Pure domain types and deterministic game rules | Must not depend on Bevy or rendering/runtime crates |
| `arpg_content` | Content schemas, parsing, loading, ID handling, validation interfaces | Keep runtime coupling low; do not place gameplay ECS systems here |
| `arpg_content_check` | CLI or test-facing content validation entry point | May depend on content/domain crates; no Bevy runtime required |

This is the initial boundary, not a mandate to create empty abstractions. Add crates only when they provide a clear ownership or testing benefit.

## 3. Dependency and version policy

- Use a stable Rust toolchain and Rust edition 2024 unless a documented compatibility issue requires otherwise.
- Select and pin a Bevy release when the Rust workspace is created. Record the exact version in the workspace manifest/lockfile and update this document when intentionally upgrading.
- Do not copy API examples from a different Bevy release without checking them against the pinned version.
- Keep dependencies minimal. Add a dependency only when it solves a concrete requirement.
- Commit `Cargo.lock` for the game application/workspace.
- The root Node dependency graph remains independent of the Rust dependency graph.

## 4. Domain and ECS separation

The domain layer owns rules and concepts that can be expressed independently of Bevy: stable IDs, attributes, item/skill definitions, damage calculations, progression rules, and other deterministic logic.

The Bevy application owns runtime concerns: entities, components, resources, schedules, input, transforms, rendering, physics integration, and system orchestration.

Do not serialize Bevy's live ECS world as the save format. Define explicit, versioned save DTOs and map between runtime state and those DTOs.

## 5. Content and data

Content should be data-driven where iteration benefits from it. RON is the initial candidate for human-authored structured game content; JSON is the initial candidate for save DTO interchange/debugging. These are preferred starting points, not irreversible commitments.

Requirements:
- Stable, explicit IDs; do not use array positions or display names as persistent identity.
- Schema/content versioning where compatibility matters.
- Validation before content is used by the runtime.
- Useful error messages with file, field, and offending value where possible.
- Deterministic interpretation of gameplay-relevant content.
- No silent fallback for invalid required data.
- Separate authored source assets from generated/imported build artifacts.

glTF/GLB is the initial 3D asset interchange target. Asset pipeline details will be specified when production assets are introduced.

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
