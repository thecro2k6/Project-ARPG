# Engineering Audit Findings — Phase 0 through Phase 7

**Audit date:** 2026-12-11  
**Repository:** `thecro2k6/Project-ARPG`  
**Branch inspected:** `main`  
**Historical baselines:** `92fb753c637e59f92aa4be0778c557c7072eebb3` / `d37947ff3823983c6dbef2a1c1b6c1c54020c35f`  
**Full-audit starting HEAD:** `5932334dad39a0983ae48812542b5736f280ffb3`  
**Historical inspected HEAD:** f7860d8fb496dd4f03b24b5f1928570784be3cb6
**Audit state:** Extended static review on 2026-12-11. R-038 remains open; R-039–R-043 are newly identified. Wayfarer's Anvil source integration is present; boss and Echo runtime remain outstanding. Rust/native validation remains NOT RUN / NOT VERIFIED.  
**Phase state:** Phase 0 through Phase 7 remain unaccepted (**In progress** / awaiting source corrections where identified, Cargo/content validation, and native verification).

This file is the durable audit ledger. It records findings, corrections already made, residual limitations, and validation debt so later contributors and coding agents do not have to reconstruct the audit from chat history. Update it whenever a finding is resolved, reclassified, or superseded.

## 1. Executive outcome

The Rust workspace under /game contains implementations and source-level tests across Phases 1–7: navigation/movement, explicit action combat, item/inventory/equipment, progression, multi-zone campaign, and Phase 7 boss/crafting/replay domain foundations. This audit is static source inspection only. It found R-038 and three additional defects or test-contract inconsistencies (R-039–R-043); none of the new findings has been patched without the required test-first execution environment.

The root React 19 / TypeScript / Vite / Three.js application remains a prototype/workbench. The Bevy runtime under `/game` is authoritative. The two scenes are not geometrically or behaviorally equivalent; that is intentional and must not be mistaken for a defect or parity claim.

No Cargo or native Bevy validation is claimed. Source-level test counts below describe tests present in source, not tests executed.

## 2. Findings and disposition

### F-001 — Camera projection/follow system ordering

- **Severity:** Correctness risk
- **Status:** Resolved in source; regression test added; execution pending.
- **Finding:** Projection synchronization and the final camera-follow transform write could occur in an unsafe or ambiguous order. If camera configuration and player/camera target changed in the same frame, the resulting camera transform/projection could be inconsistent.
- **Correction:** In `game/crates/arpg_app/src/plugins/camera.rs`, `sync_camera_projection` is explicitly ordered before `follow_player_camera`, after their run conditions. Follow remains the final transform writer for that frame.
- **Regression coverage:** `camera_config_sync_runs_before_final_follow_transform_update` in `game/crates/arpg_app/src/app.rs` changes player transform and camera configuration in the same frame and checks both the projection update and final follow transform.
- **Commits:**  
  - Fix: [398dcef1da9e5b9a8fc8b993dd84fda5b75d5d59](https://github.com/thecro2k6/Project-ARPG/commit/398dcef1da9e5b9a8fc8b993dd84fda5b75d5d59)  
  - Test: [4ee92c1f8c2db046101bd2491e146aa9789b7283](https://github.com/thecro2k6/Project-ARPG/commit/4ee92c1f8c2db046101bd2491e146aa9789b7283)
- **Remaining evidence:** Run the relevant Bevy test and native camera-follow smoke test on a Rust-enabled PC.

### F-002 — Malformed navigation obstacle geometry was not rejected

- **Severity:** Input-validation / navigation correctness
- **Status:** Resolved in source; regression test added; execution pending.
- **Finding:** Invalid circle/AABB obstacle geometry (including non-finite coordinates/dimensions or negative dimensions/radii) could be silently ignored or fail to produce a trustworthy navigation grid. Computed grid world bounds also needed explicit finite-value validation.
- **Correction:** `NavError::InvalidObstacle(&'static str)` was added. `NavGrid2d::new` rejects malformed circle and AABB footprints, and `NavGridConfig::validate` rejects non-finite computed world bounds.
- **Regression coverage:** `invalid_obstacle_footprints_are_rejected_instead_of_ignored`, including NaN/Inf and negative geometry cases.
- **Commit:** [0e38d2d4cc663b3a516997b1bdcb29ed240b4ab0](https://github.com/thecro2k6/Project-ARPG/commit/0e38d2d4cc663b3a516997b1bdcb29ed240b4ab0)
- **Remaining evidence:** Execute `arpg_domain` tests and workspace validation.

### F-003 — Invalid configured player spawn could still create an invalid player

- **Severity:** Gameplay correctness / invalid world state
- **Status:** Resolved in source; execution pending.
- **Finding:** The player spawn path previously warned when the configured spawn was outside walkable navigation space but could still create the player entity there.
- **Correction:** `PlayerPlugin` now logs an error and returns without creating the player when the configured spawn cannot be validated as walkable.
- **Commit:** [d470bbcf27a8236b874964fdef28dd0ca1b62b95](https://github.com/thecro2k6/Project-ARPG/commit/d470bbcf27a8236b874964fdef28dd0ca1b62b95)
- **Documentation:** Recorded in `docs/PROJECT_STATUS.md`.
- **Remaining evidence:** Execute the spawn-related headless tests and verify startup behavior in the native app.

### F-004 — Test inventory and implementation status needed more precise documentation

- **Severity:** Project traceability
- **Status:** Resolved in documentation.
- **Finding:** Test counts and the distinction between source-level tests and executed tests needed to be explicit. The root workbench's separate navigation implementation also risked being mistaken for the authoritative runtime.
- **Correction:** `docs/PROJECT_STATUS.md` now records 16 pure-domain tests (9 navigation, 7 movement), 8 headless Phase 1 gameplay integration tests plus 1 headless lifecycle test, and additional camera/input/world module tests. All Rust test counts are explicitly source-level and unexecuted until run locally. It also states that the root Three.js arena and `src/engine/navigation.ts` are prototype/workbench code only and are not authoritative Rust runtime parity.
- **Related commits:**  
  - [665f654e11f2428ff5c51896ec4bede28bdf887d](https://github.com/thecro2k6/Project-ARPG/commit/665f654e11f2428ff5c51896ec4bede28bdf887d)  
  - [6c5c4774ec5bc6f9f3a8df02d540ecc7e2a00cad](https://github.com/thecro2k6/Project-ARPG/commit/6c5c4774ec5bc6f9f3a8df02d540ecc7e2a00cad)  
  - [0e5b55d5fb81e438757b0d07b2fe5ad0a41e9671](https://github.com/thecro2k6/Project-ARPG/commit/0e5b55d5fb81e438757b0d07b2fe5ad0a41e9671)  
  - [92fb753c637e59f92aa4be0778c557c7072eebb3](https://github.com/thecro2k6/Project-ARPG/commit/92fb753c637e59f92aa4be0778c557c7072eebb3)

## 3. Residual technical limitations and risks

These are not silently considered resolved. They remain visible until specifically tested, corrected, or consciously accepted.

### R-001 — Navigation clearance is grid/sample based, not continuous capsule collision

- Navigation uses a 2D grid, obstacle inflation, supercover cell traversal, and world-space segment sampling at approximately half-cell spacing.
- This is **not** a continuous capsule sweep, physics collision guarantee, or proof of zero geometric penetration.
- Tangential contacts, narrow passages, and edge-aligned paths deserve focused fixtures and native visual inspection.
- Do not describe the current system as continuous collision detection or guarantee that all possible obstacle geometries are penetration-free.

### R-002 — Narrow-passage behavior depends on grid sampling and orientation

- The provisional minimum authored clear width is `2 * agent_radius + cell_size = 1.40 m`; test fixtures target approximately `1.50–2.00 m`.
- A passage that is nominally wide enough may still be sampled differently depending on its position/orientation relative to the grid.
- Do not claim universal passage clearance from a single fixture. Add axis-aligned and diagonal/offset fixtures as the navigation implementation evolves.

### R-003 — Determinism claim is intentionally bounded

- A* uses integer costs and explicit tie-breaking, supporting deterministic results for identical grid and input state.
- Do not claim unconditional cross-platform bit-for-bit determinism without evidence covering floating-point operations, compiler targets, and platform differences.

### R-004 — Performance is unprofiled

- Held-cursor pathfinding is throttled by target-cell changes / retarget conditions rather than intentionally running A* every frame.
- No measured A* latency, frame-time budget, or sub-millisecond performance claim has been established.
- Profile representative obstacle layouts before making performance claims or introducing premature optimization.

### R-005 — Movement tuning remains provisional

The current responsive click-to-move values are project hypotheses; they are not derived from another game's proprietary implementation. They remain tunable and require native play-feel validation:

| Parameter | Current provisional value |
|---|---:|
| Base movement speed | 3.7 m/s |
| Movement speed multiplier | 1.0 |
| Action speed multiplier | 1.0 |
| Acceleration | 80.0 m/s² |
| Deceleration | 120.0 m/s² |
| Arrival tolerance | 0.10 m |
| Waypoint tolerance | 0.15 m |
| Turn rate | 18 rad/s |
| Agent radius | 0.45 m |
| Navigation cell size | 0.50 m |
| Held retarget threshold | 0.15 m |
| Maximum click clamp radius | 4.0 m |
| Camera follow smoothing | 10.0 s⁻¹ |
| Camera edge margin | 8.0 m |
| Maximum movement step delta | 0.05 s |

Native testing must assess immediate retargeting, stop distance, reversal behavior, cornering, cursor tracking, and perceived responsiveness. Do not lock these values merely because they are currently implemented.

### R-006 — Phase 2 combat and enemy timing/damage tuning remains provisional

- Health (`100` player / `50` enemy), flat damage (`12` / `5`), melee ranges (`2.0 m` / `1.7 m`), wind-up/cooldown timings, `ENEMY_DEFAULT_MOVE_SPEED = 2.8 m/s`, and `MAX_ACTION_SPEED_MULTIPLIER = 10.0` are initial test values awaiting native play-feel verification.

### R-007 — Target picking uses fixed spherical upper-body proxies

- Enemy selection raycasts against `TargetableProxy` spheres (`radius = 0.72 m` at `local_offset = (0, 0.90, 0)`) rather than full skeletal/mesh ray picking. Verify proxy ergonomics and overlapping-enemy cursor selection from the fixed `48°` camera during native testing.

### R-008 — No dynamic actor-vs-actor separation force

- `NavGrid2d` checks static obstacles only; players and the two melee enemies do not push each other apart dynamically when standing within overlapping melee ranges, and an enemy's melee approach does not prevent two enemies from standing at the same coordinate. Deferred until dynamic crowd/actor separation is explicitly required.

### R-010 — Phase 3 action, Evade, and enemy telegraph tuning remains provisional

- Player skill timings/damages/cooldowns (`Basic Strike` 12 dmg / `0.16s` windup, `Heavy Strike` 28 dmg / `0.42s` windup / `1.40s` cooldown, `Area Burst` 22 dmg / `2.2m` radius / `2.60s` cooldown), `Evade` (`4.2m`, `grants_invulnerability: false`, `1.10s` cooldown), and enemy telegraph/damage parameters (`Ashen Stalker` / `Ashen Mauler`) are provisional vertical-slice values authored in `assets/data/*.ron` and awaiting native play-feel verification.

### R-018 — Phase 4 loot weights, item stats, and UI ergonomics remain provisional

- Loot drop weights (`ashen_stalker`, `ashen_mauler`), item implicit values, rolled modifier magnitudes, `PICKUP_INTERACT_RANGE = 2.5 m`, and the Bevy UI panel layout (`InventoryUiPlugin`) are initial vertical-slice defaults authored in `assets/data/*.ron` and `arpg_app` awaiting native visual, readability, and progression feel validation.

### R-019 — Phase 4 rarity/affix compatibility was under-validated (corrected in source)

- **Finding:** `ItemInstance::validate_against_definition` accepted fewer rolled modifiers than the rarity contract required (for example a Rare item with one affix), and the cross-bundle content validator built the loot-validation item catalog without the authored affix definitions. Consequently a loot table could assign Rare rarity to a category with fewer than two eligible affixes and still pass validation; generation would silently emit an under-affixed Rare item.
- **Correction:** Item instances now require the exact rarity modifier count and non-equippable supplies must remain Normal. Loot-entry validation checks that every enabled Magic/Rare outcome has enough distinct eligible affixes. The content validator now builds the validation catalog from successfully validated authored affixes. Regression tests cover malformed rarity instances and insufficient affix pools.
- **Validation:** Static source review only. Rust formatting, compilation, tests, Clippy, content CLI, and native runtime remain **NOT RUN**.

## 4. Current source architecture and implementation inventory

The following is a static source inventory, not a claim that the application has compiled or run:

- `game/crates/arpg_domain/src/ids.rs`: `ZoneId`, `SkillId` (`skill.<name>`), `EnemyArchetypeId` (`enemy.<name>`), `ItemDefinitionId` (`item.<name>`), `ModId` (`mod.<name>`), `LootTableId` (`loot.<name>`), `ItemInstanceId(u64)`, and `ItemInstanceIdGenerator`.
- `game/crates/arpg_domain/src/navigation.rs`: Bevy-independent 2D grid navigation, obstacle footprints/inflation, connected-component reachability, deterministic integer-cost A*, supercover line-of-sight and path string-pulling, bounded destination resolution.
- `game/crates/arpg_domain/src/movement.rs`: Bevy-independent movement configuration/modifiers/state, scalar forward speed, direction-change projection, held-cursor retarget behavior, distance-budget waypoint traversal, braking and arrival handling.
- `game/crates/arpg_domain/src/targeting.rs`: `TargetingMode`, `AreaShape::{MeleeSector, MeleeCapsule, Circle}`, directional/ground-target aim resolution, and spatial hit validation (`shape_hits_target`).
- `game/crates/arpg_domain/src/evade.rs`: `EvadeSpec` (with explicit `grants_invulnerability: false`), grid-stepped `compute_evade_plan`, and `step_evade_runtime`.
- `game/crates/arpg_domain/src/action.rs`: `ActionPhase`, `MovementPolicy`, `PhaseCancellationPolicy`, `ActionSpec`, and `ActionRuntime` with single-resolution active window and per-skill cooldowns.
- `game/crates/arpg_domain/src/skills.rs`: `SkillDefinition`, `SkillCatalog`, and Phase 3 baseline skill constructors.
- `game/crates/arpg_domain/src/combat.rs`: Bevy-independent validated `Health` (including `reconcile_max_health`), flat `DamageResult`, `EnemyAiState` (`Idle`, `Chasing`, `Telegraphing`, `Attacking`, `Recovery`, `Returning`, `Dead`), `EnemyCombatConfig` (including optional `loot_table_id`), `EnemyCombatRuntime`, approach retarget helpers, and `ray_sphere_intersection`.
- `game/crates/arpg_domain/src/item.rs`: `EquipmentSlot`, `ItemCategory`, `ItemRarity`, `StatId`, `StatModifier`, `AffixDefinition`, `ItemDefinition`, `ItemInstance`, and `ItemCatalog`.
- `game/crates/arpg_domain/src/inventory.rs`: Fixed `20`-slot `Inventory` with duplicate instance ID protection, slot move/merge/split, and atomic validation.
- `game/crates/arpg_domain/src/equipment.rs`: `EquipmentState`, atomic `equip_from_inventory` (swap on occupied slot even with full bag), `unequip_to_inventory`, and `compare_item_with_equipped`.
- `game/crates/arpg_domain/src/stats.rs`: `BaseCharacterStats`, `ExternalStatModifiers`, `CharacterStatsBreakdown`, `aggregate_character_stats`, and `compute_effective_skill_damage`.
- `game/crates/arpg_domain/src/loot.rs`: Pure-Rust SplitMix64 `DeterministicRng`, `LootTable`, `LootTableCatalog`, and `roll_loot_table`.
- `game/crates/arpg_domain/src/save.rs`: Versioned `SAVE_SCHEMA_VERSION = 1` `SaveFileV1`, migration hook, and atomic `restore_from_save_file` validation.
- `game/crates/arpg_content/src/`: RON schemas (`ZoneMetadata`, `SkillContentDefinition`, `EnemyContentDefinition`, `ModifierContentDefinition`, `ItemContentDefinition`, `LootTableContentDefinition`), directory loader, and cross-bundle validation.
- `game/crates/arpg_content_check/src/main.rs`: CLI validator for zones, skills, enemy archetypes, modifiers, items, and loot tables.
- `game/crates/arpg_app/src/plugins/core.rs`: ordered gameplay sets: `Input -> Navigation -> Movement -> Combat -> CameraFollow -> VisualSync`.
- `game/crates/arpg_app/src/plugins/world.rs`: 64 m × 64 m test courtyard, obstacle footprints, walkable player spawn, and headless construction support.
- `game/crates/arpg_app/src/plugins/combat.rs`: RON-loaded `GameCombatCatalog`, combatant health/dead markers, informational target selection, `SkillEffectMessage`, visual feedback timers, and health bars.
- `game/crates/arpg_app/src/plugins/player.rs`: player entity, Phase 4 equipment/inventory/stat components, pickup click-approach navigation, `PlayerActionState`, explicit skill/Evade activation & cancellation, and effective-stat-scaled spatial strike resolution.
- `game/crates/arpg_app/src/plugins/enemy.rs`: two courtyard enemy variants (`Ashen Stalker`, `Ashen Mauler`) with `EnemyDropMeta`, non-homing committed telegraphs, grid chase/return navigation, `IncomingDamage` interruption evaluation, and spatial strike resolution.
- `game/crates/arpg_app/src/plugins/items.rs`: RON-loaded `GameItemCatalog`, `EncounterLootSeed`, deterministic loot spawning on enemy death (`EnemyLootDropped`), interactive `WorldPickup`, `PickupInteractRequest`, `EquipmentCommandRequest`, `SaveLoadRequest` (`SaveFileV1` RON), and `sync_player_effective_stats`.
- `game/crates/arpg_app/src/plugins/inventory_ui.rs`: Minimal dark-fantasy HUD bar + `[I]` 20-slot inventory/3-slot equipment/comparison/save/load panel with `UiInputCapture` pointer blocking (`InventoryUiPlugin::headless()` supported).
- `game/crates/arpg_app/src/plugins/input.rs`: enemy and pickup proxy ray picking (`LmbCaptureMode`), move-only LMB ground targeting, `CursorWorldAim`, `ActionBindings` (combat + `F`/`I`/`F5`/`F9`), and UI world-input suppression.
- `game/crates/arpg_app/src/plugins/camera.rs`: fixed-angle camera follow, edge clamping, projection synchronization and ordering.
- `game/crates/arpg_app/src/app.rs`: headless gameplay app construction and 30 Phase 1–4 headless integration tests.
- Root React/Three.js files: workbench/prototype only; not the authoritative implementation of runtime navigation or gameplay.

## 5. Validation debt — mandatory evidence still outstanding

At the time of this update, no Rust toolchain was available in the working container. The following were **NOT RUN** or **NOT VERIFIED**; none may be reported as passing until executed:

| Check | Status |
|---|---|
| `cargo generate-lockfile` | NOT RUN |
| `cargo fmt --all --check` | NOT RUN |
| `cargo check --workspace` | NOT RUN |
| `cargo test --workspace` | NOT RUN |
| `cargo clippy --workspace --all-targets` | NOT RUN |
| `cargo run -p arpg_content_check -- assets/data` | NOT RUN |
| Native launch: `cargo run -p arpg_app` | NOT VERIFIED |
| Phase 0 manual smoke test | NOT VERIFIED |
| Phase 1 manual movement/camera smoke test | NOT VERIFIED |
| Phase 2 manual combat smoke test | NOT VERIFIED |
| Phase 3 manual action-combat smoke test | NOT VERIFIED |
| Phase 4 manual loot, pickup, equip, UI & save/load smoke test | NOT VERIFIED |
| Phase 5 manual XP, attribute, passive, `[P]` UI & `SaveFileV2`/migration smoke test | NOT VERIFIED |

### Required PC validation sequence

Run from `/game` on a Rust-enabled host:

```bash
cargo generate-lockfile
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p arpg_content_check -- assets/data
cargo run -p arpg_app
```

Then perform the Phase 0 through Phase 4 manual checks in their respective specifications. Record exact command outcomes, environment/toolchain versions, failures, and fixes in `docs/PROJECT_STATUS.md` and this audit ledger. `game/Cargo.lock` is now committed; regenerate it with Cargo only when intentionally refreshing dependency resolution, and never hand-author it.

## 6. Acceptance and workflow guardrails

1. Phase 0 remains unaccepted until its own required validation evidence is recorded.
2. Phase 1 remains **In progress**, not Accepted, until its own automated and manual acceptance evidence is recorded.
3. Missing access to the PC does not block continued source implementation or later-phase work. It does mean validation debt must remain explicit and acceptance must not be claimed.
4. Do not make GitHub Actions a prerequisite; local validation is the current path.
5. Keep the Rust runtime under `/game` authoritative and preserve the root workbench.
6. Do not force Three.js prototype geometry/navigation into parity with Rust.
7. Do not expand Phase 2 onward into detailed specifications before the phase is approaching; maintain the roadmap-level planning policy.
8. When implementing a later phase, first inspect the latest `main`, then write that phase's detailed plan using the actual preceding implementation as context.
9. Google AI Studio implementation prompts must describe code and validation requirements only; the user handles repository synchronization manually.
10. Every future implementation/audit should update this ledger and `docs/PROJECT_STATUS.md` when findings, risks, or validation states change.

## 7. Phase 2 planning handoff and status

- Phase 2 specification (`docs/phase-2/PHASE_2_SPEC.md`) now has corresponding source and unit/headless integration test implementations under `/game`.
- That implementation has **not** yet compiled or run via `cargo` (`NO_RUST_TOOLCHAIN` in container); Phase 0, Phase 1, and Phase 2 validation debt remains open until executed on a Rust-enabled PC.
- The detailed-planning policy applies to Phase 3 onward: define later phases just before implementation, using the actual preceding codebase.

## 8. Licensing migration finding

### L-001 — Repository licensing was inconsistent and the Rust workspace previously declared permissive terms

- **Severity:** Legal / distribution policy
- **Status:** Updated on current `main`; historical rights caveat remains.
- **Finding:** The repository had no root-level licence, while `game/LICENSE` stated that the Rust workspace was dual-licensed under MIT or Apache-2.0 and `game/Cargo.toml` declared `MIT OR Apache-2.0`. This did not match the owner's intended non-commercial-only policy.
- **Correction:** Added a repository-wide custom Project ARPG Non-Commercial Attribution and Modification Notice Licence; replaced `game/LICENSE` with a pointer to the root licence; changed the Cargo workspace licence identifier to `LicenseRef-Project-ARPG-NonCommercial`; documented the terms in the root README and documentation index.
- **Required downstream notices:** Public forks and implementations must identify Project ARPG and link to the original repository, state that they are based on Project ARPG, and explicitly disclose modifications. Commercial use requires prior express written permission; any fee/terms are negotiated separately.
- **Important historical limitation:** The prior MIT/Apache-2.0 notice existed in earlier repository revisions. Replacing it does not retroactively revoke rights already validly granted for earlier versions/copies. The root licence and README now disclose this. Legal review is recommended before relying on the custom terms for enforcement.
- **Validation:** Static GitHub content verification only. Cargo metadata/build validation was not run.

## 9. Audit history and source of truth

- Latest inspected `main` at audit time: `92fb753c637e59f92aa4be0778c557c7072eebb3`.
- Phase 1 implementation and technical contract: [`docs/phase-1/PHASE_1_SPEC.md`](phase-1/PHASE_1_SPEC.md).
- Current milestone and validation status: [`docs/PROJECT_STATUS.md`](PROJECT_STATUS.md).
- Accepted/provisional architectural decisions: [`docs/DECISIONS.md`](DECISIONS.md).
- Completion and validation rules: [`docs/DEFINITION_OF_DONE.md`](DEFINITION_OF_DONE.md).

This ledger supplements those documents; it does not replace phase specifications or the decision log.


## 10. Phase 2 post-implementation static review

**Reviewed HEAD:** `d37947ff3823983c6dbef2a1c1b6c1c54020c35f`  
**Review date:** 2026-12-09  
**Review type:** GitHub source/diff inspection only; no Rust compiler or native runtime available.

- Reviewed the Phase 2 domain combat model, player/enemy orchestration, input picking, visual feedback lifecycle, headless integration test inventory, and the updated phase/status documentation.
- The implementation follows the intended high-level schedule: `Input -> Navigation -> Movement -> Combat -> CameraFollow -> VisualSync`. Player combat resolves before enemy retaliation; enemy health/state checks prevent a lethal player strike from being followed by an enemy hit in the same combat pass.
- Enemy selection uses nearest positive sphere intersection with a deterministic entity-bit tie-break. Ground clicks remain a separate movement intent; selecting an enemy does not emit a ground movement request.
- Player and enemy approaches reuse the existing navigation/movement domain rather than introducing a second pathfinding implementation. Enemy spawn positions are checked against the navigation grid.
- Attack wind-up/cooldown, damage bounds, target revalidation, death transitions, and feedback timers have corresponding pure-domain/headless test coverage in source. These tests are **not evidence of passing execution** until Cargo runs them.
- No additional definite source-level defect was established during this bounded static review. This is not a compiler, runtime, performance, or gameplay-feel sign-off.
- Existing risks remain: spherical proxy selection ergonomics (`R-007`), no dynamic actor separation (`R-008`), provisional combat tuning (`R-006`), and all Cargo/native validation debt.
- **Validation remains NOT RUN / NOT VERIFIED:** `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, content checker, native launch, and Phase 0/1/2 manual smoke tests.
- Phase 0, Phase 1, and Phase 2 remain **In progress / unaccepted**. Do not infer acceptance from the presence of source or tests.


## 11. Combat direction correction — 2026-12-09

### R-009 — Phase 2 selected-target auto-repeat is not the approved final combat model

- **Severity:** Gameplay architecture / design alignment
- **Status:** Superseded in source by Phase 3 explicit action combat; Cargo & native verification pending.
- **Finding:** Phase 2 previously treated an enemy click as persistent target selection and automatically repeated the basic melee attack whenever the player was in range. That exercised initial plumbing, but produced a target-lock/auto-attack interaction rather than the approved explicit, skill-led action-combat direction (ADR-P012).
- **Correction:** Replaced the Phase 2 auto-repeat target loop in `/game` with the Phase 3 action-combat vertical slice (`docs/phase-3/PHASE_3_SPEC.md`, ADR-P012 through ADR-P016): `LMB` on an enemy now selects/inspects only (no move, no auto-attack), skills (`RMB`/`1` Basic Strike, `Q` Heavy Strike, `W` Area Burst) and `Space` Evade require explicit player commands and validate spatial shapes/grid displacement, and enemies execute non-homing telegraphs.
- **Validation:** Source and headless integration tests authored; all Cargo/native checks remain NOT RUN / NOT VERIFIED due to missing Rust toolchain in container.

## 12. Phase 3 action-combat source implementation — 2026-12-09

- Implemented Phase 3 across `arpg_domain`, `arpg_content`, `arpg_content_check`, `arpg_app`, `game/assets/data/{skills,enemies}`, and `game/tests/fixtures/{valid,invalid_skill,invalid_enemy}` (91 total source-level tests across `/game`: 46 domain, 7 content, 2 CLI, 36 app).
- Container/source hygiene review only: no `unsafe` blocks, zero Bevy imports in `arpg_domain`, root workbench kept separate, no `.github` workflows, and no hand-authored `Cargo.lock`. These are static observations, not executed Rust validation.
- **Validation remains NOT RUN / NOT VERIFIED:** `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, native `cargo run -p arpg_app`, and manual smoke tests.

## 13. Phase 3 post-implementation static review — 2026-12-10

**Reviewed source:** Phase 3 action-combat implementation on `main`; review corrections are recorded in commits `9c60879`, `c4b0cca`, and `169f8a7`.  
**Review type:** GitHub source inspection and targeted source correction only; no Rust compiler or native runtime was available.

- **Compile defect corrected:** `ActionRuntime::try_interrupt` returns `bool`, but enemy incoming-damage handling called `.is_ok()` as if it returned `Result`. Removed the invalid method call and use the boolean result directly.
- **Evade/telegraph ordering corrected:** Previously, Evade displacement ran in `GameplaySet::Movement`, before the action lifecycle could transition from `Windup` to `Active` in `GameplaySet::Combat`. An enemy telegraph resolving later in that same Combat set could therefore test the player's pre-Evade position on the exact frame Evade became active. Evade displacement now runs after `resolve_player_combat` and before `resolve_enemy_combat`, so a newly activated Evade updates the authoritative player position before enemy strike geometry is evaluated.
- **Schedule intent:** `Input -> Navigation -> Movement -> Combat`; within Combat, player action lifecycle/resolution -> active Evade displacement -> enemy strike resolution. Camera and visual synchronization remain later in the existing ordered schedule.
- The Phase 3 implementation has meaningful pure-domain and headless integration test source, including action lifecycle, geometry, evade grid traversal, enemy telegraphs, explicit skill requests, and damage/death behavior. Test source is not evidence of passing execution.
- **Validation remains NOT RUN / NOT VERIFIED:** `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, content validation, native launch, and manual gameplay smoke tests. The source corrections above must be compiled and exercised on the Rust-enabled PC.
- **Phase 3 remains In progress / unaccepted.** No claim is made that the new schedule or the full workspace compiles until the required commands are run.

 
## 14. Full repository static audit and corrective changes — 2026-12-10

**Audit base:** latest `main` at start of audit was `5932334dad39a0983ae48812542b5736f280ffb3`.  
**Audit scope:** repository tree inventory (54 tracked files under `/game`); source inspection of Rust manifests, domain/content/runtime systems, representative RON assets and fixtures; current project specifications/status/decision records; and the root workbench's export, embedded templates, and RON validator.  
**Review type:** source and documentation inspection through GitHub. No Rust toolchain or local workbench dependency installation was available in the audit container.

### R-011 — Movement-producing action policy was accepted in unsupported lifecycle phases

- **Severity:** Medium — content/runtime contract defect.
- **Finding:** `ActionSpec::validate` validated each movement policy independently but allowed `MovementProducing` during `Windup` or `Recovery`. The Bevy runtime only creates and advances an Evade displacement plan when the action enters `Active`; those unsupported values would stop ordinary movement without producing displacement.
- **Correction:** `ActionSpec::validate` now rejects `MovementProducing` outside `Active`. Added domain regression coverage for both invalid phases.
- **Status:** Corrected in source; Cargo test NOT RUN.

### R-012 — Missing active skill definition left stale action snapshot data

- **Severity:** Low/Medium — defensive lifecycle correctness.
- **Finding:** If an active skill definition became unavailable (for example during a future content hot-reload), `ActionRuntime::tick` returned to `Idle` but did not clear phase timers, the one-shot resolution guard, or the committed target.
- **Correction:** The missing-definition path now clears the complete active-action snapshot while preserving independent cooldown state. Added regression coverage.
- **Status:** Corrected in source; Cargo test NOT RUN.

### R-013 — Zero-windup offensive actions could enter Active without resolving in the ECS runtime

- **Severity:** Medium — skill execution defect for valid content.
- **Finding:** `ActionRuntime::try_begin_action` correctly returns `resolve_strike_window = true` when `windup_seconds == 0`. However, player Navigation ignored that outcome for offensive skills, and the subsequent Combat tick saw an already-active action and did not emit the Active-entry event again. A valid zero-windup offensive skill could therefore fail to apply its effect.
- **Correction:** `PlayerActionState` now carries a one-shot `pending_active_resolution` from Navigation into Combat. Combat consumes it exactly once alongside normal Active-entry resolution. Added a domain regression test for the immediate Active-entry contract.
- **Status:** Corrected in source; ECS and domain tests NOT RUN.

### R-014 — Legacy workbench ZIP export could distribute an incomplete workspace with obsolete licence metadata

- **Severity:** High — provenance/licensing and developer workflow risk.
- **Finding:** The root workbench exported an embedded Phase 0-only Rust scaffold rather than the current `/game` tree. Its embedded Cargo manifest and `LICENSE` template still declared MIT/Apache-2.0 terms, while the live repository now uses the custom non-commercial licence. The archive also omitted Phase 3 source and the root licence referenced by `game/LICENSE`.
- **Correction:** Removed the ZIP export action from the workbench. The repository explorer now identifies its embedded files as a legacy Phase 0 snapshot and links to canonical `/game`. Corrected the stale embedded Cargo licence identifier and removed the embedded permissive dual-licence text. Updated the AI workflow and architecture documentation to prohibit use of the snapshot as current implementation source.
- **Status:** Corrected at source level (subsequently restored the missing `Download` icon import in `src/components/RepoExplorerView.tsx`; root workbench lint and build pass). The snapshot itself remains historical and intentionally incomplete; export must remain disabled unless a complete canonical sync and validation are implemented.

### R-015 — Workbench RON validator accepted duplicate struct fields

- **Severity:** Low/Medium — validator parity defect.
- **Finding:** The prototype zone-metadata parser used `Map.set` without checking whether a field key had already been encountered. Duplicate RON fields could be silently overwritten by the last occurrence instead of reported.
- **Correction:** The parser now reports a syntax error and stops parsing when a duplicate field is encountered, for both string and scalar fields.
- **Status:** Corrected in source; workbench lint/build NOT RUN.

### R-016 — Workbench RON validator overstated its parity with the Rust content checker

- **Severity:** Medium — misleading tooling label.
- **Finding:** The workbench validator only understands the prototype zone-metadata schema, while the authoritative Rust checker validates zones, skills, and enemy archetypes. Its UI claimed to mirror the full CLI.
- **Correction:** Renamed and relabelled it as a zone-metadata prototype validator and explicitly directed users to `arpg_content_check` for authoritative zone/skill/enemy validation.
- **Status:** Corrected in source; workbench lint/build NOT RUN.

### R-017 — Phase 3 schedule documentation did not reflect the corrected Evade execution order

- **Severity:** Medium — specification/source mismatch.
- **Finding:** The Phase 3 specification described Evade displacement as part of the general Movement stage, but the corrected implementation advances player action transitions first, then Evade displacement, then enemy strike resolution inside Combat.
- **Correction:** Updated the Phase 3 specification to document the actual ordered sequence and the zero-windup and MovementProducing phase contracts.
- **Status:** Corrected in documentation.

### Current verification state after audit

- Source-level tests present: **91 total** (46 domain, 7 content, 2 CLI, 36 app). These are test definitions, not passing test results.
- `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, and native Bevy launch/manual testing: **NOT RUN / NOT VERIFIED**.
- Root workbench TypeScript lint (`tsc --noEmit`) and production build: **PASSED** on 2026-12-10 after restoring the missing `Download` icon import in `src/components/RepoExplorerView.tsx`.
- Phase 0 through Phase 3 remain **In progress / unaccepted** until their own acceptance evidence is recorded.

### Residual engineering risks

- Navigation and Evade collision still use grid occupancy plus sampled world-segment checks, not continuous capsule collision.
- Player/enemy dynamic body separation and push-out are not implemented.
- Enemy click selection still uses spherical proxies; visual alignment and usability require native testing.
- Combat timings, ranges, damage, and encounter pacing remain provisional.
- Determinism, performance, frame-time behavior, and gameplay feel have not been profiled or validated in the native runtime.
- Runtime content loading has a documented built-in-default fallback path; production policy for missing/invalid required content should be revisited before content scale grows.
- The root workbench's historical embedded file snapshot is not synchronized with the canonical game. Export remains disabled.

## 15. Phase 4 equipment, inventory, loot, UI & save/load source implementation — 2026-12-10

- Implemented Phase 4 (`docs/phase-4/PHASE_4_SPEC.md`, `ADR-P017` through `ADR-P022`) across `arpg_domain` (`item`, `inventory`, `equipment`, `stats`, `loot`, `save`, `ids`, `combat`), `arpg_content`, `arpg_content_check`, `arpg_app` (`items`, `inventory_ui`, `input`, `player`, `enemy`, `app`), `game/assets/data/{modifiers,items,loot_tables,enemies}`, and `game/tests/fixtures/{valid,invalid_item,invalid_loot}`.
- Static hygiene checks run on 2026-12-10 across all 35 `.rs` files and 38 `.ron` files: **117 source-level `#[test]` functions at the initial Phase 4 audit point** (62 domain, 8 content, 2 CLI, 45 app); subsequent R-020/R-021 regression coverage brings the current inventory to 119, zero `unsafe` blocks, zero `.unwrap()`/`.expect()` calls, zero Bevy imports in `arpg_domain`, zero missing `pub` item/field doc comments, and balanced RON delimiters with valid ID cross-references.
- **Validation remains NOT RUN / NOT VERIFIED (`NO_RUST_TOOLCHAIN`):** `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, native `cargo run -p arpg_app`, and manual Phase 0–4 smoke tests. Phase 4 remains **In progress / unaccepted** until verified on a Rust-enabled PC.



### R-020 — Inventory and equipment accepted catalog-forged rolled modifiers

- **Severity:** High — authoritative item/stat integrity defect.
- **Finding:** Public item ingress paths validated stack/rarity structure and generic numeric bounds, but did not resolve each rolled `ModId` against the active `ItemCatalog`. A caller could inject an unknown affix, an affix not eligible for the item's category, a forged display/stat identity, or a value that differed from the authored fixed affix magnitude. Inventory insertion/replacement and equipment insertion/equip could therefore admit item state that did not originate from validated content.
- **Correction:** Added `ItemCatalog::validate_instance` as the authoritative catalog-backed validation boundary. It validates the base definition, rarity/quantity/duplicate rules, affix existence, category eligibility, display name, stat identity, and exact authored magnitude. Inventory acceptance/add/insert/replace and equipment direct insertion/equip now call this method. Save restoration also passes reconstructed instances through the same boundary. Added regression coverage for ineligible and forged modifiers.
- **Status:** Corrected in source; Rust tests and compilation **NOT RUN**.

### R-021 — Save writes could truncate the previous valid save

- **Severity:** High — persistence durability risk.
- **Finding:** Runtime save used `fs::write` directly on the destination. A process termination or storage failure during the write could leave the existing save truncated or corrupt.
- **Correction:** Save output is now written to a uniquely created sibling temporary file, fully written, flushed, and `sync_all`'d before promotion. Rename is used for replacement where supported. On platforms that reject replacing an existing file, the previous save is moved to a sibling backup; failed promotion attempts restore it, and a failed restore reports the backup path. Added a replacement regression test.
- **Limitations:** This protects the prior file from ordinary partial-write failures and handles common cross-platform rename differences, but it is not a universal power-loss transaction: parent-directory metadata is not explicitly synced, and a crash during the backup fallback can leave the prior save under its backup filename. Rust/native execution remains **NOT RUN**.
- **Status:** Corrected in source; Rust tests and compilation **NOT RUN**.

### Verification after R-020 / R-021 corrections

- Source-level test definitions: **119 total** (63 `arpg_domain`, 8 `arpg_content`, 2 `arpg_content_check`, 46 `arpg_app`). Counts are source inventory only, not test results.
- `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, native Bevy launch, and manual gameplay/save-recovery testing: **NOT RUN / NOT VERIFIED**.

## 16. Phase 5 character progression source implementation — 2026-12-10

- Implemented Phase 5 (`docs/phase-5/PHASE_5_SPEC.md`, `ADR-P023` through `ADR-P027`) across:
  - `arpg_domain`: `ids::PassiveNodeId`, `attributes` (`AttributeId`, `Attributes`, `ProgressionStatModifiers`), `passives` (`PassiveNodeDefinition`, `PassiveCatalog` DAG validation & `baseline_phase5()`), `progression` (`CharacterProgression`, bounded `1..=10` XP curve, multi-level carryover & level-cap clamping, prerequisite-checked allocation, leaf-only refund, `respec_all`, `from_parts_validated`), `combat` (`EnemyCombatConfig.xp_reward`), `stats` (`aggregate_character_stats_with_progression`), and `save` (`SAVE_SCHEMA_VERSION = 2` `SaveFileV2`, `SavedProgression`, explicit `migrate_v1_to_v2`, `parse_and_migrate_save_ron`, `to_save_file_v2`, `restore_from_save_ron`).
  - `arpg_content` / `arpg_content_check`: `EnemyContentDefinition.xp_reward`, `PassiveNodeContentDefinition`, `passives/*.ron` loading & DAG cross-validation, CLI count reporting, and `tests/fixtures/invalid_passive`.
  - `game/assets/data/passives/*.ron`: 7 connected passive DAG nodes (`battle_origin` root + offensive, defensive, and tempo branches), plus `xp_reward` on `ashen_stalker.ron` (`60`) and `ashen_mauler.ron` (`110`).
  - `arpg_app`: `ProgressionPlugin` (`GamePassiveCatalog` preserving explicit `load_error` without silent default fallback when on-disk `assets/data/passives` fails validation, `PlayerProgression`, once-per-enemy-death `EnemyXpAwarded` / `award_xp_on_enemy_death`, `PlayerLevelUpMessage`, `ProgressionCommandRequest`, interactive `[P]` progression UI overlay with 2-click respec confirmation), `items.rs` (`SaveFileV2` save & `V1`/`V2` load migration + unified stat sync without free heals), `input.rs` (`[P]` toggle + modal `UiInputCapture` blocking), `inventory_ui.rs` (`Lv.` / `XP` / unspent points HUD readout & `Char [P]` button), `player.rs` (`PlayerProgression::default()`), and `app.rs` (5 new Phase 5 headless integration tests).
- Static hygiene checks run on 2026-12-10 across all `39` `.rs` files and `48` `.ron` files: **136 source-level `#[test]` functions** (`73` `arpg_domain`, `9` `arpg_content`, `2` `arpg_content_check`, `52` `arpg_app`), zero `unsafe` blocks, zero `.unwrap()`/`.expect()` calls, zero Bevy code references in `arpg_domain`, zero missing `pub` item/field/enum doc comments, balanced RON delimiters, and verified passive DAG & enemy XP cross-references. Static checks are not compilation or runtime validation.

### R-022 — Phase 5 XP curve, attribute coefficients, and passive node magnitudes remain provisional

- `xp_required_for_next_level(level) = 100 * level`, `MAX_CHARACTER_LEVEL = 10`, enemy `xp_reward` (`60`/`110`), per-point attribute bonuses (`Might`/`Vitality`/`Agility`), and the `7`-node passive DAG magnitudes authored in `assets/data/passives/*.ron` are initial vertical-slice tuning values awaiting native combat pacing and progression feel verification.
- **Validation remains NOT RUN / NOT VERIFIED (`NO_RUST_TOOLCHAIN`):** `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, native `cargo run -p arpg_app`, and manual Phase 0–5 smoke tests. Phase 5 remains **In progress / unaccepted** until verified on a Rust-enabled PC.


## 17. Phase 5 full source audit and corrective pass — 2026-12-10

**Audit base:** latest Google AI Studio implementation observed at `5a43a60c03644f9c4725da1ba968c0948c9644dd`.  
**Audit scope:** full repository tree inventory (202 tracked paths), Phase 5 design/status/decision documentation, all Phase 5 domain modules (`ids`, `attributes`, `passives`, `progression`, `stats`, `save`, enemy combat configuration), content schemas/loader/validator/CLI, authored passive/enemy RON and fixtures, Bevy progression/input/items/UI/plugin integration, save migration and runtime stat synchronization.  
**Review type:** static source and documentation audit through GitHub. No local Rust toolchain or native runtime was available. The audit corrections below are source-level changes only; no compilation or test execution is claimed.

### R-023 — Progression UI contained compile-blocking domain API mismatches

- **Severity:** Critical — workspace compile blocker.
- **Finding:** `sync_progression_ui` treated `CharacterProgression::can_allocate_passive`'s `Result<(), ProgressionError>` as a boolean in both a boolean expression and an `if` condition. It also accessed `PassiveNodeDefinition.cost` and `.summary`, while the domain type exposes `point_cost` and `description`.
- **Correction:** Both availability checks now use `.is_ok()`; passive UI labels now read `point_cost` and `description`.
- **Status:** Corrected in source. `cargo check` remains **NOT RUN**, so additional compiler diagnostics may remain.

### R-024 — Passive catalog accepted disconnected root components

- **Severity:** Medium — passive graph contract defect.
- **Finding:** The previous reachability pass seeded traversal from every root. In a finite acyclic graph with all prerequisite references resolved, each node is reachable from some root, so the check did not reject multiple disconnected passive trees despite the Phase 5 contract requiring one connected network.
- **Correction:** Added a weak-connectivity traversal across both prerequisite and dependent edges from the first root. Nodes outside that component are rejected. Added a regression test with two independent roots.
- **Status:** Corrected in source; Rust test **NOT RUN**.

### R-025 — Same-frame max-health reduction could produce an invalid save snapshot

- **Severity:** Medium — persistence consistency defect.
- **Finding:** Progression/equipment commands and Save requests are processed in Combat, while reactive effective-stat synchronization occurs later in VisualSync. If a Vitality/passive refund or equipment change reduced maximum health and a Save request was processed in the same frame, the snapshot could capture current health above the newly calculated maximum and then fail restoration.
- **Correction:** The Save branch now recomputes the same unified effective-stat breakdown and reconciles current health before constructing the save DTO. It also updates the effective-stat and movement/action-speed caches.
- **Status:** Corrected in source; runtime regression testing **NOT RUN**.

### R-026 — Confirmed enemy kills could lose XP when the player died in the same frame

- **Severity:** Medium — reward lifecycle inconsistency.
- **Finding:** The XP system marked a newly dead enemy as `EnemyXpAwarded` but skipped the reward if the player was dead at that instant. A simultaneous player/enemy death therefore permanently discarded the confirmed kill reward.
- **Correction:** XP award now depends on the authoritative enemy death transition and the existence of the player progression component, not the player's same-frame health state. A confirmed kill pays its configured XP even if the player also dies in that frame.
- **Status:** Corrected in source; simultaneous-death ECS test **NOT RUN**.

### R-027 — Invalid-passive runtime test used a malformed schema rather than a valid graph fixture

- **Severity:** Low — test precision.
- **Finding:** The runtime loader test used legacy passive field names `summary` and `cost`, and a zone fixture with fields not present in the current `ZoneMetadata` schema. RON deserialization therefore failed before passive graph validation was reached.
- **Correction:** Updated both fixtures to the current `ZoneMetadata` and `PassiveNodeContentDefinition` schemas; the passive record supplies a valid modifier while retaining a missing prerequisite. The test now reaches the intended cross-node validation path.
- **Status:** Corrected in source; test **NOT RUN**.

### R-028 — Public attribute-point helper could overflow for arbitrary input

- **Severity:** Low — public arithmetic robustness.
- **Finding:** `expected_attribute_points_for_level(u32::MAX)` used ordinary multiplication after saturating subtraction. The function is normally called with validated levels, but as a public helper it could overflow for arbitrary caller input.
- **Correction:** Changed the multiplication to `saturating_mul`.
- **Status:** Corrected in source; Rust test/compile **NOT RUN**.

### Updated Phase 5 source inventory and verification

- Source-level test definitions: **137 total** (**74** `arpg_domain`, **9** `arpg_content`, **2** `arpg_content_check`, **52** `arpg_app`). This is a source inventory, not a passing test result.
- The disconnected-graph regression adds one domain test to the prior documented 136-test inventory.
- `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, native Bevy launch, and manual Phase 0–5 gameplay/save tests remain **NOT RUN / NOT VERIFIED**.
- Phase 0 through Phase 5 remain **In progress / unaccepted**. The critical compile blocker found in this audit was corrected in source, but the workspace must still be compiled locally to discover any additional diagnostics.

### Remaining Phase 5 risks and limitations

- XP curve, maximum level, enemy XP rewards, attribute coefficients, passive magnitudes, and encounter pacing remain provisional under R-022 and need native gameplay tuning.
- The progression panel uses fixed pixel dimensions and has not been validated at smaller resolutions, UI scaling settings, or different aspect ratios.
- The progression UI presents XP as a numeric fraction/readout; a dedicated visual XP progress bar is not implemented.
- A multi-level XP award emits one aggregate `PlayerLevelUpMessage` carrying `levels_gained`, rather than one separate message per gained level. Consumers must process the aggregate count.
- Existing Phase 0–4 risks and outstanding native validation remain in force; no earlier phase is accepted by this audit.


### R-029 — CharacterProgression deserialization bypassed aggregate invariants

- **Severity:** High — domain invariant boundary defect.
- **Finding:** `CharacterProgression` derived Serde `Deserialize` while its fields were private and its valid state was otherwise constructed through `new`, XP operations, allocation methods, and `from_parts_validated`. A caller could deserialize a crafted value directly and bypass level/XP consistency, point conservation, attribute bounds, duplicate passive, and prerequisite checks.
- **Correction:** Removed direct Serde serialization/deserialization derives from the runtime aggregate. Persistence remains exclusively through `SavedProgression` and `SaveFileV2`, whose conversion to the domain aggregate calls `from_parts_validated` against the active `PassiveCatalog`.
- **Status:** Corrected in source; Rust compile/tests **NOT RUN**.


### R-030 — Enemy XP award history is not persisted across application restarts

- **Severity:** High — progression exploit / acceptance gap.
- **Finding:** `EnemyXpAwarded` is an ECS marker only. `SaveFileV2` persists player progression, inventory, equipment, health, and position, but no stable encounter/enemy reward ledger. Enemies are freshly spawned on a new application session, so the same courtyard encounter enemies can be killed again and award XP again after loading a save. The marker prevents repeated processing only while the original enemy entity exists in the current runtime.
- **Required correction:** Introduce stable authored encounter/enemy identity and persist the set of already-paid enemy reward identities in the versioned save DTO. Restore the ledger before subsequent enemy deaths can award XP; add V1/V2 migration defaults and tests proving a killed enemy cannot pay again after restart/load. Do not use transient Bevy `Entity` IDs or only an array index that can silently change when encounter ordering changes.
- **Status at original audit:** Open. **Resolution (2026-12-10):** Corrected in source by schema-3 persistence and stable encounter spawn identities; see Section 18. Legacy V1/V2 saves migrate with an empty ledger because prior reward history is not recoverable from those formats.

### R-031 — Passive UI did not distinguish insufficient points from unmet prerequisites

- **Severity:** Low/Medium — progression feedback defect.
- **Finding:** The UI displayed every unallocatable node as `LOCKED`, even when prerequisites were met and the only failure was insufficient passive points. The Phase 5 UI contract includes a distinct `NEED PTS` state.
- **Correction:** Passive node labels now map `InsufficientPassivePoints` to `NEED PTS`, `PrerequisiteNotMet` and other failures to `LOCKED`, and successful allocation eligibility to `AVAILABLE`.
- **Status:** Corrected in source; native UI verification **NOT RUN**.


## 18. R-030 persistent enemy XP ledger correction — 2026-12-10

**Correction base:** main after the Phase 5 audit corrections and R-030 open-gap documentation.  
**Review type:** static source review through GitHub. No local Rust toolchain, Cargo build, automated test execution, or native runtime was available.

### Source corrections

- Added typed EnemySpawnId (spawn.<name>) to arpg_domain::ids.
- Added stable IDs to the authored courtyard encounter slots:
  - spawn.courtyard_ashen_stalker
  - spawn.courtyard_ashen_mauler
- Enemy spawn metadata carries the stable identity independently of the array index used for deterministic loot seeding. Duplicate spawn IDs in one encounter configuration are rejected.
- Added PaidEnemyXpLedger as a runtime resource containing a BTreeSet<EnemySpawnId>.
- XP award processing records the stable identity before awarding XP and checks the ledger as a second idempotency boundary. The transient EnemyXpAwarded marker remains a same-runtime optimization, not the persistent source of truth.
- On OnEnter(InWorld), the ledger is restored from the configured save envelope before spawn_enemies. Previously paid enemy spawns are omitted from the encounter, preventing repeat XP and repeat loot from those authored spawns. F9 load also replaces the live ledger with the restored snapshot and despawns already-present enemy entities whose stable IDs are paid.
- Bumped SAVE_SCHEMA_VERSION to 3 and introduced SaveFileV3 with paid_enemy_xp. SaveFileV1 migrates through V2 to V3; V2 migrates directly to V3. Both legacy migrations initialize an empty ledger because the old schemas contain no stable enemy reward history.
- Save restoration returns the validated ledger alongside progression, inventory, equipment, health, and position. Save/load applies it only after the full snapshot has validated.

### Regression coverage added or extended

- Domain save round-trip verifies a paid EnemySpawnId survives V3 serialization, parsing, and restoration.
- Domain migration test verifies a V2 save migrates to V3 with an empty ledger.
- Existing V1 migration test now verifies the V3 result has an empty ledger.
- Runtime save/load test verifies the ledger is restored and an already-paid enemy death cannot award XP again.
- Runtime startup test writes a V3 save, enters InWorld, and verifies the paid enemy is not spawned; the unpaid enemy remains present.

### Remaining compatibility and validation limits

- A V1/V2 save cannot distinguish previously killed enemies from enemies never killed. Its required migration default is an empty ledger; therefore the first run after upgrading such a legacy save cannot reconstruct old reward history. Once saved as V3, subsequent restarts preserve the ledger.
- Stable spawn IDs are authored encounter identity. Renaming an ID intentionally creates a new reward identity and can make that spawn eligible again; keep IDs stable across encounter edits.
- Source-level test inventory after this correction: **139** definitions (**75** arpg_domain, **9** arpg_content, **2** arpg_content_check, **53** arpg_app). This is not a test-pass count.
- cargo generate-lockfile, cargo fmt --all --check, cargo check --workspace, cargo test --workspace, cargo clippy --workspace --all-targets, cargo run -p arpg_content_check -- assets/data, native Bevy launch, and restart/load gameplay verification remain **NOT RUN / NOT VERIFIED**.
- Phase 0 through Phase 5 remain **In progress / unaccepted** pending actual local validation evidence.


## Phase 6 — independent static audit and correction record (2026-12-10)

**Initial inspected base:** Google AI Studio commit `7c167b6c790f08f935010b3aa38022f64a54344f`. Follow-up corrections were committed directly to `main`.
**Review type:** GitHub source/content inspection and source edits. No Cargo build, Rust tests, content-check execution, or native runtime was available.

### Additional incomplete-content defect found during correction

The initial Phase 6 implementation contained zero-byte files for `campaigns/ashen_march.ron`, all four `objectives/*.ron` definitions, `zones/obsidian_sanctum.ron`, and the positive campaign/objective fixtures. The two other zone files contained metadata only, with no authored Phase 6 layout. This meant the claimed authored three-zone campaign was not represented by complete RON content.

**Correction:** Populated the campaign manifest, all three zone layouts, all four objective definitions, and the valid fixture's zone/campaign/objective records. Replaced the zero-byte negative campaign/objective/transition fixtures with structurally meaningful missing-zone, cyclic-objective, and blocked-arrival cases. Their validator outcomes still require execution. RON parsing has not been executed.

### R-032 — Campaign catalog failure may leave a playable built-in fallback

- **Severity:** High — authored-content integrity / acceptance risk.
- **Original finding:** `GameCampaignCatalog::load_or_report` installed `CampaignCatalog::baseline_phase6()` even when authored content failed, while some runtime entry points could still consult the fallback.
- **Correction applied:** Added `GameCampaignCatalog::is_valid()`. Missing campaign content now sets `load_error` rather than reporting success. Initial world setup, world input, enemy spawning, campaign encounter/location tracking, interactions, pending zone reloads, and save/load operations now check validity and refuse campaign gameplay when authored content is unavailable. The loader also requires exactly one campaign manifest and exact coverage of its authored zone list. The baseline catalog remains only as an inert placeholder needed to construct dependent resources; it is not a valid gameplay source.
- **Status:** Partially corrected; **R-038 remains open**. Most runtime entry points reject invalid content, but the player spawn system is independently registered and still lacks a campaign validity guard. Execution and headless regression tests are NOT RUN. The baseline catalog remains a structurally valid inert placeholder, not an approved gameplay source.

### R-033 — Encounter/reward persistence and loot lifecycle

- **Severity:** High — progression/economy integrity.
- **Original finding:** Partial encounter clears and save/load ordering could leave an encounter with every spawn's XP already paid but no persisted encounter-clear event. The previous implementation also discarded uncollected world drops on zone unload/save load without an explicit player-facing policy.
- **Corrections applied:**
  - Campaign tracking now reconciles every authored encounter against the stable `PaidEnemyXpLedger`. If all spawn IDs are paid while `cleared_encounters` lacks the encounter, it applies `EncounterCleared` and grants only rewards not already in `consumed_rewards`.
  - Adopted ADR-P035: `WorldPickup` drops are explicitly transient and are forfeited on leaving a zone, loading a save, or cross-zone checkpoint recovery. Player-facing status messages warn when saving excludes drops and when drops are discarded by transition, load, or checkpoint recovery. Collected inventory items remain persistent.
  - Added ADR-P036 for paid-spawn reconciliation and updated SaveFileV4 documentation to state the transient-drop contract.
- **Trade-off:** Unclaimed loot is intentionally lost on those zone reload boundaries. There is no persistent world-drop ledger or save DTO for unclaimed ground items. This is an explicit design decision rather than a persistence guarantee.
- **Regression coverage added:** Pure-domain tests cover partial paid-spawn sets, fully paid encounter reconciliation, objective completion, and idempotent repeat reconciliation.
- **Status:** Source/documentation correction and source-level regression tests applied; tests and native verification **NOT RUN**. Confirm reward idempotency, partial encounter restoration, and all warning paths locally.

### Phase 6 validation debt

- `cargo generate-lockfile`, `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, and `cargo run -p arpg_content_check -- assets/data`: **NOT RUN**.
- Positive/negative fixture tests: **NOT EXECUTED**.
- Native three-zone transition, partial encounter clear/revisit, checkpoint death recovery, save/restart/load, and ground-loot forfeiture messaging: **NOT VERIFIED**.
- Phase 0 through Phase 7 remain **In progress / unaccepted** pending executed validation evidence and resolution of open findings.


## Phase 7 — source foundation audit (2026-12-10)

**Status:** In progress; pure-domain foundations committed, runtime/content/persistence integration outstanding.  
**Review type:** Static source inspection and repository edits only. Rust toolchain, tests, content checker, and native runtime were not executed.

### Implemented source foundations
- Typed IDs added for boss, boss attack, recipe, and replay run identity.
- Pure-domain boss state machine includes ordered 70%/35% thresholds, deferred overkill across phase transition intervals, committed immutable telegraph geometry, one-shot attack resolution, per-attack cooldowns, and definition validation.
- Pure-domain crafting applies catalog-eligible weighted affixes deterministically and stages inventory/equipment changes before committing. Stable item instance identity is preserved.
- Inventory/equipment gained stable-identity replacement and exact material-quantity consumption support.
- Pure-domain replay entry atomically consumes catalog-validated Supply material and allocates a deterministic monotonic run identity. Completion/failure/abandon states, replay-state validation, and reward idempotency are represented.
- Boss and crafting RON schemas, loader support, domain validation, production assets, positive fixtures, and invalid boss/recipe fixtures are present. Content-checker summaries include both definitions.
- GameItemCatalog now loads authored boss/recipe catalogs and marks Phase 7 unavailable when required boss/recipe/echo loot content is absent; the Phase 4 fallback carries an explicit Phase 7 load error.
- SaveFileV5 stores crafting sequence and replay state; explicit V1–V4 migrations and restore-time replay validation are implemented. Runtime save/load resources now capture/restore both fields.
- Bevy crafting request processing is wired into the ordered gameplay schedule; crafting station/UI and player-facing input path remain outstanding.
- Domain tests were added for boss phase/attack behavior, crafting inventory/equipment success and failure atomicity, replay entry/completion/failure semantics, and V5 migrations/round-trip. These tests have **NOT BEEN RUN**.

### Remaining Phase 7 audit requirements
- Review threshold edge cases, repeated damage during transition, attack cooldown restore, and all invalid numeric inputs.
- Verify crafting cannot target supplies, duplicate an affix, consume materials on failure, or desynchronize equipped stat aggregation.
- Verify replay state restoration rejects impossible active/last/reward combinations and that reward generation is transactional with run completion.
- Implement the Obsidian Warden Bevy entity, phase AI, locked telegraph presentation, boss health/phase HUD, and first-clear campaign reward integration.
- Verify the implemented crafting station geometry/proximity, [C] interaction, selected-item UI, input capture, and equipped-item stat reconciliation in the native runtime.
- Implement Echo Altar, replay run lifecycle, boss replay spawning, reward loot roll keyed by ReplayRunId, and no-XP/no-campaign-reward policy.
- Finish active replay save/load semantics. SaveFileV5 and V1–V4 migrations are present, but replay entity reconstruction and active-run interruption behavior are not implemented.
- Execute formatting, workspace check/tests/Clippy/content-check, then native boss/crafting/replay/save-restart scenarios.

No Phase 7 acceptance claim is made. Phase 6 remains unaccepted.


### R-034 — Active Echo replay persistence is not yet paired with boss reconstruction

- **Severity:** High — save/reward integrity.
- **Finding:** SaveFileV5 persists an active ReplayRun identity and seed, and the app restores ReplayRuntime, but the Bevy Echo boss spawn/reconstruction lifecycle is not implemented yet. If a future entry system becomes available before reconstruction is completed, loading an active run could leave a persisted active run with no boss entity.
- **Mitigation now:** No runtime system currently starts Echo runs. Save/load validates ReplayState/crafting sequence, refuses save/load while a run is active, and rejects a loaded V5 snapshot containing an active run. This is the explicit temporary policy until boss reconstruction exists.
- **Required before Echo entry ships:** Either reconstruct the boss at its authored start state from the same run ID/seed without charging again, or retain the active-run save/load block and document the crash/restart limitation. Add save/restart/reward idempotency tests.

### R-035 — Crafting request processor is not yet station-gated

- **Status:** Corrected in source; validation pending. See the correction record below.
- **Original finding:** The processor previously trusted that a request originated from an authorized station UI. The station geometry, [C] interaction, selected-item request sender, and authoritative proximity/objective checks have since been added.
- **Remaining verification:** Confirm pointer/keyboard capture and station interaction in the native Bevy runtime. Rust compile/tests remain NOT RUN.



### R-036 — Echo completion could claim reward before loot generation succeeds

- **Severity:** High — replay reward integrity.
- **Finding:** The pure-domain completion method updated the completed-run counter and rewarded-run ledger without requiring reward generation to have succeeded. A future runtime that calls completion before rolling and staging loot could permanently consume the run's reward entitlement if loot generation fails.
- **Correction:** Added ReplayState::complete_run_transactionally. It validates the active run, invokes a reward-preparation closure, stages the replay-state completion, and commits the state only after reward preparation succeeds. The prepared reward value is returned to the caller for commit. The closure contract explicitly requires temporary/staged output and forbids external side effects before success.
- **Regression coverage:** Added source tests for reward-preparation failure leaving the active run and reward ledger unchanged, and successful staged reward preparation committing completion exactly once.
- **Integration requirement:** The future Echo runtime must stage inventory, item-ID allocator, and any world-drop creation before calling this method, then commit the returned reward output only after the replay-state transaction succeeds. Do not use the legacy complete_run method for a reward path that can fail.
- **Validation:** Tests are authored but **NOT RUN**; no compilation claim is made.


### R-037 — Persisted Echo run history accepted impossible sequence gaps

- **Severity:** Medium/High — save integrity and reward ledger correctness.
- **Finding:** ReplayState validation previously required IDs to be below next_run_id but did not require the active or last run to be the immediately preceding allocated ID. A malformed save could therefore contain gaps or a last-run record older than a reward already present in the ledger.
- **Correction:** Validation now enforces contiguous allocation at the active/last boundary, requires no-run state to retain the initial sequence, and requires all previously rewarded run IDs to precede the last resolved run. The active run cannot already be rewarded.
- **Regression coverage:** Added source test covering valid completed-then-failed history and rejection of a regressed last-run identity and skipped next ID.
- **Validation:** Source tests are **NOT RUN**.


### R-035 — Crafting requests were not station-gated

- **Status:** Corrected in source; validation pending.
- Added the authored `loc.crafting_anvil` location trigger to the Ashen Courtyard as the Wayfarer's Anvil.
- Added [C] interaction to open/close the existing inventory crafting surface only while within the authored station radius and after `obj.clear_courtyard` is complete.
- Added a Temper Selected UI action that emits an explicit request for the currently selected inventory/equipment item.
- The authoritative crafting request processor independently validates campaign content, current zone, objective completion, station identity, player proximity, and alive state. UI checks are not treated as an authority boundary.
- Validation: Rust formatting, compilation, tests, and native interaction are **NOT RUN**.


### R-038 — Player spawn bypasses the invalid-campaign startup gate

- **Severity:** High — fail-closed startup / campaign integrity.
- **Affected phases:** Phase 6 and every later phase using the campaign runtime.
- **Evidence:** `game/crates/arpg_app/src/plugins/player.rs` registers `spawn_player` directly on `OnEnter(AppState::InWorld)`. Its parameters include `NavWorld` and optional render assets, but not `GameCampaignCatalog`; the function validates only that the current navigation spawn point is walkable and that player health can be created. By contrast, `game/crates/arpg_app/src/plugins/world.rs::setup_test_environment` returns when `GameCampaignCatalog::is_valid()` is false, and input/enemy/campaign systems also contain validity checks. `WorldPlugin` orders environment setup before the same `spawn_player` system, but ordering is not a guard and does not prevent the independently registered player spawn.
- **Impact:** When required authored campaign content is missing or invalid, the independently registered spawn system still creates a Player entity and initializes its gameplay components even though campaign world setup returns early. Normal world-input handlers have their own validity checks, so this audit does not claim that ordinary mouse input remains usable; the defect is the unauthorized player/world-state creation itself. This violates the Phase 6 fail-closed contract and means R-032 is not fully resolved.
- **Required correction:** Add an authoritative `GameCampaignCatalog::is_valid()` check to `spawn_player` before entity creation. Preserve the existing walkability and health checks. Emit a clear diagnostic/status when refusing to spawn. Add a headless regression test that constructs an invalid campaign catalog, enters `AppState::InWorld`, and asserts that no entity with `Player` exists; also assert valid authored content still spawns exactly one player.
- **TDD / implementation status:** Production correction deliberately **not applied** in this pass. No `cargo` or `rustc` executable is installed in the execution container, so the regression test could not be run RED before the fix and GREEN afterward. The plan explicitly requires preserving this test-first gate rather than applying an unverified source patch.
- **Validation:** Static call-site/registration inspection only. Focused regression test, workspace tests, compile, Clippy, and native startup verification are **NOT RUN**.
- **Relationship to R-032:** R-032 remains partially mitigated but open until R-038 is corrected and the full invalid-content startup path is tested.

### Cross-phase review record — Phase 1 through Phase 7 (2026-12-10)

- **Phase 1:** Reviewed the pure-domain navigation/movement ownership and Bevy gameplay ordering. The documented click-to-move/pathfinding contracts remain the governing behavior; no new movement source patch was applied without executable Rust verification.
- **Phase 2–3:** Reviewed target selection, explicit player action requests, action lifecycle, movement policy, enemy telegraph scheduling, and evade displacement ordering. Phase 2's auto-repeat behavior remains a retired temporary harness; Phase 3 is the authoritative combat contract.
- **Phase 4:** Reviewed item identity/catalog validation, inventory/equipment mutation boundaries, loot generation, pickup flow, and staged save-file replacement. Existing R-019–R-021 corrections remain source-level and require execution; no new defect was promoted without a reproducible test.
- **Phase 5:** Reviewed progression point conservation, connected passive graph validation, stat reconciliation, XP award ordering, and persistent stable enemy-spawn reward identity. Existing R-023–R-031 corrections remain source-level and require execution.
- **Phase 6:** Reviewed catalog loading, zone lifecycle, encounter/reward reconciliation, checkpoints, save migration, and transient ground-drop behavior. R-038 is newly confirmed; R-033's transient-drop loss policy is explicit and documented rather than an unresolved persistence feature.
- **Phase 7:** Reviewed boss/crafting/replay domain models, RON validation, SaveFileV5 migrations, transactional reward completion, replay history validation, and crafting station request authorization. The crafting station is implemented in source; boss runtime/first-clear integration and Echo replay runtime/reconstruction are still absent.
- **Scope/verification limitation:** This was a static GitHub source/documentation audit. No source correction was applied where the plan required a failing test first. All Rust formatting, compilation, tests, Clippy, content-checker, and native checks remain NOT RUN / NOT VERIFIED.


## 12. Extended static source audit — 2026-12-11

**Historical inspected HEAD:** f7860d8fb496dd4f03b24b5f1928570784be3cb6
**Scope:** 44 Rust source files, 37 production RON files, 39 RON fixtures, Phase 1–7 specifications, and current project status/roadmap.  
**Method:** GitHub source/content inspection only. No Rust compiler, Cargo, test runner, content checker, or native runtime was available. Findings below are static conclusions; no test failure or runtime behavior is claimed as observed.

### R-039 — Weighted loot and affix sampling truncates valid u64 weight totals

- **Severity:** Medium — deterministic loot correctness / content validation.
- **Affected files:** game/crates/arpg_domain/src/loot.rs (RarityWeights::pick, LootTable::validate, roll_loot_table, roll_distinct_affixes).
- **Evidence:** RarityWeights::total returns u64, and loot-table validation accumulates weights as u64, but the three selection paths pass total.min(u32::MAX as u64) as u32 to next_u32_bounded. Validation does not reject totals above u32::MAX.
- **Impact:** Valid authored weights whose combined total exceeds u32::MAX are sampled only over the truncated lower range. Later entries/rarities/affixes can become unreachable and authored relative probabilities are not respected. Example: two entries each weighted u32::MAX cause the second entry's interval to be unreachable under the capped cursor.
- **Required correction:** Prefer a deterministic, rejection-sampled u64 bounded draw using the existing next_u64 PRNG, with checked accumulation and explicit rejection if the total overflows u64. Apply consistently to loot entries, rarity weights, and affix pools. Alternatively, consistently reject totals above u32::MAX at every validation boundary; do not validate a larger domain than the sampler can represent.
- **Required tests:** A loot table with combined weight above u32::MAX must be sampled across the full interval; rarity weights above the limit must not collapse to Normal; affix pools above the limit must retain reachability; deterministic output for identical seed/input must remain stable.
- **Status:** Open — source correction deferred pending TDD and Rust execution.
- **Validation:** Static inspection only; tests NOT RUN.

### R-040 — Save V4-to-V5 migration test expects the obsolete supported schema number

- **Severity:** Medium — automated test contract inconsistency; likely workspace test failure.
- **Affected file:** game/crates/arpg_domain/src/save.rs:1168–1184.
- **Evidence:** SAVE_SCHEMA_VERSION is 5. migrate_v4_to_v5 reports supported: SAVE_SCHEMA_VERSION for an unsupported input version, but rejects_bad_version_invalid_campaign_refs_and_blocked_zone_position expects supported: 4 for the same V4 input path.
- **Impact:** When this test executes, the returned error is expected to report supported version 5 while the assertion expects 4. The assertion is stale after the V5 schema bump.
- **Required correction:** Update the assertion to expect 5 and retain coverage that V4 input is migrated to V5 while unsupported schema numbers are rejected. Run the focused test and full workspace suite.
- **Status:** Resolved (2026-12-11). The assertion now expects supported schema 5.
- **Validation:** `save::tests::rejects_bad_version_invalid_campaign_refs_and_blocked_zone_position` passed as part of `cargo test -p arpg_domain`; all 96 domain tests passed.

### R-041 — Crafting recipe validation permits categories that cannot complete both rarity upgrades

- **Severity:** Medium — authored-content validation / crafting availability.
- **Affected file:** game/crates/arpg_domain/src/crafting.rs:25–47.
- **Evidence:** CraftingRecipe::validate currently requires only a non-empty affix pool for each allowed category. The same recipe supports Normal-to-Magic and Magic-to-Rare, and temper_equipment excludes already rolled affixes before selecting the next one. A category with exactly one eligible affix therefore passes recipe validation and can temper Normal-to-Magic, but cannot temper Magic-to-Rare.
- **Impact:** A recipe can be accepted by the content validator while advertising a progression path that is impossible for an allowed item category.
- **Required correction:** Require at least two distinct eligible affixes per allowed category for this two-step recipe, or make the recipe's supported rarity transitions explicit and validate the required pool size per transition. Keep duplicate ModId rejection and category eligibility checks.
- **Required tests:** A recipe with a category containing one eligible affix must fail validation; a category with two distinct eligible affixes must pass; runtime tempering must still exclude the first affix and add a different second affix.
- **Status:** Open — source correction deferred pending TDD and Rust execution.
- **Validation:** Static inspection only; tests NOT RUN.

### Current source inventory

- 44 Rust source files across the four workspace crates.
- 166 source-level test definitions: arpg_domain 96, arpg_app 58, arpg_content 10, arpg_content_check 2. These are source counts, not executed results.
- 37 production RON files under game/assets/data; 39 RON fixture files under game/tests/fixtures.
- R-038 remains High and open. R-039 and R-041–R-043 remain open. R-040 was corrected and its regression test passed on 2026-12-11. All phases remain unaccepted until their required validation evidence exists.

### Phase 7 implementation preparation

The approved Phase 7 specification and ADR-P037–ADR-P041 remain the design authority. The next implementation plan is docs/superpowers/plans/2026-12-11-phase-7-runtime-completion.md. It orders R-038–R-043 corrections before boss and Echo runtime work, preserves the existing crafting station, and requires deterministic first-clear/replay reward idempotency and explicit active-run persistence semantics.

**Review limitation:** No independent reviewer/subagent tool was available. This was an author self-review of repository contents, not independent approval.


### R-042 — Invalid-version fixture is not exercised by the content-check CLI test matrix

- **Severity:** Low — regression-fixture coverage.
- **Affected files:** game/tests/fixtures/invalid_version/zones/bad_version.ron; game/crates/arpg_content_check/src/main.rs:123–145.
- **Evidence:** The invalid_version fixture directory contains a zone with content_version 99, but fails_on_invalid_fixtures iterates the other invalid fixture directories and omits invalid_version. The arpg_content validation unit test constructs an in-memory bad-version record, so version rejection has some unit coverage, but this on-disk fixture is not exercised by the CLI fixture matrix.
- **Impact:** The fixture can become stale or stop exercising the filesystem loader/CLI path without the existing fixture test noticing.
- **Required correction:** Add invalid_version to the fails_on_invalid_fixtures directory list and assert the CLI rejects it. No production behavior change is required.
- **Status:** Open — test-matrix update pending.
- **Validation:** Static fixture/test-list comparison only; tests NOT RUN.


### R-043 — Boss definition validation does not enforce the minimum three distinct attacks

- **Severity:** Medium — boss content contract / encounter identity.
- **Affected file:** game/crates/arpg_domain/src/boss.rs:85–110.
- **Evidence:** BossDefinition::validate rejects an empty attack list and requires at least one attack assigned to each of the three phases, but it does not require at least three distinct BossAttackId values. A single attack definition assigned to PhaseOne, PhaseTwo, and PhaseThree passes the current structural checks.
- **Impact:** Authored boss content can pass domain/content validation while violating the approved Phase 7 requirement for at least three distinct readable attacks. A boss could repeat one pattern across all phases while appearing valid to the content checker.
- **Required correction:** Require at least three unique attack definitions, in addition to existing phase coverage and duplicate-ID checks. Keep phase-specific availability validation.
- **Required tests:** A boss with one attack shared across all phases must fail; two attacks must fail; three unique attacks with phase coverage must pass.
- **Status:** Open — source correction deferred pending TDD and Rust execution.
- **Validation:** Static inspection only; tests NOT RUN.


### Verification follow-up — 2026-12-11

- The PC Rust toolchain is now available; this supersedes earlier static-only validation notes where the toolchain was reported unavailable.
- Corrected and executed focused regressions. `cargo fmt --all -- --check` passed; `cargo test -p arpg_domain -p arpg_content -p arpg_content_check` passed with 108 tests and no failures.
- Additional compile-time defects discovered and corrected: campaign parameter delimiter, Rust 2024 `gen` identifiers, missing `ron` dependency, inventory reference handling, crafting arm result mismatch, replay borrow and reward-ledger validation, and content fixture initialization.
- R-040 is resolved. R-038 remains uncorrected pending a test-first implementation. R-039, R-041, R-042, and R-043 remain open.
- `cargo run -p arpg_content_check -- assets/data` passed against all authored production content. `cargo clippy -p arpg_domain -p arpg_content -p arpg_content_check --all-targets` exited 0 with warnings (primarily missing public API docs and two too-many-arguments findings).
- Full app build is blocked by missing `wayland-client` development files; install `libwayland-dev`, `libxkbcommon-dev`, and `libudev-dev` (ALSA is available). Full workspace tests and native/BRP runtime checks remain pending.


## Documentation and repository snapshot — 2026-12-11

**Latest inspected `main` HEAD:** `eee19ecd0b703bcc35d9da85f3d544f37e0bb6b8` (`fix: align Bevy app systems with 0.20 APIs`). The branch and local working tree were verified synchronized and clean after `git fetch --prune origin`.

This documentation pass reconciles the current toolchain and lockfiles, replaces third-party game comparisons with project-owned design descriptions, and updates the workbench metadata. It does not change gameplay source or close the findings below.

**Current open findings:**
- **R-038 (High):** player spawning is not gated on `GameCampaignCatalog::is_valid()`; invalid campaign content can still create a Player entity.
- **R-039 (Medium):** weighted loot/rarity/affix sampling truncates aggregate weights above `u32::MAX`.
- **R-041 (Medium):** crafting recipe validation can accept categories with too few distinct eligible affixes for both rarity upgrades.
- **R-042 (Low):** the invalid-version on-disk fixture is omitted from the content-check CLI fixture matrix.
- **R-043 (Medium):** boss validation does not require at least three distinct attack definitions.
- **R-040 is resolved:** the V4-to-V5 migration test expects supported schema 5; the focused regression passed.

**Verification boundary:** the last recorded passing checks before `eee19ec` are `cargo fmt --all -- --check`, 108 domain/content/content-check tests, production content validation, and Clippy exit code 0 with warnings. The Bevy 0.20 UI/API changes in `eee19ec` have not been compiled or tested. Full app compilation was previously blocked by missing `wayland-client` development files. Native launch, gameplay smoke tests, and a live BRP endpoint handshake remain unverified. No source findings are marked corrected by this documentation-only change.
