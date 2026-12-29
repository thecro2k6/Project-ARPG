# Project Status

**As of:** 2026-12-29

**Current milestone:** M8 — Campaign and world progression (**In progress**). M0 bootstrap, M1 playable migration benchmark and M2 domain/content/persistence foundation are **Accepted**.

> **Migration status notice:** The remainder of this file contains historical Rust/Bevy implementation and verification notes, primarily from 2026-12-11. Those notes describe the former runtime and must not be interpreted as current Godot implementation status. The approved target is Godot 4.7.2 Standard + statically typed GDScript 2.0. M0, M1 and M2 are accepted within their documented scopes; M3–M8 navigation and gameplay implementation are underway; native acceptance remains pending.

## M3–M8 implementation update — 2026-12-29

- Added `NavGrid2D`: deterministic 0.5 m row-major grid, integer-cost A*, stable heap tie-breaking, circular/AABB obstacle inflation, connected components, no corner cutting, bounded nearest-walkable click clamping, supercover LOS sampling and path string-pulling.
- Added `PlanarMovementState`: cursor destination resolution, held same-cell retarget throttling, route preservation for invalid samples, scalar forward speed, immediate opposing-momentum cancellation, bounded delta, waypoint budget traversal, safe segment checks, braking and arrival.
- Added authored `ZoneNavigationDefinitionResource` and `zone.benchmark_meadow` resources with 32 m × 32 m zone bounds, player clearance, 0.5 m grid and static tree/waygate obstacle footprints. Runtime-generated benchmark rocks are included in the navigation bake.
- M1 scene now uses left-click move / hold-to-retarget / release-to-continue, amber destination marker, and exponentially smoothed camera follow clamped to the zone edge margin.
- M4 adds validated combat health, explicit target selection, hit-volume geometry, enemy lifecycle/leash/telegraphs and death presentation.
- M5 adds Basic Strike, Heavy Strike, Area Burst and grid-safe Evade with explicit action phases, cooldowns, movement policies and cancellation rules.
- M6 adds six authored item definitions, five modifiers, two loot tables, stable item instances, transactional inventory/equipment, deterministic weighted loot, pickup approach/collection and typed item save projection. M6 tests pass 102 assertions, 0 failures.
- M7 adds seven authored passive nodes, XP/level progression, idempotent enemy XP, attribute allocation/refunds, passive allocation/refunds/respec, derived stats and typed progression persistence. M7 tests pass 59 assertions, 0 failures.
- M8 adds the three-zone Eldersong campaign, validated per-zone navigation and transitions, objective DAG, encounter spawn IDs and sequential waves, checkpoint/location state, idempotent rewards, death recovery and typed campaign persistence. `GameSaveProjection` now captures/restores inventory, equipment, progression, campaign, player health and world position; F5 saves and F9 loads the quick slot, R respawns. M8 campaign tests pass 76 assertions, save/runtime tests pass 23 assertions, and integrated M1–M8 scene smoke passes 0 failures.
- Verification: M2 224, M3 56, M4 56, M5 66, M6 102, M7 59, M8 campaign 76 and M8 save/runtime 23 assertions; all 0 failures. Integrated M1–M8 scene smoke: 0 failures. Native interaction and user acceptance remain pending.

## Current project direction

- Engine/language: Godot 4.7.2 Standard + GDScript 2.0; Godot .NET/C# is not the target.
- Art direction: warm fantasy, stylized hand-painted 3D, fixed-angle isometric presentation.
- Migration state: M0 bootstrap, M1 playable migration benchmark and M2 domain/content/persistence foundation are accepted. M3 is in progress: deterministic 2D grid A*, obstacle inflation, connected-component reachability, click clamping, path smoothing, scalar-speed click-to-move, held retarget throttling, authored benchmark-zone bounds/obstacles and camera edge-clamped follow are implemented. M3 navigation tests pass 56 assertions, 0 failures; native mouse interaction and user acceptance remain pending. M4 is in progress: validated health/damage, explicit stable-ID target selection, planar circle/sector/capsule targeting, committed enemy telegraph lifecycle, leash/return behavior and benchmark scene combat integration are implemented. M4 combat tests pass 56 assertions, 0 failures; integrated scene smoke verifies target selection does not auto-attack, committed melee/area damage, lethal death transition and death presentation. M5 adds four validated baseline skills, action phases, per-phase movement policies, interruption matrix, independent cooldowns and grid-safe Evade; M5 tests pass 66 assertions, 0 failures. M6–M8 are detailed in the implementation update above. Native mouse/keyboard timings, inventory/equipment, progression panels, three-zone traversal, checkpoint recovery and save/load behavior remain pending. M2's combined domain/persistence runner continues to pass 224 assertions, 0 failures. M2 includes stable-ID/catalog validation, Rust-compatible deterministic RNG, typed gameplay save DTOs and a versioned Godot JSON save foundation; Rust RON import is explicitly out of scope. `GameSaveProjection` now covers migrated inventory/equipment/progression/campaign/player state; M9 boss/crafting/replay projection and export/platform persistence verification remain outstanding.
- Legacy Rust/Bevy implementation under /game: retained as a reference during migration; no longer the primary implementation target.
- Root React/TypeScript/Three.js workbench: remains separate; its long-term disposition is undecided.
- Asset production: Blender + GLB/glTF and ComfyUI-assisted work where useful; AssetGen remains an independent engine-neutral tool, not a game runtime dependency. No paid asset service is assumed.
- Hardware constraint: GTX 970 4 GB VRAM / 16 GB system RAM; 1080p/60 FPS is a provisional target requiring measurement.
- Existing gameplay phase specifications remain migration requirements, but engine-specific Rust/Bevy instructions must be translated before use.

## Immediate next steps

1. Complete M3–M8 native GTX 970 playtests: click movement/retarget/obstacles/camera, target selection, enemy telegraphs, action timing/cancellation, Evade, inventory UI, equipment swaps, loot pickup, full-inventory behavior, progression panels, passive allocation, three-zone transitions, checkpoint respawn and F5/F9 save/load. Resolve findings and record acceptance.
2. Complete M8 native acceptance and export-target persistence verification.
3. Begin M9 boss, crafting and replay ports using the accepted M2 typed save foundation and current `GameSaveProjection`.
4. Keep the root workbench separate; defer sustained GTX 970 profiling, renderer selection and production-art refinement to later gates.

# Project Status

**As of:** 2026-12-11 (commit `eee19ecd0b703bcc35d9da85f3d544f37e0bb6b8`)
**Current milestone:** Phase 7 — Bosses, Crafting, and Replay (**In progress**; domain/content/save foundations and station-gated crafting are present, but boss and Echo replay runtime integration remain incomplete. Phases 0–7 remain unaccepted pending their required source corrections and executed validation evidence).

## Current snapshot (2026-12-11)

- Local `main` and `origin/main` are synchronized at `eee19ecd0b703bcc35d9da85f3d544f37e0bb6b8`; the working tree was clean after fetch.
- Rust toolchain: `1.100.1` from `game/rust-toolchain.toml`; minimum supported Rust version: `1.97.1` from `game/Cargo.toml`. Bevy is pinned to `=0.20.1`. `game/Cargo.lock` is committed and generated by Cargo.
- Workbench: Bun `1.4.5` with committed `bun.lock`; `/game` remains the authoritative runtime and `src/data/` remains a frozen bootstrap snapshot.
- Last recorded Rust verification before commit `eee19ec`: `cargo fmt --all -- --check` PASS; 108 domain/content/content-check tests PASS; production content validation PASS; Clippy exited 0 with warnings. The latest Bevy UI/API migration changes in `eee19ec` have not been compiled or tested.
- Full Bevy app compilation was previously blocked by missing `wayland-client` development files. ALSA development support has since been installed; recheck Wayland/XKB/udev prerequisites before the next full build.
- Native game launch, gameplay smoke tests, and a BRP handshake against a running game remain NOT VERIFIED. Claude/Hermes MCP process discovery is configured, but does not prove a live game endpoint.
- Open source findings: R-038 (High), R-039 (Medium), R-041 (Medium), R-042 (Low), and R-043 (Medium). R-040 is corrected; its focused regression passed.
- Phase 7 remains In Progress. The Wayfarer's Anvil crafting source integration exists; Obsidian Warden runtime, first-clear integration, Echo altar/replay runtime, and active-run reconstruction remain incomplete. No phase is accepted.

## Confirmed

- Root workbench TypeScript lint (`tsc --noEmit`) and production build were verified passing on 2026-12-10 (then invoked through npm). The supported current workflow is Bun `1.4.5` using the committed `bun.lock`.
- Rust workspace under `/game` contains four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone/skill/enemy/modifier/item/loot-table/passive/campaign/objective/boss/recipe assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.100.1`; `game/Cargo.toml` retains MSRV `1.97.1` (Bevy `0.20.1`, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` UI and ECS APIs used (`Button`, `Node`, `Interaction`, `Text::new`, `TextFont`, `TextColor`, `BackgroundColor`, `BorderColor::all`, `Display::Flex`/`None`, `WindowResolution::new`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`, `SystemSet`/`configure_sets`, `ButtonInput`, `Capsule3d`, `ChildOf`, `TransformPlugin`, `TimeUpdateStrategy::ManualDuration`, `EntityCommands::despawn`, `SystemParam`) were cross-checked against Bevy `0.20.1` sources/docs.
- Phase 0–4 source foundations remain intact under `/game` (including Phase 3 explicit, skill-led action combat & Evade rules, R-019 rarity/affix checks, R-020 `ItemCatalog::validate_instance` catalog-backed integrity, and R-021 atomic staged `write_save_atomically`).
- Phase 5 Character Progression vertical slice (`docs/phase-5/PHASE_5_SPEC.md`, `ADR-P023` through `ADR-P027`) implemented in `/game` source (source-level, unexecuted):
  - Expanded `arpg_domain` (zero Bevy dependencies) with Phase 5 modules:
    - `ids`: `PassiveNodeId` (`passive.*`) added alongside item/combat/zone IDs.
    - `attributes`: `AttributeId::{Might, Vitality, Agility}`, `Attributes` (`BASE_ATTRIBUTE_VALUE = 5`, `MAX_ATTRIBUTE_VALUE = 50`), and deterministic `ProgressionStatModifiers` (`Might`: `+1.5` flat strike + `+3%` strike damage; `Vitality`: `+8.0` max HP; `Agility`: `+2%` action speed + `+1.5%` move speed per allocated point).
    - `passives`: `PassiveNodeDefinition`, `PassiveCatalog` (DFS cycle rejection, missing-prerequisite rejection, single weakly connected-component validation), `dependents_of`, `aggregate_modifiers`, and `baseline_phase5()` (`7`-node connected DAG).
    - `progression`: `CharacterProgression` (`MAX_CHARACTER_LEVEL = 10`, `xp_required_for_next_level(level) = 100 * level`, `+2` attribute points & `+1` passive point per level), atomic multi-level `award_xp` with Level-10 `xp = 0` cap clamp, `allocate_attribute` / `refund_attribute`, prerequisite-enforced `allocate_passive` / leaf-only `refund_passive`, `respec_all`, and `from_parts_validated` point-conservation validation.
    - `combat`: required `EnemyCombatConfig.xp_reward` (`1..=100_000`; `Ashen Stalker = 60 XP`, `Ashen Mauler = 110 XP`).
    - `stats`: `aggregate_character_stats_with_progression(base, progression, external, equipment, catalog)` combining Base + Attributes + Passives + External + Equipment cleanly (and keeping 0-damage Evade at `0.0`).
    - `save`: `SAVE_SCHEMA_VERSION = 3` (`SaveFileV3`, `SavedProgression`, persistent `paid_enemy_xp` ledger), explicit V1→V2→V3 and V2→V3 migrations, `parse_and_migrate_save_ron`, `to_save_file_v3`, and atomic `restore_from_save_ron` validating progression against `PassiveCatalog` alongside catalog items/affixes, bounded health (against effective max HP), and walkable `NavGrid2d` coordinates.
  - Extended `arpg_content` (`EnemyContentDefinition.xp_reward`, `PassiveNodeContentDefinition`, `passives/*.ron` directory loading & `PassiveCatalog` DAG validation) and `arpg_content_check` (reports `passives` count, verifies `assets/data` has `7` passives, and tests `tests/fixtures/invalid_passive`).
  - Authored Phase 5 RON assets under `game/assets/data/passives/*.ron` (`7` connected nodes: `battle_origin`, `heavy_impact`, `keen_edge`, `iron_constitution`, `unyielding_frame`, `fleet_footwork`, `combat_tempo`), updated `game/assets/data/enemies/{ashen_stalker,ashen_mauler}.ron`, and added/updated `tests/fixtures/{valid,invalid_enemy,invalid_passive}`.
  - Extended `arpg_app` (`ProgressionPlugin` + `items.rs`, `input.rs`, `inventory_ui.rs`, `player.rs`, `app.rs`) with `GamePassiveCatalog` (explicit `load_error` without silent fallback for invalid authored passive files), `PlayerProgression`, `EnemyXpAwarded` + `PaidEnemyXpLedger` (stable `EnemySpawnId` reward idempotency across restart/load; previously paid spawns are omitted before encounter spawn), `PlayerLevelUpMessage`, `ProgressionCommandRequest`, interactive `[P]` Character Progression UI + `Char [P]` HUD readout (`UiInputCapture` pointer/modal capture blocking world actions), live stat/combat/movement/max-HP updates without free HP heals; save-time stat/health reconciliation before snapshots, and `SaveFileV3` / `SaveFileV1`+`SaveFileV2`-migrating `[F5]`/`[F9]` persistence.
  - Historical Phase 5 snapshot: **139** source-level tests (`75` in `arpg_domain`, `9` in `arpg_content`, `2` in `arpg_content_check`, `53` in `arpg_app`). This is not the current tree count.

## Decisions & persistence direction

- `ADR-P023`–`ADR-P026` define Phase 5 XP/leveling (`1..=10`), core attributes (`Might`, `Vitality`, `Agility`), connected RON passive DAG rules, unified stat aggregation, and interactive `[P]` UI contracts.
- `ADR-P027` defines the historical schema-2 progression snapshot. `ADR-P028` bumps `SAVE_SCHEMA_VERSION` to `3` (`SaveFileV3`) with persistent paid enemy spawn identities, startup restoration before encounter spawning, and explicit V1/V2 migration defaults.

## Developer environment and latest verification (2026-12-11)

- Rust stable toolchain `1.100.1` is installed and active; the workspace MSRV remains `1.97.1`. Cargo generated `game/Cargo.lock` during the first check; it was not hand-authored.
- Bevy Engine `0.20.1`, `bevy_brp_extras` `0.24.0`, and `bevy_brp_mcp` `0.24.0` are version-pinned. The MCP executable is installed at `~/.cargo/bin/bevy_brp_mcp`.
- Claude CLI reports both Bevy BRP MCP and Blender MCP connected. Hermes reports BRP enabled; `hermes mcp test brp` connected and discovered 52 tools. This confirms MCP process/tool discovery, not a running game connection.
- `cargo fmt --all -- --check`: **PASS**.
- `cargo test -p arpg_domain -p arpg_content -p arpg_content_check`: **PASS** — 96 domain + 10 content + 2 content-check tests (108 total).
- Full `cargo check --workspace --features arpg_app/dev-brp`: **BLOCKED** by missing `wayland-client` system library; install `libwayland-dev`, `libxkbcommon-dev`, and `libudev-dev` (ALSA is now available) and rerun.
- `cargo test --workspace`: **NOT RUN**; app dependency compilation must complete first.
- `cargo clippy -p arpg_domain -p arpg_content -p arpg_content_check --all-targets`: **PASS with warnings** (161 warnings, predominantly missing public API documentation; two `too_many_arguments` warnings remain).
- Native Bevy launch, BRP endpoint handshake against the game, live ECS inspection/screenshot, and Phase 0–7 manual smoke tests: **NOT VERIFIED**.

## Audit findings carried forward

- Static hygiene audit executed across all `39` Rust source files and `48` RON files on 2026-12-10 (`unsafe` = 0, `.unwrap()` = 0, `.expect()` = 0, `arpg_domain` Bevy code refs = 0, RON delimiter/cross-ref audit clean, missing `pub` item/field/enum docs = 0). Static checks do not substitute for `rustc`/`cargo` compilation, tests, Clippy, or native gameplay testing.
- Residual limitations (`R-001`–`R-008`, `R-010`, `R-018`), Phase 5 findings (`R-022`–`R-031`), Phase 6 findings (`R-032`–`R-033`, `R-038`), and Phase 7 findings (`R-034`–`R-037`, `R-039`, `R-041`–`R-043`) remain documented in [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md). R-040's stale schema expectation was corrected and its regression test passed on 2026-12-11.

## Current next milestone

Next engineering work: resolve R-038, R-039, R-041, R-042, and R-043 using test-first corrections; verify remaining Linux build prerequisites; run formatting, full workspace check/tests/Clippy, content validation (`assets/data` + test fixtures), and native smoke tests against `/game`. Fix any compiler, lint, or runtime issues exposed, then update each phase acceptance status only when its own executed evidence is recorded.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.



## Phase 6 — Zones and Campaign Loop (partial corrections applied; R-038 open; validation pending)

Google AI Studio's Phase 6 implementation base was commit `7c167b6c790f08f935010b3aa38022f64a54344f`. The independent static correction pass found and corrected incomplete campaign content and two persistence/runtime defects.

### Corrections applied
- Populated the previously zero-byte authored campaign manifest, all four objective definitions, and all three zone layouts. The Ashen Courtyard, Forgotten Ruins, and Obsidian Sanctum now have concrete RON layout, topology, and encounter data.
- Repaired the valid content-check fixture's zone, campaign, and objective files; replaced zero-byte negative campaign/objective/transition fixtures with structural missing-zone, cyclic-objective, and blocked-arrival cases.
- Added `GameCampaignCatalog::is_valid()`. Missing required content now produces a load error rather than reporting success with a baseline fallback.
- Gated initial world setup, enemy spawning, campaign encounter/location tracking, interactions, pending zone reloads, and save/load operations on validated authored campaign content. **A cross-phase audit found that `spawn_player` itself is not gated** and can still create the player when the catalog is invalid; see R-038. The built-in baseline catalog is an inert resource-construction placeholder only.
- Added pure-domain paid-spawn reconciliation and regression test definitions for partial/full paid encounters, objective completion, and idempotent repeat processing. Campaign tracking invokes this after the XP award system so a save/load boundary cannot leave a fully defeated encounter incomplete.
- Adopted ADR-P035: unclaimed ground drops are transient and forfeited on zone departure, save load, or cross-zone checkpoint recovery. Player-facing status messages warn when this occurs. Collected inventory items remain persistent.
- Added ADR-P036 for encounter reconciliation and updated the Phase 6 specification.

### Current assessment
These source corrections address most fail-closed campaign paths and the save-boundary encounter-completion edge case, but they do **not** fully close R-032: `PlayerPlugin::spawn_player` is registered independently and does not inspect `GameCampaignCatalog::is_valid()`. Invalid/missing authored campaign content can therefore still create a player entity, even though world setup and normal input are disabled. The formerly empty campaign assets are now populated. Unclaimed world drops are intentionally transient and are forfeited on zone departure, save load, and cross-zone checkpoint recovery; player-facing notices are authored for these boundaries. This is an explicit design trade-off, not a persistence guarantee. Phase 6 remains **In progress**, not accepted.

### Validation status (latest focused run, 2026-12-11)
- Cargo generated `game/Cargo.lock` during workspace dependency resolution; no manual lockfile was authored.
- `cargo fmt --all -- --check`: **PASS**.
- `cargo test -p arpg_domain -p arpg_content -p arpg_content_check`: **PASS** (108 tests).
- `cargo run -p arpg_content_check -- assets/data`: **PASS** (all authored production records).
- `cargo clippy -p arpg_domain -p arpg_content -p arpg_content_check --all-targets`: **PASS with warnings** (mostly missing public API documentation).
- Full workspace check/tests: **BLOCKED / NOT RUN** because `wayland-client` development headers are missing; install the Linux packages recorded in `docs/AI_WORKFLOW.md`.
- Native three-zone transitions, partial encounter clear/revisit, checkpoint recovery, save/restart/load, and loot-forfeiture feedback: **NOT VERIFIED**.

### Remaining risks
- Authored production RON deserialization and cross-references passed `arpg_content_check`; the invalid-version fixture matrix omission remains tracked as R-042.
- **R-038 (High):** `game/crates/arpg_app/src/plugins/player.rs::spawn_player` has no `GameCampaignCatalog` parameter or validity guard. Invalid campaign content can therefore still spawn the player. A regression test and fail-closed guard are required; the test-first correction is pending because the full app test target cannot yet compile without Wayland/XKB/udev development headers.
- Other fail-closed guards are source-level only; verify all gameplay/input systems remain inert when authored campaign loading fails.
- Verify reconciliation ordering relative to XP award, save/load restoration, and encounter spawning on a Rust-enabled PC.
- Verify native geometry, obstacle/navigation parity, reachable interactables, UI warnings, and cross-zone recovery.
- Legacy V1/V2/V3 migration behavior still requires executed regression tests against the actual authored campaign catalog.

### Current next milestone
First add and run the R-038 regression test (confirm RED), apply the spawn guard, and confirm GREEN. Then run formatting, workspace check/tests/Clippy, and `cargo run -p arpg_content_check -- assets/data`; launch the native app and execute Phase 0–7 scenarios, including campaign fail-closed startup, Phase 6 transitions/encounters/loot/checkpoints/save-restart, and Phase 7 crafting/boss/replay. Do not mark any phase accepted without its recorded evidence.


## Phase 7 — Bosses, Crafting, and Replay (In Progress)

**Specification:** [Phase 7](phase-7/PHASE_7_SPEC.md).  
**Design decisions:** ADR-P037 through ADR-P041.  
**Implementation base:** Current source changes are direct commits to main after Phase 6 HEAD.

### Source foundations implemented
- Added strongly typed BossId, BossAttackId, RecipeId, and non-zero monotonic ReplayRunId.
- Added pure-domain boss definitions and runtime state in arpg_domain::boss:
  - Three health-threshold phases with deferred excess damage so a single hit cannot skip transition intervals.
  - Authored per-phase attack availability, committed telegraph origin/facing/shape, deterministic attack sequence, one-shot resolution, cooldowns, and validation.
  - Domain tests for sequential thresholds, immutable committed attack geometry, one-shot resolution, cooldown, and invalid configuration.
- Added pure-domain deterministic crafting in arpg_domain::crafting:
  - Normal→Magic and Magic→Rare tempering recipe model.
  - Catalog/category-filtered weighted affix selection from deterministic sequence + item identity.
  - Atomic inventory/equipment staging, stable ItemInstanceId preservation, material consumption, and output validation.
  - Domain tests for successful tempering and failure atomicity.
- Added inventory/equipment primitives for exact material quantity consumption and stable-instance replacement, with explicit inventory errors.
- Added pure-domain Echo replay lifecycle in arpg_domain::replay:
  - Catalog-validated supply entry material, atomic consumption + monotonic run allocation.
  - Deterministic run seed, active/completed/failed/abandoned states, persisted reward ledger, and idempotent completion.
  - Domain tests for entry transaction, failed entry rollback, completion, reward idempotency, and RON state round-trip.
- Added Phase 7 RON schemas for boss and crafting recipe definitions, loader support, domain validation, positive/negative fixtures, and content-checker reporting.
- Authored The Obsidian Warden boss definition, Temper Equipment recipe, and dedicated Obsidian Echo loot table.
- Extended GameItemCatalog with authored boss/recipe catalogs and a Phase 7 load-error gate; no built-in boss/recipe fallback is playable.
- Added SaveFileV5 with crafting sequence and replay state; implemented V1–V4 migration to V5 and restore-time replay invariant validation.
- Added runtime crafting request processing with deterministic sequence advancement and atomic domain mutation. The Wayfarer's Anvil, [C] interaction, selected-item temper control, and authoritative station/objective/proximity checks are now implemented in source.

### Not implemented yet
- Obsidian Warden runtime entity, phase AI, telegraph rendering, health/phase HUD, and first-clear campaign integration.
- Echo Altar runtime interaction, replay boss spawning, reward loot table integration, and replay failure/death/zone lifecycle.
- Active replay reconstruction is not implemented. Save/load is explicitly blocked while a replay is active, and loading a V5 snapshot containing an active run is rejected until boss reconstruction is implemented. SaveFileV5 DTO/migrations and base runtime resources are present.
- Full positive/negative content fixtures and end-to-end tests.

### Validation status (latest focused run, 2026-12-11)
- `cargo fmt --all -- --check`: **PASS**.
- Domain/content/content-check tests: **108 PASS**.
- Production content checker: **PASS**.
- Clippy on domain/content/content-check: **PASS with warnings**, primarily missing public API docs and two argument-count warnings.
- Full Bevy workspace compile/tests remain blocked by missing Wayland/XKB/udev development headers; the native app has not yet been built or launched.
- Native boss combat, crafting UI, Echo replay, save/restart, and loot/reward tests: **NOT VERIFIED**.

### Phase 7 assessment
Phase 7 is **In Progress**. The pure-domain foundations and station-gated crafting interaction are present, but the game does not yet expose the Obsidian Warden boss encounter or Echo replay challenge in the Bevy runtime. Active replay reconstruction is also absent; save/load is blocked during active runs and active-run snapshots are rejected. Phase 6 remains In Progress and unaccepted. R-038 is a newly confirmed Phase 6 fail-closed startup gap that also affects the Phase 7 startup path.


### Phase 7 correction — transactional Echo reward completion (2026-12-10)

- Added ReplayState::complete_run_transactionally so replay completion and reward entitlement are not committed if reward preparation fails.
- The method validates the active run identity, prepares a staged reward value, completes a cloned replay state, and only then commits the state and returns the staged reward for caller-side commit.
- Added regression test definitions for failed reward preparation (state and entitlement unchanged) and successful completion with staged reward output.
- The eventual Bevy Echo integration must stage all item IDs, inventory mutations, and world-drop data before committing the returned reward. The legacy complete_run API must not be used for fallible loot generation.
- Commit: 2578aeb953459107fa14977fac7fa87c6a2b638f.
- Rust formatting, compilation, and tests remain **NOT RUN**.


### Phase 7 correction — replay transaction and save-history validation (2026-12-10)

- Made the raw replay completion state transition private so app code cannot bypass the transactional reward-preparation API.
- Strengthened ReplayState validation: active/last run must be the immediately preceding allocated identity; an empty history must retain next_run_id = 1; and previously rewarded IDs must precede the last resolved run.
- Added malformed-history regression test source.
- Commits: 39a0426e36caddad58313a9bad51edfc193dab89; f3cb4acd7b5886a601c6e599cd12c27c957638ae.
- All validation remains **NOT RUN**.


### Phase 7 runtime correction — crafting station gate and UI (2026-12-10)

- Authored the Wayfarer's Anvil at `loc.crafting_anvil` in the Ashen Courtyard using the existing validated location-trigger schema.
- Added [C] station interaction and a Temper Selected control to the inventory/equipment interface.
- Crafting target is resolved from the currently selected inventory/equipment slot and carries the stable ItemInstanceId.
- The Bevy crafting processor now independently rejects requests unless the player is alive, the authored campaign is valid, the courtyard is active, `obj.clear_courtyard` is complete, and the player is inside the station's authored interaction radius.
- R-035 is corrected in source; no runtime verification is claimed.
- Commits: `170f61e`, `cfda079`, `08a5481`.
- Validation remains **NOT RUN**.


## Cross-phase audit execution — 2026-12-10

- Reviewed the authoritative `/game` runtime and the Phase 1–7 specifications against their current plugin registration, gameplay schedule, content validation, save DTOs/migrations, and documented acceptance criteria.
- Phase 1 movement remains click-directed with the existing deterministic navigation domain and ordered Bevy integration; Phase 2's auto-repeat harness remains superseded by Phase 3's explicit action model. Phase 3 retains explicit player-issued actions, independent movement/action policies, telegraph resolution, and evade-before-enemy-resolution ordering. No new source correction was applied to these phases during this pass because Cargo tests could not be executed.
- Phase 4 item/inventory/equipment and atomic save-write foundations, Phase 5 progression/passive/XP-ledger foundations, and Phase 6 campaign/encounter persistence were reviewed at source level. Existing findings and validation debt remain applicable; this pass does not claim those systems compile or pass tests.
- Phase 6 R-032 is **not fully resolved**: most campaign entry points check `GameCampaignCatalog::is_valid()`, but `spawn_player` does not. See R-038. R-033's transient-drop forfeiture policy is intentional: unclaimed drops are not serialized and are forfeited on zone departure, save load, or cross-zone checkpoint recovery. Player-facing warning strings are present in the relevant interaction/save paths; native presentation is not verified.
- Phase 7 boss/crafting/replay domain and content foundations, SaveFileV5/migrations, and station-gated crafting UI are present. Boss encounter runtime, first-clear reward integration, Echo Altar/run runtime, replay reward integration, and active-run reconstruction remain incomplete.
- **Historical source-correction note:** at the time of that earlier review, the execution environment did not expose `cargo` or `rustc`. The Rust toolchain is now installed; the R-038 correction remains open and must still follow the approved test-first regression process.
- **Validation:** `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, and native Bevy smoke tests remain **NOT RUN / NOT VERIFIED**. The historical 139-test count above is a Phase 5 source snapshot, not a current Phase 1–7 test inventory.


## Current static inventory and audit extension — 2026-12-11

- Historical inspected main at that milestone: f7860d8fb496dd4f03b24b5f1928570784be3cb6.
- Current repository tree: **44 Rust source files**, **37 authored production RON files** under game/assets/data, and **39 RON test fixtures** under game/tests/fixtures.
- Current source contains **166 test definitions**: arpg_domain 96, arpg_app 58, arpg_content 10, and arpg_content_check 2. These are counted from source and are **not executed test results**.
- Additional static findings recorded as R-039 through R-043 in AUDIT_FINDINGS.md:
  - R-039: loot-table, rarity, and affix weighted sampling caps a potentially larger u64 total to u32::MAX, making portions of otherwise valid weighted pools unreachable.
  - R-040: one save migration regression test still expects supported schema 4 although V5 migration reports supported schema 5.
  - R-041: crafting recipe validation accepts categories with only one eligible affix even though Magic-to-Rare requires a second distinct affix.
  - R-042: the invalid-version RON fixture exists but is omitted from the CLI invalid-fixture test matrix.
  - R-043: boss definition validation permits fewer than the three distinct attacks required by the Phase 7 specification.
- No production Rust source was changed during this static pass. The source findings require regression tests and a Rust-enabled TDD cycle before correction.
- Phase 7 implementation preparation is recorded in docs/superpowers/plans/2026-12-11-phase-7-runtime-completion.md. The plan is not an implementation or acceptance claim.


## Rust toolchain bring-up and focused regression correction — 2026-12-11

- Installed/activated the repository-pinned Rust `1.100.1` toolchain on the development PC (workspace MSRV `1.97.1`).
- Generated `game/Cargo.lock` through Cargo as part of the workspace check.
- The first Rust parse exposed an unclosed `CampaignTrackerParams` declaration and Rust 2024 reserved `gen` identifiers; both were corrected.
- Fixed domain compile errors: added the `ron` dependency, corrected `PlanarPoint` default construction, crafting match-arm return values, inventory borrowing, and replay validation borrowing.
- Fixed content test fixtures missing newly added `bosses`/`recipes` fields and an enemy validation moved-value error.
- Executed and corrected seven failing domain regressions, including replay reward-history validation, progression XP expectation, affix test values, save V5 supported-schema expectation, and rounded-corner navigation fixture alignment.
- Latest focused test result: **108 passed, 0 failed** across `arpg_domain`, `arpg_content`, and `arpg_content_check`; `cargo fmt --all -- --check` passed.
- The full Bevy app build remains blocked until Wayland, XKBCommon, and udev development headers are installed. R-038 and R-039/R-041–R-043 remain open; no phase is accepted by this verification.
