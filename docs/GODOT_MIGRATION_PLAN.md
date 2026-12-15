# Godot Migration Plan

**Status:** Approved direction; M0 scaffold staged on migration branch, validation pending  
**Last updated:** 2026-12-14

## 1. Objective

Replace the Rust/Bevy game runtime with a Godot 4.7.2 Standard project implemented in statically typed GDScript 2.0, while preserving approved gameplay contracts, deterministic rules, data integrity and save semantics. Establish the warm-fantasy hand-painted 3D visual benchmark before large-scale asset production or broad runtime porting.

This is a staged migration, not a claim that the existing Rust phases are complete in Godot.

## 2. Source-of-truth hierarchy

1. Product, engine and art decisions in Project Charter, Decision Log, Art Direction and Architecture.
2. Gameplay behavior and acceptance requirements in existing phase specifications, after translating engine-specific instructions.
3. Existing Rust source and tests as evidence of historical behavior, edge cases and known defects—not as instructions to reproduce Bevy architecture.
4. Godot implementation and its own automated/native verification evidence.

If the Rust implementation conflicts with an approved decision or phase contract, document and resolve the conflict before porting.

## 3. Repository safety and coexistence

- Godot project root: `godot/` (initial scaffold is present on `migration/godot-gdscript-warm-fantasy`).
- Keep `game/` unchanged as the legacy reference during initial bootstrap.
- Do not delete Cargo manifests, Rust source, fixtures, lockfiles or historical docs as part of bootstrap.
- Do not create a Godot project inside the Rust workspace.
- Keep the root React/TypeScript/Three.js workbench isolated. Its retention, integration or removal is not decided by this migration.
- Preserve Git history. A future Rust archival/removal change requires a separate parity review and explicit approval.

## 4. Approved engine and implementation baseline

- Use **Godot 4.7.2 Standard** for all migration implementation and validation until a separately approved engine upgrade.
- Use statically typed **GDScript 2.0**. Godot .NET/C#, C# scripts, assemblies and .NET runtime dependencies are out of scope.
- Do not rely on APIs or behavior introduced after Godot 4.7.2.
- Godot **4.8 Standard** may be evaluated near project completion. Evaluate it on a separate branch, record the exact version, verify project import and all scenes/scripts, run the complete regression suite, and compare rendering/performance before approving the upgrade.
- Do not upgrade the project baseline mid-migration merely because a newer patch or minor release is available.
- Renderer selection remains deferred until the GTX 970 visual/performance benchmark.

## 5. Porting principles

- Port behavior, invariants and acceptance tests—not syntax or framework structure.
- Translate Bevy ECS responsibilities into cohesive Godot scenes, Nodes, Resources and typed GDScript classes.
- Keep deterministic domain rules independent of scene-tree iteration order, physics callback order, wall-clock time and Node instance IDs.
- Use stable authored IDs for content and persistent references.
- Keep runtime visuals and scene instances out of save files.
- Validate required content before enabling gameplay; fail closed on invalid catalogs.
- Use Godot Resources for authored definitions where suitable; preserve human-editable data and schema validation.
- Keep asset generation and provenance external to the game runtime.

## 6. Milestones

### M0 — Bootstrap and migration controls
**State:** In progress — Godot 4.7.2 headless editor scan and domain test runner verified; native editor/game visual checks remain pending.

Deliver repository inventory and current branch/working-tree status; Godot 4.7.2 Standard project with exact version recorded; GDScript typing, folder/scene naming and input conventions; headless import/project validation and a minimal test harness; migration ledger mapping every existing feature/system to Not started, In progress, Verified or Accepted. Do not modify the Rust reference or root workbench.

Initial scaffold includes `godot/project.godot`, main and forest benchmark scenes, typed GDScript bootstrap/camera scripts, and scripts/resources/assets/tests directories. The initial M2 slice includes strict stable content IDs, a common authored `ContentDefinition` Resource header, deterministic common-header validation, fail-closed `ContentCatalog` lookup, and a SplitMix64 `DeterministicRng` matching the legacy Rust sequence and encounter seed derivation. The forest scene remains primitive-only and is not a playable or approved visual benchmark.

Exit evidence: Godot opens the project, headless import/check succeeds, minimal test harness runs, and repository boundaries are documented. Version, commands and outputs must be recorded. Current evidence: Godot `4.7.2.stable.official.ed1daf0bf`; `godot --headless --path godot --editor --quit-after 10` completed the editor scan; `godot --headless --path godot --script res://tests/run_tests.gd` passed 50 assertions. A headless main-scene run exited 0 but emitted a dummy-renderer material diagnostic. Native editor/game launch and GPU/visual checks remain pending.

### M1 — Visual benchmark
Build a compact isometric forest clearing with terrain, grass, flowers, trees, rocks, stream and ancient stonework; one player placeholder; one enemy placeholder with readable telegraph; one basic attack and one magical ability; camera, lighting, shadows, materials and colour treatment aligned with ART_DIRECTION.md. Use original or legally usable temporary assets. Capture performance on GTX 970 where possible.

Exit evidence: visual review confirms intended style/readability; measured performance and renderer trade-offs are recorded. Do not expand production art before this gate.

### M2 — Domain, content and persistence foundation
**State:** In progress — stable ID parsing, common Resource headers, deterministic validation, fail-closed stable-ID catalog lookup and bit-compatible SplitMix64/encounter seed derivation are implemented; gameplay primitives and persistence remain outstanding.

Port stable IDs, deterministic primitives, resource catalogs, validation, explicit save DTOs, schema versioning, atomic writes and migrations. Build tests before connecting all systems to scene UI/runtime.

### M3 — Player, camera and navigation
Port click-to-move, grid navigation, obstacle handling, path retargeting, camera follow and zone bounds. Preserve deterministic path tie-breaks and movement invariants.

### M4 — Combat and enemy foundation
Port health, damage, explicit player actions, target selection, enemy lifecycle, feedback and baseline enemy behavior. Selection must never auto-attack.

### M5 — Skills and combat identity
Port skill data, spatial targeting, action phases, evade, interruption/cancellation policies, enemy telegraphs and combat readability.

### M6 — Equipment, inventory and loot
Port item identity, inventory/equipment transactions, affixes, deterministic weighted loot, pickup interaction and save/load behavior.

### M7 — Character progression
Port XP, leveling, attributes, passive graph, stat aggregation, refunds/respec and persistence.

### M8 — Campaign and world progression
Port connected zones, transitions, objectives, encounter lifecycle, checkpoints, death recovery and idempotent rewards.

### M9 — Boss, crafting and replay
Port boss state machine and committed telegraphs, first-clear rewards, station-gated crafting, Echo replay economy and safe replay persistence/reconstruction.

### M10 — Polish, optimization and release
Complete animation, UI, audio, accessibility, performance profiling, asset/license audit, save integrity, packaging and release verification.

## 7. Migration ledger

Maintain `docs/MIGRATION_LEDGER.md` with legacy feature/system and source reference, required behavior/invariants, Godot target scene/script/resource, automated tests, manual/native acceptance scenario, status, known gaps and evidence links/commit.

Do not mark a system Accepted until both automated and required manual evidence are recorded. Preserve known legacy defects as explicit migration tests or documented exclusions; do not silently port defects.

## 8. Data and save migration

- Inspect actual Rust RON schemas and fixtures before designing Godot Resources or save DTOs.
- Preserve stable IDs and gameplay semantics; do not assume Godot Resource UIDs are durable game identity.
- Select the new save representation and migration policy before writing the persistence port.
- If importing legacy player saves is required, implement and test an explicit RON-to-new-format converter. Do not assume a direct format change is backward compatible.
- Test malformed, missing, duplicate, future-version and partially written save cases.
- Do not mutate live gameplay state until the complete candidate save has passed validation.

## 9. Asset pipeline boundaries

Project ARPG uses Blender and GLB/glTF for engine-ready 3D assets. ComfyUI may generate concept references and assist texture creation under a documented model/node license inventory. AssetGen remains an independent, engine-neutral generator/transfer/provenance tool; the game consumes approved output files and does not call AssetGen at runtime. Do not duplicate the generation/synchronization workflow already being developed in AssetGen or Ashes of the Damned. Each game retains separate art direction, asset specifications, approval and license records. Zero-budget operation is a constraint: do not introduce paid APIs, subscriptions, hosted inference or commercial assets without explicit approval.

## 10. Open decisions and gates

- Root workbench retention/removal/integration.
- Renderer after environment inspection/benchmark.
- Test harness/framework after M0 feasibility review.
- Godot Resource versus external text format for each content category.
- Final save DTO encoding and whether legacy RON save import is required.
- Exact camera projection/angle and performance budgets after M1.
- Godot 4.8 upgrade evaluation near completion; no upgrade is authorized or assumed before the compatibility gate.
