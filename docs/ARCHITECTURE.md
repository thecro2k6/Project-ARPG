# Technical Architecture

**Status:** Approved target architecture for Godot migration  
**Last updated:** 2026-12-14

## 1. Target runtime

- **Engine:** Godot 4.7 (use the latest compatible stable 4.7 patch release).
- **Language:** GDScript 2.0. Use static typing for exported properties, fields, parameters, return values, collections and public APIs wherever practical.
- **Renderer:** Select and lock the renderer after the visual benchmark. Start with the renderer path that best supports the GTX 970 4 GB target.
- **Primary target:** PC, including Linux development.
- **C#/.NET:** Not part of the approved target. Do not create a .NET Godot project or introduce C# as a parallel runtime.

## 2. Repository boundaries and migration state

The repository currently contains the legacy Rust/Bevy runtime under /game, a root React/TypeScript/Vite/Three.js workbench, and project-wide documentation under /docs.

During migration, add the Godot project in a clearly identified location (planned /godot, subject to inspection of current repository contents). Do not overwrite or repurpose /game until the new project is bootstrapped and migration policy is reviewed.

The Rust implementation is a **reference**, not the target runtime. Preserve its domain behavior, data semantics, tests and known limitations as migration inputs. Do not continue adding primary game features to Rust. Do not delete the Rust workspace or its history until Godot parity and archival requirements have been explicitly reviewed.

The workbench disposition is unresolved. Keep it isolated; do not make it a runtime dependency or remove it without a separate decision.

## 3. Godot project structure (proposed)

Use focused directories for scenes (bootstrap, world, player, enemies, UI, interactions), scripts (app, domain, gameplay, navigation, combat, persistence, content), resources (definitions, zones, skills, enemies, items, progression), assets (models, materials, textures, animations, audio, VFX) and tests. Adapt only when actual requirements justify it; do not create empty abstractions solely to match a diagram.

## 4. Runtime and domain boundaries

- **Scene layer:** Godot scenes and Nodes own presentation, lifecycle, transforms, input integration, animation, audio, VFX and engine-facing physics.
- **Domain layer:** typed GDScript classes/resources own deterministic rules and value models. Prefer RefCounted, Resource or plain typed objects where a Node is not required.
- **Application orchestration:** focused nodes/services coordinate domain operations and scene effects. Avoid a single global manager that owns unrelated systems.
- **Signals:** use signals for decoupled notifications; keep authoritative state changes explicit and testable.
- **Autoloads:** reserve for genuinely application-wide services. Avoid global mutable gameplay state.
- **Physics:** use Godot physics for runtime collision/query needs, but retain deterministic grid/pathfinding contracts where required. Do not assume physics query order is deterministic.
- **Navigation:** preserve explicit navigation invariants from existing specifications (walkability, obstacle handling, no corner cutting, deterministic tie-breaks) unless a measured design decision supersedes them.

Domain rules should be testable without rendering or launching the full game scene wherever practical. A test runner and testing framework will be selected during bootstrap; do not add an unreviewed third-party framework by default.

## 5. Content and asset formats

- Use typed custom Godot Resources (.tres for editable text resources where suitable; .res only where justified) for authored gameplay definitions.
- Use stable, explicit IDs. Display names and NodePaths are not identity.
- Validate resource catalogs and cross-references before runtime use. Invalid required data must produce actionable errors and fail closed.
- Use GLB/glTF 2.0 as the primary interchange format from Blender to Godot.
- Keep source .blend files and editable texture sources outside imported/generated engine caches.
- Use hand-painted or hand-painted-looking albedo and supporting material maps; texture and mesh budgets are defined by profiling.
- AssetGen remains an independent, engine-neutral generation/transfer/provenance utility. Project ARPG owns its art direction, per-asset specifications, approval criteria and asset register. The game must not require AssetGen to run.
- Do not duplicate AssetGen or the asset workflow already used by Ashes of the Damned. Reuse shared tools only through documented, engine-neutral interfaces and preserve each game's distinct art direction and asset ownership.

## 6. Determinism and persistence

- Preserve deterministic domain algorithms where gameplay contracts require them (loot selection, progression transactions, replay seeds, stable IDs and campaign rewards).
- Avoid dependence on wall-clock time, scene-tree iteration order, physics callback order or transient instance IDs for gameplay outcomes.
- Define explicit save DTOs with a schema version. Never serialize the live scene tree or raw Node state as the save format.
- Use a documented, tested atomic-write strategy and explicit migrations. JSON is the initial candidate for readable save DTOs; final format and write semantics are confirmed during persistence porting.
- Treat malformed, incompatible and future-version saves as recoverable errors with clear diagnostics. Validate the complete snapshot before mutating live state.

## 7. Testing and validation

- Unit-test pure domain rules and deterministic algorithms without a rendered scene.
- Test resource parsing/catalog validation and save migrations independently.
- Add scene/integration tests for input, physics, navigation, combat orchestration and UI capture.
- Run headless tests where possible; retain native visual/manual checks for camera, lighting, materials, animation, collision and complete gameplay loops.
- Do not claim a phase accepted without recorded automated and required manual evidence.
- Pin Godot-specific commands and test framework after bootstrap; do not guess command-line flags.

## 8. Performance and rendering

The low-end reference is GTX 970 4 GB VRAM / 16 GB system RAM. The 1080p/60 FPS target is provisional. Benchmark representative scenes before locking renderer, shadows, texture sizes/compression/VRAM residency, mesh complexity, draw calls, material count, shadow-casting lights, transparency, particles, post-processing, enemy count, navigation work and physics queries.

Prefer quality from silhouette, composition, painted textures, colour, lighting discipline and strong art direction. Do not compensate for weak asset cohesion with expensive post-processing.

## 9. Architecture change control

Material changes to engine, language, repository layout, persistence, content formats or runtime boundaries require a decision-log entry and same-change documentation updates. Gameplay behavior remains governed by the approved game design and phase acceptance contracts, not by engine defaults.
