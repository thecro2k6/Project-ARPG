# Development Roadmap

**Status:** Rebased for Godot migration  
**Last updated:** 2026-12-14

## Current execution state

**Current milestone: Godot migration bootstrap and visual benchmark — Not started.**

The previous Rust/Bevy Phase 0–7 implementation is retained as a reference snapshot. It is not the active target runtime and its phase status does not transfer to Godot. No Godot phase is accepted until its own source, tests and required runtime evidence exist.

See [Godot Migration Plan](GODOT_MIGRATION_PLAN.md), [Project Status](PROJECT_STATUS.md) and [Decision Log](DECISIONS.md).

## Migration workstream

### M0 — Repository and Godot bootstrap
- Inspect current repository and available disk/tooling before creating project files.
- Establish a clean Godot 4.7 GDScript project (not .NET/C#).
- Pin/document the exact compatible Godot 4.7 patch.
- Establish project settings, input map, scene conventions, typed GDScript standards and headless validation.
- Keep /game Rust and root workbench untouched.
- Add a migration status ledger mapping every existing gameplay requirement to Godot implementation and evidence.

### M1 — Visual benchmark and art foundation
- Build a small isometric forest clearing with terrain, trees, rocks, flowers and ancient stonework.
- Add one playable character placeholder, one enemy placeholder, one basic attack and one magical ability.
- Establish camera projection/angle/zoom, lighting, shadows, material response, texture import settings and colour grading.
- Use original or legally usable temporary assets; do not block the scene on final production assets.
- Measure performance on the GTX 970 target where possible.
- Obtain visual approval before expanding environment and character production.

### M2 — Domain, content and persistence foundation
Port stable IDs, typed domain models, validation and deterministic primitives. Establish Godot Resource schemas/catalog loading and fail-closed validation. Establish versioned save DTOs, atomic writes and explicit migrations; test before connecting UI/runtime.

### M3 — Player, camera and navigation
Port click-to-move, deterministic grid A*, obstacle handling, path smoothing/waypoint following and camera follow/clamping. Preserve retargeting, walkability, no-corner-cutting and deterministic tie-break contracts. Validate scene collision and ground picking.

### M4 — Combat and enemy foundation
Port explicit action requests, health/damage, enemy lifecycle and readable feedback. Target selection must not auto-attack. Preserve movement/action coexistence and active evade semantics.

### M5 — Skills and combat identity
Port skill definitions, spatial targeting, action phases, interruption/cancellation policies, cooldowns/resources as specified, and enemy telegraphs. Validate readable combat at the isometric camera scale.

### M6 — Equipment, inventory and loot
Port item identity, inventory/equipment transactions, affix rules, deterministic weighted loot and pickup interactions. Verify atomic failure behavior and no item duplication/loss.

### M7 — Character progression
Port XP/leveling, attributes, passive graph, stat aggregation, respec constraints and persistence.

### M8 — Campaign and world progression
Port zone topology/transitions, encounters, objectives, checkpoints, death recovery and idempotent rewards.

### M9 — Boss, crafting and replay
Port boss phase/attack state machine, committed telegraphs, first-clear reward, station-gated crafting and Echo replay economy. Implement durable replay state/reconstruction or retain explicit save restrictions until safe reconstruction is proven.

### M10 — Polish, optimization and release
Complete visual/audio/UI polish, accessibility, performance profiling, asset/license audit, save integrity, packaging and release validation.

## Phase exit rule

A migration milestone is complete only when its Godot implementation exists, automated tests and content validation pass, required native/manual acceptance checks are executed, and documentation records evidence and limitations. Do not mark former Rust phases as Godot-complete. PC-only checks may remain pending while source work continues, but must be labelled not run/not verified.
