# Godot Migration Plan

**Status:** Approved direction; M0–M2 accepted; M3–M9 feature implementation delivered and automated-test verified. M10 native acceptance/stabilization is in progress on `migration/godot-gdscript-warm-fantasy`.
**Last updated:** 2026-12-29

## 1. Objective

Replace the Rust/Bevy game runtime with a Godot 4.7.2 Standard project implemented in statically typed GDScript 2.0, while preserving approved gameplay contracts, deterministic rules, data integrity and save semantics. Establish the warm-fantasy hand-painted 3D visual benchmark before large-scale asset production or broad runtime porting.

The gameplay feature port is implemented through M9. This does not yet establish full native functional parity or formal migration acceptance; M10 is reserved for native defect correction and acceptance.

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
- Native M1 benchmark evidence on GTX 970 / Vulkan Forward+ recorded 100 FPS at 1280×720 in both initial and refined captures; the latest user-reported runtime screenshot also showed FPS pegged at 100. Treat this as demonstrated benchmark performance at the observed ceiling, not sustained frametime/1% low or 1080p certification. Renderer selection remains open pending a representative scene and visual/performance comparison.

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
**State:** Accepted — editor, native runtime, GPU viewport capture, headless import and domain test runner verified 2026-12-15.

Delivered the repository inventory and branch/working-tree baseline; Godot 4.7.2 Standard project; statically typed GDScript conventions; folder, scene, node and input naming conventions; headless import/project validation; a dependency-free test harness; and a migration ledger covering the legacy feature areas. The Rust reference and root workbench were not modified.

Initial scaffold includes `godot/project.godot`, main and forest benchmark scenes, typed GDScript bootstrap/camera scripts, and scripts/resources/assets/tests directories. The initial M2 slice includes strict stable content IDs, a common authored `ContentDefinition` Resource header, deterministic common-header validation, fail-closed `ContentCatalog` lookup, and a SplitMix64 `DeterministicRng` matching the legacy Rust sequence and encounter seed derivation. The forest scene subsequently became the M1 procedural playable benchmark. M1 acceptance covers this migration test runtime only; it does not approve production art or select a renderer.

**Acceptance evidence (2026-12-15):**
- Godot executable: `4.7.2.stable.official.ed1daf0bf` (Standard build).
- Native editor: opened `godot/project.godot`; editor window title showed `main.tscn - Project ARPG`; scene tree and resources loaded.
- Native runtime: `godot --path godot --verbose --quit-after 10` exited 0 using Vulkan 1.4 / Forward+ on NVIDIA GeForce GTX 970. Main scene, forest scene and both scripts loaded; no native material/parser/resource error was emitted.
- GPU viewport capture: 1280×720 PNG at `docs/evidence/m0-godot-4.7.2-gtx970.png`; SHA-256 `637b093bd214d21a59fa5beb034785f3bb147d3fb502362eecd587cf8ba78e49`. The engine-level viewport capture is clean. Vertical banding appeared only in X11 desktop/window captures and was absent from the viewport image, identifying that artefact as an X11 capture/compositing-path issue rather than scene output.
- Headless import: `godot --headless --path godot --editor --quit-after 10` completed successfully.
- Domain tests at M0 acceptance: `godot --headless --path godot --script res://tests/run_tests.gd` — 50 assertions, 0 failures. The current combined runner has expanded to 224 assertions.
- Headless runtime: exits 0 but reproducibly logs `Parameter "material" is null` from `servers/rendering/dummy/storage/material_storage.cpp`. This diagnostic was not reproduced in the native Vulkan runtime or GPU viewport capture; it is recorded as a dummy-renderer-only diagnostic, not a native rendering blocker.
- Repository boundaries: tracked roots are `docs/`, `game/` (legacy Rust/Bevy reference), `godot/` (migration target), and `src/` plus root package/build configuration (separate React/TypeScript/Three.js workbench). No Rust or workbench files were changed.
- Branch at validation start: `migration/godot-gdscript-warm-fantasy`, one local commit ahead of origin, clean before editor launch. Godot added its standard `config/features=PackedStringArray("4.7")` project feature marker during editor initialization; this is retained explicitly.

M0 is accepted. M1 is also accepted as the playable visual/migration benchmark. Neither milestone approves production art, selects a final renderer, or certifies sustained performance.

### M1 — Visual benchmark
**State:** Accepted — user-approved as the migration test runtime on 2026-12-15; automated scene/combat smoke checks and GTX 970 capture evidence recorded.

The accepted M1 benchmark established a rolling meadow base with 90 coloured MultiMesh detail patches, vertex-coloured grass tufts, wildflowers, eight irregular clustered-canopy trees with root flares/highlights, a curved stream, a trimmed/moss-accented ancient stone waygate, paving and faceted scattered rocks. At M1 acceptance it included a CharacterBody3D player with temporary WASD movement, a Moss Guardian with a timed ground telegraph, Space melee strike, Q arcane projectile, an orthographic follow camera and an on-screen benchmark HUD. M3 has now replaced WASD locomotion with click-to-move navigation. All temporary geometry/materials are generated locally; no paid assets or hosted generation services are used.

**Initial and refinement evidence (2026-12-15):**
- Native Godot 4.7.2 Standard, Vulkan 1.4 / Forward+, NVIDIA GTX 970.
- 1280×720 engine-level viewport capture: `docs/evidence/m1-procedural-benchmark-gtx970.png`.
- Short warm-up capture: 100 FPS observed, 96,284,928 bytes video memory reported by Godot, 431 render objects, 225 draw calls and 30,370 primitives. This is a single short observation, not sustained performance certification or a 1% low measurement.
- Initial runtime smoke test: player moved 3.39 world units under simulated D input; melee and arcane bolt reduced enemy health from 100 to 50.
- Refinement capture: `docs/evidence/m1-procedural-refinement-gtx970.png`; 100 FPS observed, 96,310,048 bytes video memory reported by Godot, 481 render objects, 275 draw calls and 36,236 primitives. Single short capture only.
- Refinement smoke test: visual-structure assertions for 90-patch MultiMesh and grass vertex-colour material, plus movement/melee/spell checks — 0 failures.
- The combined M2 domain/persistence runner currently passes 224 assertions, 0 failures.
- Full benchmark notes and limitations: `docs/evidence/M1_BENCHMARK_NOTES.md`.

Acceptance boundary and deferred work: the user accepted the refined low-poly scene as adequate for the migration test runtime. This is not approval of final hand-painted production art. Directional shadows remain disabled pending quality tuning; terrain/water/material treatment, production character silhouettes, animation, authoritative combat integration and navigation remain future work. Enemy timing and damage are benchmark-only local behavior, not the migrated combat domain.

The GTX 970 captures provide positive native short-run benchmark evidence (100 FPS at capture), reinforced by the latest user-reported runtime screenshot showing the FPS pegged at 100. This demonstrates the benchmark reaching its apparent 100 FPS ceiling; it is not a sustained frametime/1% low study or proof of 1080p/60 FPS in representative production scenes. Renderer selection and extended profiling are deferred engineering decisions, not outstanding M1 acceptance criteria. M1 is complete within its explicitly limited benchmark scope.

### M2 — Domain, content and persistence foundation
**State:** Accepted — user accepted the verified M2 foundation on 2026-12-16. The foundation implements stable ID parsing, common Resource headers, deterministic validation, fail-closed stable-ID catalog lookup, bit-compatible SplitMix64/encounter seed derivation, typed gameplay payload v1, typed SaveStore read/write, 17 authored Resource families, deterministic `.tres`/`.res` discovery, cross-catalog validation, detached catalog-validated restore candidates and a revision-checked all-or-nothing domain restore commit.

**M2 acceptance evidence (2026-12-16):** 213 domain/persistence assertions passed; Godot 4.7.2 editor import, M1 regression smoke and headless main-scene startup passed; `git diff --check` passed; the migration branch was clean and synchronized at acceptance. Godot persistence is a new save lineage and Rust RON V1–V5 import is explicitly out of scope. Scene-tree projection is deferred until the relevant gameplay runtime exists in M3–M9; export/platform persistence verification remains a later release gate.

**M2 audit follow-up (2026-12-17):** Passive modifier validation now enforces authoritative stat keys, exact dictionary shape and finite numeric values. `ContentRegistry` snapshots definitions, hides its mutable indexes behind lookup/enumeration methods, and returns detached Resource copies. The expanded domain/persistence suite passes 224 assertions, 0 failures; editor import, M1 regression smoke, headless main-scene startup and `git diff --check` also pass.

The persistence foundation provides a JSON envelope, strict codec, sequential Godot-schema migration runner, same-directory staged replacement, fixed-width hexadecimal u64 representation, typed gameplay payload DTOs, and typed SaveStore read/write. Godot starts a new save lineage: Rust RON V1–V5 import is explicitly out of scope. `ContentResourceLoader` now discovers typed `.tres`/`.res` definitions from namespace directories in deterministic order and builds a registry that validates item/modifier/skill/passive/enemy/zone/encounter/objective/reward/campaign/loot/recipe/boss/boss-attack/transition/checkpoint/location-trigger definitions and their cross-references. Save restoration produces a detached snapshot, then `SaveRuntimeState` revalidates it against the current registry and commits through one reference swap guarded by an expected revision. This is a domain transaction boundary, not yet a scene-tree projection. Inventory slots, equipment, progression, campaign progress and replay state use typed nested DTOs with strict nested-shape validation; their JSON representation remains explicit and stable within gameplay payload v1.

### M3 — Player, camera and navigation
**State:** In Progress — deterministic grid navigation, click-to-move domain state, authored benchmark-zone bounds/obstacles and camera edge-clamped follow are implemented; native mouse interaction and user acceptance remain pending.

Delivered in the first M3 implementation slice (2026-12-17):
- `NavGrid2D`: deterministic row-major 2D grid, finite/configuration validation, circular and rounded-corner AABB obstacle inflation, cardinal/diagonal A* with integer octile costs and stable `(f, h, row-major index)` heap ordering, no diagonal corner cutting, cardinal connected-component reachability, deterministic nearest-walkable click clamping, supercover grid line-of-sight with exact inflated-footprint sampling, and greedy path string-pulling.
- `PlanarMovementState`: click destination resolution, held-cursor retarget throttling (same-cell endpoint update without A*), invalid-input route preservation, scalar forward speed with zero lateral momentum on direction changes, clamped frame delta, distance-budget waypoint traversal, obstacle-safe segment validation, responsive facing, braking and exact arrival.
- `ZoneNavigationDefinitionResource` and `zone.benchmark_meadow` author the 32 m × 32 m test-zone bounds, 0.5 m cells, 0.45 m agent radius, 4 m click-clamp radius, tree footprints and waygate pillars. Deterministically generated benchmark rocks are added to the runtime bake.
- The M1 scene now uses left-click point movement and hold-to-retarget; release preserves the last valid destination. Invalid/out-of-bounds samples do not replace a valid route. The amber destination marker is visible while moving and hidden on arrival.
- Camera follow uses exponential smoothing, tracks the player's ground position and clamps the focus point to the zone's 8 m edge margin. Player movement is constrained by the authored navigation bounds.
- M1 regression smoke now drives the click-movement runtime rather than the temporary WASD benchmark movement. M4/M5 action systems now drive the benchmark combat loop.

**Executed evidence so far:** M3 navigation suite passes 56 assertions, 0 failures; combined M2 domain/persistence suite passes 224 assertions, 0 failures; M1/M3/M4/M5 integrated scene smoke passes 0 failures, including movement, arrival, marker lifecycle, skill actions and combat regression. Godot 4.7.2 editor import and headless main-scene startup pass. Native mouse-driven playtest, held-cursor retarget feel, narrow-passage/obstacle traversal review and user acceptance are still pending.

**Remaining M3 work:** verify the live native mouse ray projection and cursor-held retargeting on the GTX 970, inspect camera framing and marker readability, tune obstacle footprints against actual player clearance, and complete manual acceptance. The inventory panel uses stopping Control mouse filters; native review must confirm all interactive UI regions suppress world movement clicks. Multi-zone transition lifecycle, checkpoint activation and scene swap remain in the campaign/world-progression milestone (M8); M3 provides zone bounds and navigation primitives, not a premature campaign transition runtime.

### M4 — Combat and enemy foundation
**State:** In Progress — core health/damage, planar target geometry, explicit target selection and committed enemy telegraph lifecycle are ported; benchmark scene integration and automated regression are implemented. Broader production combatant scenes, richer hit/death presentation and native user acceptance remain.

Delivered in the first M4 implementation slice (2026-12-29):
- `CombatHealth`: validated finite positive maximum/current bounds, explicit invalid/zero/applied/already-dead damage outcomes, exactly one alive-to-dead edge, no implicit healing when maximum health changes, explicit full restore.
- `CombatTargeting`: cursor/selected-target aim priority, ground-target range clamp, Godot -Z yaw convention and deterministic circle/sector/capsule hit geometry.
- `CombatTargetSelection`: stable enemy ID selection with alive/targetable checks; selection itself cannot dispatch attacks.
- `EnemyCombatRuntime`: idle/chase/telegraph/attack/recovery/return/dead lifecycle, bounded delta, leash handling, player-death handling and locked attack origin/yaw/shape at telegraph commitment; a strike can resolve only once and respects invulnerability.
- `EnemyDefinitionResource` now authors retarget threshold and attack shape/range parameters with strict validation.
- Benchmark uses explicit RMB target selection; selection does not auto-attack. The player action system (M5) now owns Basic Strike, Heavy Strike, Area Burst and Evade. Enemy AI uses the navigation grid, committed non-homing telegraph, spatial hit validation, damage and delayed death presentation. Player/enemy health is no longer represented by ad-hoc float counters.

**Executed evidence so far:** M4 combat domain suite passes 56 assertions, 0 failures; integrated M1/M3/M4/M5/M6/M7 scene smoke passes, including explicit selection without damage, skill damage, lethal damage, dead-state transition, target clearing and death presentation. M2 224 assertions and M3 56 assertions remain passing. Editor import scan and headless main-scene startup pass.

**Remaining M4 work:** native right-click selection, enemy chase/leash behavior and telegraph readability require a live GTX 970 playtest; convert the benchmark-only actor setup into reusable player/enemy scenes and connect authoritative combatant state to the wider runtime. Do not accept M4 until manual verification is recorded.

### M5 — Skills and combat identity
**State:** In Progress — baseline skill catalog, explicit action phases, per-phase movement policies, cancellation matrix, independent cooldowns, committed targeting and grid-validated Evade are implemented and integrated into the benchmark scene. Native action-feel acceptance remains pending.

Delivered in the first M5 implementation slice (2026-12-29):
- `SkillDefinitionResource` now authors target mode, circle/sector/capsule hit geometry, damage/range/resource cost, windup/active/recovery/cooldown, per-phase movement policies and speed multipliers, cooldown start semantics, explicit interruption matrix and Evade displacement/invulnerability policy.
- `SkillCatalog` builds four validated Rust-parity baseline skills: Basic Strike, Heavy Strike, Area Burst and Evade.
- `ActionRuntime` implements Idle/Windup/Active/Recovery/Interrupted/Completed, single-resolution Active entry, committed target snapshots, per-skill cooldowns, action-speed scaling, real-time cooldown progression, active-definition invalidation and per-phase cancellation rules.
- `EvadeRuntime` plans continuous grid-safe displacement, stops before obstacles/bounds, validates every step, and keeps invulnerability explicit. Baseline Evade grants no automatic invulnerability.
- Benchmark input follows the legacy action map: RMB/1 Basic Strike, Q Heavy Strike, W Area Burst, Space Evade. Actions commit aim at initiation, stop/restrict movement by phase, resolve damage only on Active entry, and obey cooldown/interruption rules. Ground-targeted Area Burst uses a range-clamped committed point.
- Fixed a typed-waypoint edge case in M3 movement: same-cell direct routes now convert untyped path results into `Array[Vector2]` safely.

**Executed evidence so far:** M5 action/skill/evade suite passes 66 assertions, 0 failures; integrated scene smoke verifies all four skills, damage windows, movement lock during committed attacks, grid-safe Evade without automatic invulnerability, target selection without auto-attack and death lifecycle. M3 suite now includes same-cell path regression; M2/M3/M4/M6 suites remain passing. Native keyboard/mouse combat feel and telegraph readability still require a GTX 970 playtest.

**Remaining M5 work:** complete native review of action timings, movement cancellation, area targeting and Evade responsiveness; add production skill/effect presentation and broader multi-target combat coverage. Do not accept M5 before native review.

### M6 — Equipment, inventory and loot
**State:** In Progress — authored item/modifier/loot Resources, stable item instances, inventory/equipment transactions, deterministic loot, world pickup approach and typed save projection are implemented and integrated into the benchmark scene. Native UI/interaction acceptance remains pending.

Delivered in the first M6 implementation slice (2026-12-29):
- Six authored item Resources, five weighted modifier Resources and two authored loot-table Resources under `godot/resources/definitions`; `ContentResourceLoader` discovers and validates them, and `ItemCatalog` builds detached lookup snapshots.
- `ItemInstance` preserves unsigned 64-bit instance IDs, definition ID, rarity, stack quantity and concrete rolled affix values. Normal/Magic/Rare modifier-count rules, category eligibility, duplicate-affix rejection and value bounds are validated.
- `InventoryState` supports fixed capacity, compatible supply stacking, add, remove, move/swap, merge, split and atomic quantity consumption. `EquipmentState` supports weapon/armor/trinket equip swaps, unequip, ownership validation and stat comparison.
- `LootRuntime` ports deterministic weighted no-drop/item/quantity/rarity/affix rolls using the existing deterministic RNG. Affixes are weighted and distinct; item IDs are allocated monotonically as canonical u64 hex strings.
- `PickupRuntime` handles deterministic walkable drop placement, roll-once encounter spawn IDs, click/nearest pickup requests, approach state, inventory-full retention and successful collection.
- `InventoryPersistence` projects inventory/equipment/next-item-ID into the existing typed M2 `SaveGameState` DTO and restores detached candidates with cross-inventory/equipment ownership validation.
- Benchmark scene spawns rarity-coded loot after enemy death; LMB selects enemies or clicks drops, F picks the nearest item, I opens the inventory panel, and equip/unequip controls use transactional domain APIs.

**Executed evidence so far:** M6 item/inventory/loot/pickup/save suite passes 102 assertions, 0 failures. Integrated scene smoke verifies encounter drops, rarity-coded visuals, pickup collection, inventory/equipment controls, XP payout, progression panels and typed save/restore alongside M1–M8 behavior. Authored Resource loading and Godot editor import pass.

**Remaining M6 work:** native inventory UI, item selection/equip/unequip, world-drop approach, pickup range and full-inventory feedback require live GTX 970 playtest. Complete manual review before accepting M6.

### M7 — Character progression
**State:** In Progress — enemy XP/idempotency, leveling, attribute allocation/refunds, authored passive DAG, passive allocation/refunds/respec, derived combat stats and typed progression persistence are implemented and integrated into the benchmark scene. Native UI acceptance remains pending.

Delivered in the first M7 implementation slice (2026-12-29):
- Seven authored passive Resources reproduce the legacy connected DAG and stat modifiers. `PassiveCatalog` validates references, roots, connectedness and acyclicity, and provides deterministic topological ordering/dependent lookup.
- `CharacterProgression` implements XP thresholds, multi-level advancement, max-level clamping, two attribute points and one passive point per level, Might/Vitality/Agility allocation/refund, prerequisite-gated passive allocation, dependent-safe refunds and full respec.
- `ProgressionRuntime` pays enemy XP once per stable spawn ID and persists paid IDs to prevent repeated death-event rewards.
- `CharacterStatsRuntime` combines attributes, passives, equipped item modifiers and external effects into max health, strike damage, movement speed and action speed. Effective skill damage and action timing now consume the derived stats; player health maximum reconciles when stats change.
- `ProgressionPersistence` maps the progression runtime to the typed M2 `SavedProgression` DTO and restores detached state with point-conservation, passive prerequisite and paid-ID validation. `InventoryPersistence` can capture/restore inventory, equipment, item ID generator and progression together.
- Benchmark controls: C opens Character, P opens the Passive Path. Attribute allocation/refund, passive allocation/refund, respec and derived stat summaries are exposed in the UI.

**Executed evidence so far:** M7 progression/stat suite passes 59 assertions, 0 failures. Integrated scene smoke verifies enemy XP payout exactly once, level-up, attribute allocation, passive allocation, derived max-health update and full typed save/restore. Authored passive Resource loading and Godot editor import pass.

**Remaining M7 work:** native review of progression panel layout, attribute/passive interactions, point-state feedback and equipment/passive stat changes. Complete manual acceptance before closing M7.

### M8 — Campaign and world progression
**State:** In Progress — authored three-zone campaign topology, deterministic navigation validation, objective DAG, encounter spawn lifecycle, transitions, checkpoints, location triggers, death recovery, idempotent rewards and complete current-state save/load are implemented and integrated. Native UX acceptance remains pending.

Delivered in the first M8 implementation slice (2026-12-29):
- Authored Eldersong Chapter One campaign with Verdant Meadow, Forgotten Ruins and Crystal Sanctuary, each independently navigable with its own entry point, navigation grid, obstacles, encounters, checkpoints, location triggers and connected transitions.
- `CampaignCatalog` fail-closed validation for campaign membership, zone navigation, transition source/destination/adjacency, reachable arrival points, checkpoint/location reachability, enemy spawn identity, reward references, objective DAG acyclicity and campaign zone reachability. Navigation grids are returned as detached copies.
- `CampaignRuntime` implements objective activation/completion and prerequisite ordering, zone visits, objective-gated transitions, checkpoint activation, location discovery, encounter state, spawn-specific objectives, paid-XP reconciliation, idempotent encounter/objective rewards and checkpoint-based death recovery.
- Encounter spawn IDs derive deterministically from encounter ID and authored spawn count. The benchmark presents multi-spawn encounters as sequential waves; paid spawn IDs are skipped on respawn/load.
- World-item drops are tagged to their originating zone and remain hidden outside that zone rather than appearing in unrelated areas.
- `SavedCampaignState` now persists reached locations while retaining backward-compatible reads for older campaign DTOs. `CampaignPersistence` and `InventoryPersistence` integrate campaign restore with the M2 typed save candidate.
- `GameSaveProjection` captures/restores inventory, equipment, item ID sequence, progression, paid enemy XP, campaign progress, player health and world position as one detached candidate. F5 quick-save and F9 quick-load use the atomic `SaveStore`; R respawns at the active checkpoint.
- Benchmark scene adds E interaction, zone transitions, checkpoint activation, location discovery, warm-fantasy ruins/crystal placeholder environments, sequential enemy waves and campaign objective HUD.

**Executed evidence so far:** M8 campaign/world suite passes 76 assertions, 0 failures; complete save/runtime suite passes 23 assertions, 0 failures; integrated M1–M8 scene smoke passes 0 failures, including two zone transitions, multi-spawn encounter, checkpoint activation, location discovery, quick-save/load and death recovery. M2–M7 regression suites remain passing. Native mouse/keyboard feel, UI layout and visual review remain pending.

**Remaining M8 work:** native playtest of all three zones, transition and checkpoint markers, objective readability, multi-wave pacing, death recovery and F5/F9 behavior; verify export-target persistence. Uncollected world drops persist across zone changes during a session but are not yet part of the save payload. Complete manual acceptance before M8 closure.

### M9 — Boss, crafting and replay
Port boss state machine and committed telegraphs, first-clear rewards, station-gated crafting, Echo replay economy and safe replay persistence/reconstruction.

### M10 — Polish, optimization and release
Complete animation, UI, audio, accessibility, performance profiling, asset/license audit, save integrity, packaging and release verification.

## 7. Migration ledger

Maintain `docs/MIGRATION_LEDGER.md` with legacy feature/system and source reference, required behavior/invariants, Godot target scene/script/resource, automated tests, manual/native acceptance scenario, status, known gaps and evidence links/commit.

Do not mark a system Accepted until both automated and required manual evidence are recorded. Preserve known legacy defects as explicit migration tests or documented exclusions; do not silently port defects.

## 8. Data and save migration

- Use the retired Rust domain schemas as behavioral reference material where useful; do not implement Rust RON parsing or compatibility.
- Preserve stable IDs and gameplay semantics; do not assume Godot Resource UIDs are durable game identity.
- Treat Godot persistence as a new save lineage. Rust RON import is not required and must not be added as migration scope.
- Test malformed, missing, duplicate, future-version and partially written save cases.
- Do not mutate live gameplay state until the complete candidate save has passed validation.

## 9. Asset pipeline boundaries

Project ARPG uses Blender and GLB/glTF for engine-ready 3D assets. ComfyUI may generate concept references and assist texture creation under a documented model/node license inventory. AssetGen remains an independent, engine-neutral generator/transfer/provenance tool; the game consumes approved output files and does not call AssetGen at runtime. Do not duplicate the generation/synchronization workflow already being developed in AssetGen or Ashes of the Damned. Each game retains separate art direction, asset specifications, approval and license records. Zero-budget operation is a constraint: do not introduce paid APIs, subscriptions, hosted inference or commercial assets without explicit approval.

## 10. Open decisions and gates

- Root workbench retention/removal/integration.
- Renderer after environment inspection/benchmark.
- Test harness/framework after M0 feasibility review.
- Godot Resource versus external text format for each content category.
- Integrate the domain restore commit with scene/runtime projection without partial Node mutation; port remaining gameplay domain primitives; and verify persistence on export/platform targets. Rust RON import is explicitly excluded.
- Exact camera projection/angle and sustained performance budgets during later production profiling; M1 benchmark acceptance does not certify them.
- Godot 4.8 upgrade evaluation near completion; no upgrade is authorized or assumed before the compatibility gate.


## M10 — Native gameplay acceptance and stabilization (2026-12-29)

**State:** In progress — native playtesting confirms a working initial-area gameplay loop but exposed blocking zone-transition and post-transition persistence failures.

Confirmed native behavior: game launches and runs; initial-area enemy combat/defeat works; quick save/load works in the initial area; inventory, equipment equip/unequip, loot collection, Character and Passive panels, passive allocation and zone-transition activation work.

Blocking findings: player movement stops after a zone transition; a save/load attempt after transition hangs and eventually crashes/exits the debug game session while the editor remains open. Their relationship is unknown and must be established by tracing evidence. Character attribute `+` control is clipped, Passive panel text overflows, top control instructions are clipped, and no anvil is placed in the playable environment for crafting acceptance. Boss and Echo replay native acceptance remain outstanding.

**Performance evidence:** M1 native GTX 970 / Vulkan Forward+ captures at 1280×720 both recorded 100 FPS; the latest user-reported native screenshot also showed 100 FPS pegged. This is demonstrated benchmark performance, not wholly unverified performance. Sustained frametime/1% low analysis, representative larger-scene profiling, renderer comparison and 1080p certification remain open.

**M10 exit:** correct the blocking defects, provide a playable anvil/crafting test, complete the native M3–M9 acceptance matrix, verify cross-zone/session persistence and record the evidence.
