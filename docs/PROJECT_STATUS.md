# Project Status

**As of:** 2026-12-10  
**Current milestone:** Phase 6 — Zones and Campaign Loop implemented substantially in `/game` source (**In progress**, static audit and Rust/native validation outstanding; Phase 0–5 acceptance validation remains pending).

## Confirmed

- Root workbench checks (`npm run lint` / `tsc --noEmit` and `npm run build`) were verified passing earlier on 2026-12-10; root `/src` and `package.json` were untouched during Phase 4 and Phase 5 work.
- Rust workspace under `/game` contains four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone/skill/enemy/modifier/item/loot-table/passive assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.97.1` (Bevy `0.20.1` documented MSRV, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` UI and ECS APIs used (`Button`, `Node`, `Interaction`, `Text::new`, `TextFont`, `TextColor`, `BackgroundColor`, `BorderColor::all`, `Display::Flex`/`None`, `WindowResolution::new`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`, `SystemSet`/`configure_sets`, `ButtonInput`, `Capsule3d`, `ChildOf`, `TransformPlugin`, `TimeUpdateStrategy::ManualDuration`, `EntityCommands::despawn`, `SystemParam`) were cross-checked against Bevy `0.20.1` sources/docs.
- Phase 0–4 source foundations remain intact under `/game` (including Phase 3 PoE2-inspired action combat & Evade rules, R-019 rarity/affix checks, R-020 `ItemCatalog::validate_instance` catalog-backed integrity, and R-021 atomic staged `write_save_atomically`).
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
  - Total source-level tests across `/game`: **139** (`75` in `arpg_domain`, `9` in `arpg_content`, `2` in `arpg_content_check`, `53` in `arpg_app` including `36` in `app.rs`, `1` in `progression.rs`, `1` in `items.rs`, and `15` module tests). All Rust tests are **source-level only and unexecuted**.

## Decisions & persistence direction

- `ADR-P023`–`ADR-P026` define Phase 5 XP/leveling (`1..=10`), core attributes (`Might`, `Vitality`, `Agility`), connected RON passive DAG rules, unified stat aggregation, and interactive `[P]` UI contracts.
- `ADR-P027` defines the historical schema-2 progression snapshot. `ADR-P028` bumps `SAVE_SCHEMA_VERSION` to `3` (`SaveFileV3`) with persistent paid enemy spawn identities, startup restoration before encounter spawning, and explicit V1/V2 migration defaults.

## Not yet verified (Environment blocked — no `cargo`/`rustc` in container)

- `game/Cargo.lock` has **not** been generated yet (`cargo generate-lockfile` not run).
- `cargo fmt --all --check` — **NOT RUN**
- `cargo check --workspace` — **NOT RUN**
- `cargo test --workspace` — **NOT RUN**
- `cargo clippy --workspace --all-targets` — **NOT RUN**
- `cargo run -p arpg_content_check -- assets/data` — **NOT RUN**
- Native Bevy application launch and Phase 0 / Phase 1 / Phase 2 / Phase 3 / Phase 4 / Phase 5 manual smoke tests (`cargo run -p arpg_app`) — **NOT VERIFIED**

## Audit findings carried forward

- Static hygiene audit executed across all `39` Rust source files and `48` RON files on 2026-12-10 (`unsafe` = 0, `.unwrap()` = 0, `.expect()` = 0, `arpg_domain` Bevy code refs = 0, RON delimiter/cross-ref audit clean, missing `pub` item/field/enum docs = 0). Static checks do not substitute for `rustc`/`cargo` compilation, tests, Clippy, or native gameplay testing.
- Residual limitations (`R-001`–`R-008`, `R-010`, `R-018`) and Phase 5 audit findings (`R-022`–`R-031`) remain documented in [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md).

## Current next milestone

When a Rust-enabled PC is available, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, content validation (`assets/data` + test fixtures), and the native smoke test against `/game`; fix any compiler, lint, or runtime feel issues exposed, then update Phase 0 through Phase 5 acceptance statuses with executed evidence.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.



## Phase 6 — Zones and Campaign Loop (source corrections applied; validation pending)

Google AI Studio's Phase 6 implementation base was commit `7c167b6c790f08f935010b3aa38022f64a54344f`. The independent static correction pass found and corrected incomplete campaign content and two persistence/runtime defects.

### Corrections applied
- Populated the previously zero-byte authored campaign manifest, all four objective definitions, and all three zone layouts. The Ashen Courtyard, Forgotten Ruins, and Obsidian Sanctum now have concrete RON layout, topology, and encounter data.
- Repaired the valid content-check fixture's zone, campaign, and objective files; replaced zero-byte negative campaign/objective/transition fixtures with structural missing-zone, cyclic-objective, and blocked-arrival cases.
- Added `GameCampaignCatalog::is_valid()`. Missing required content now produces a load error rather than reporting success with a baseline fallback.
- Gated initial world setup, enemy spawning, campaign encounter/location tracking, interactions, pending zone reloads, and save/load operations on validated authored campaign content. The built-in baseline catalog is an inert resource-construction placeholder only.
- Added pure-domain paid-spawn reconciliation and regression test definitions for partial/full paid encounters, objective completion, and idempotent repeat processing. Campaign tracking invokes this after the XP award system so a save/load boundary cannot leave a fully defeated encounter incomplete.
- Adopted ADR-P035: unclaimed ground drops are transient and forfeited on zone departure, save load, or cross-zone checkpoint recovery. Player-facing status messages warn when this occurs. Collected inventory items remain persistent.
- Added ADR-P036 for encounter reconciliation and updated the Phase 6 specification.

### Current assessment
These source corrections address the fail-open campaign fallback and the save-boundary encounter-completion edge case. The formerly empty campaign assets are now populated. Unclaimed world drops are intentionally not persisted; this is an explicit design trade-off, not a claim that loot survives zone/application reloads. Phase 6 remains **In progress**, not accepted.

### Validation status
- `cargo generate-lockfile`: **NOT RUN**
- `cargo fmt --all --check`: **NOT RUN**
- `cargo check --workspace`: **NOT RUN**
- `cargo test --workspace`: **NOT RUN**
- `cargo clippy --workspace --all-targets`: **NOT RUN**
- `cargo run -p arpg_content_check -- assets/data`: **NOT RUN**
- Content-check positive/negative fixtures: **NOT EXECUTED**
- Native three-zone transitions, partial encounter clear/revisit, checkpoint recovery, save/restart/load, and loot-forfeiture feedback: **NOT VERIFIED**

### Remaining risks
- RON deserialization and all cross-references need execution through the content checker; Cargo is unavailable in this environment.
- Fail-closed guards are source-level only; verify all gameplay/input systems remain inert enough when authored campaign loading fails.
- Verify reconciliation ordering relative to XP award, save/load restoration, and encounter spawning on a Rust-enabled PC.
- Verify native geometry, obstacle/navigation parity, reachable interactables, UI warnings, and cross-zone recovery.
- Legacy V1/V2/V3 migration behavior still requires executed regression tests against the actual authored campaign catalog.

### Current next milestone
On the Rust-enabled PC, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, and `cargo run -p arpg_content_check -- assets/data`; then launch the native app and execute the Phase 6 transition, encounter, loot-policy, checkpoint, and save/restart scenarios. Do not mark Phase 0–6 accepted without recorded evidence.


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
- Crafting station and minimal tempering UI source are implemented; native interaction and equipped-item stat reconciliation remain unverified.
- Echo Altar runtime interaction, replay boss spawning, reward loot table integration, and replay failure/death/zone lifecycle.
- Active replay reconstruction is not implemented. Save/load is explicitly blocked while a replay is active, and loading a V5 snapshot containing an active run is rejected until boss reconstruction is implemented. SaveFileV5 DTO/migrations and base runtime resources are present.
- Full positive/negative content fixtures and end-to-end tests.

### Validation status
- Rust formatting, workspace check, workspace tests, Clippy, and content checker: **NOT RUN** (no local Rust execution in this environment).
- Native boss combat, crafting UI, Echo replay, save/restart, and loot/reward tests: **NOT VERIFIED**.
- Source tests are authored but not executed; no claim of compilation or passing tests is made.

### Phase 7 assessment
Phase 7 is **In Progress**. The pure-domain foundations and crafting station interaction are present, but the game does not yet expose the Obsidian Warden boss encounter or Echo replay challenge in the Bevy runtime. Phase 6 remains In Progress and unaccepted pending its own PC/native validation.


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
