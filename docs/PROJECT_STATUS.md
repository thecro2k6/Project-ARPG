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



## Phase 6 — Zones and Campaign Loop (source implementation; audit pending)

Latest observed implementation commit: `7c167b6c790f08f935010b3aa38022f64a54344f` (2026-12-10).

The latest `main` contains a substantial Phase 6 implementation:
- Pure-domain campaign model in `arpg_domain::campaign`, including stable campaign, transition, checkpoint, location, objective, encounter and reward IDs; zone topology; objective prerequisite DAG; encounter state; campaign events; reward idempotency; checkpoint recovery.
- RON-authored campaign manifest, four objective definitions, and three zone layouts: Ashen Courtyard, Forgotten Ruins and Obsidian Sanctum.
- Content loading and cross-reference validation in `arpg_content`; CLI summary and invalid fixtures in `arpg_content_check`.
- Bevy campaign plugin with explicit `[E]` transitions/checkpoints, zone-scoped entity replacement, navigation rebuild, player/camera repositioning, objective event tracking, death recovery and campaign HUD.
- `SaveFileV4` with campaign state and V1/V2/V3 migration paths; restoration validates against the campaign catalog and destination-zone navigation grid.
- Phase 5 paid enemy XP ledger is retained and integrated with encounter spawn suppression.

This is a source-level implementation assessment, not acceptance. Google AI Studio's latest commit did not update `docs/PROJECT_STATUS.md` or `docs/AUDIT_FINDINGS.md`; this entry records the observed state. The Phase 6 specification was created and claims source implementation, but a full independent audit and PC validation are still required.

### Phase 6 validation status
- `cargo generate-lockfile`: **NOT RUN**
- `cargo fmt --all --check`: **NOT RUN**
- `cargo check --workspace`: **NOT RUN**
- `cargo test --workspace`: **NOT RUN**
- `cargo clippy --workspace --all-targets`: **NOT RUN**
- `cargo run -p arpg_content_check -- assets/data`: **NOT RUN**
- Native three-zone transition, encounter revisit, checkpoint death recovery, save/restart/load and reward anti-duplication tests: **NOT VERIFIED**

### Phase 6 audit items still open
- Verify runtime fail-closed behavior when authored campaign content is invalid; `GameCampaignCatalog` currently stores a load error but also constructs a built-in baseline catalog, so every runtime entry point must be checked to ensure it cannot proceed using that fallback.
- Verify encounter reward persistence and loot idempotency independently from XP idempotency, including partial encounter clears and zone revisits.
- Verify save restoration and zone reload ordering, especially that no encounter can spawn or award before restored campaign and paid-XP ledgers are applied.
- Verify visual environment geometry corresponds to authored obstacle footprints and all interactables are reachable in native play.
- Verify death recovery clears all transient combat/action state and resets surviving encounter enemies without duplicating rewards.
- Review migration behavior for legacy V1/V2/V3 saves and campaign progression reconstruction against actual authored definitions.

