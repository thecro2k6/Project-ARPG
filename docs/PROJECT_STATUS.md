# Project Status

**As of:** 2026-12-10  
**Current milestone:** Phase 3 — PoE2-Inspired Action Combat and Skill Foundation implemented in `/game` source (**In progress**, awaiting Cargo and native PC validation; Phase 0, Phase 1, and Phase 2 validation also remain pending).

## Confirmed

- Root workbench checks (`npm run lint` / `tsc --noEmit` and `npm run build`) passed before the 2026-12-10 audit corrections. The current workbench corrections have not yet been revalidated; rerun both commands.
- Rust workspace under `/game` contains four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone/skill/enemy assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.97.1` (Bevy `0.20.1` documented MSRV, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` APIs used (`WindowResolution::new(u32, u32)`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`, `SystemSet`/`configure_sets`, `ButtonInput<MouseButton>`, `ButtonInput<KeyCode>`, `Capsule3d`, `ChildOf`, `TransformPlugin`, `TimeUpdateStrategy::ManualDuration`, `EntityCommands::despawn`, `SystemParam`) were cross-checked against `docs.rs/bevy/0.20.1`.
- The legacy root workbench repository explorer contains a frozen Phase 0 bootstrap snapshot, not the current `/game` tree. Its ZIP export was disabled during the 2026-12-10 audit because it omitted Phase 3 and previously embedded obsolete MIT/Apache-2.0 metadata. The explorer now labels the snapshot as non-authoritative and links to canonical `/game`; root `.gitignore` ignores `/game/target/`.
- The root Three.js arena and `src/engine/navigation.ts` remain prototype/workbench code only; their scene dimensions and obstacle layout are not authoritative and must not be treated as Rust runtime parity.
- Phase 0 source hardening committed: ground clicks are constrained to the finite 64m x 64m ground mesh in local space; camera projection FOV/distance values have finite fallbacks and bounds; content loading rejects a missing `zones/` directory or a directory with no RON files; unreachable namespace validation was removed because `ZoneId` already enforces the namespace.
- Phase 1 technical design (`docs/phase-1/PHASE_1_SPEC.md`) implemented in `/game` source:
  - Pure Rust `arpg_domain::navigation` and `arpg_domain::movement` with 16 unit tests (9 navigation, 7 movement; source-level, unexecuted).
  - Updated `arpg_app` with `GameplaySet` (`core.rs`), `NavWorld` obstacle footprints and walkable spawn (`world.rs`), `PlayerPlugin` (`player.rs`), move-only LMB cursor raycasting (`input.rs`), exponential camera follow ordered after `sync_camera_projection` (`camera.rs`), and headless gameplay integration tests (`app.rs`).
- Phase 2 combat foundation (`docs/phase-2/PHASE_2_SPEC.md`) implemented initial combat plumbing (`Health`, `DamageResult`, `TargetableProxy`, `CombatTargetSelection`, event-driven hit flash / attack cue / death presentation, and world-space health bars); its temporary selected-target auto-repeat attack loop has been explicitly retired and superseded in Phase 3 per ADR-P012.
- Phase 3 PoE2-inspired action-combat vertical slice (`docs/phase-3/PHASE_3_SPEC.md`, ADR-P012 through ADR-P016) implemented in `/game` source (source-level, unexecuted):
  - Post-implementation static review corrections on 2026-12-10: fixed incoming-damage interruption boolean handling; ordered Evade displacement after player action transitions and before enemy strike resolution; constrained `MovementProducing` to the Active phase; cleared stale action snapshots if a skill definition disappears; and preserved one-shot resolution for zero-windup skills. The root workbench's stale Phase 0 ZIP export was disabled, its zone-only RON validator was relabelled, and duplicate RON fields are now rejected. See Section 14 of `docs/AUDIT_FINDINGS.md`. All corrections are source-only; compile/test/runtime status remains NOT RUN / NOT VERIFIED.
  - Expanded `arpg_domain` (zero Bevy dependencies) with `ids` (`SkillId`, `EnemyArchetypeId`), `targeting` (`TargetingMode`, `AreaShape::{MeleeSector, MeleeCapsule, Circle}`, directional & ground-targeted aim helpers, spatial hit validation), `evade` (`EvadeSpec` with `grants_invulnerability: false`, continuous `NavGrid2d`-stepped `compute_evade_plan` & `step_evade_runtime`), `action` (`ActionPhase::{Idle, Windup, Active, Recovery, Interrupted, Completed}`, `MovementPolicy`, `PhaseCancellationPolicy` including `damage_cancels_windup`, `ActionInterruptReason::IncomingDamage`, `ActionRuntime` with single-resolution active window and independent per-skill cooldowns), `skills` (`SkillDefinition`, `SkillCatalog`, built-ins `skill.basic_strike`, `skill.heavy_strike`, `skill.area_burst`, `skill.evade`), and `combat` (`EnemyAiState::{Idle, Chasing, Telegraphing, Attacking, Recovery, Returning, Dead}`, `EnemyCombatConfig::{ashen_stalker, ashen_mauler}`, `EnemyCombatRuntime` with non-homing committed telegraphs & leash/return), bringing `arpg_domain` to 46 pure-domain unit tests.
  - Extended `arpg_content` (`SkillContentDefinition`, `EnemyContentDefinition`, RON directory loading/validation, 7 tests) and `arpg_content_check` (CLI validation reporting zone/skill/enemy counts, 2 tests), authored RON assets under `game/assets/data/skills/*.ron` and `game/assets/data/enemies/*.ron`, plus valid and invalid test fixtures under `game/tests/fixtures/`.
  - Upgraded `arpg_app` (`core.rs`, `input.rs`, `combat.rs`, `player.rs`, `enemy.rs`, `app.rs`) with `ActionBindings` (`LMB` select/move without auto-attack, `RMB`/`1` Basic Strike, `Q` Heavy Strike, `W` Area Burst, `Space` Evade), `CursorWorldAim`, `GameCombatCatalog` loaded/validated from RON, `PlayerActionState`, `ActionAnticipationState`/`PlayerAnticipationVisual`, `EvadeCueState`/`EvadeTrailMarker`, two distinct courtyard enemy variants (`Ashen Stalker` & `Ashen Mauler`), `EnemyTelegraphState`/`EnemyTelegraphVisual`, `AreaBurstCueState`/`AreaBurstCueMarker`, and `IncomingDamage` interruption evaluation, bringing `arpg_app` to 36 source-level tests (21 in `app.rs` including 12 Phase 3 headless integration tests, plus 15 unit tests across `camera.rs`, `world.rs`, `input.rs`, `combat.rs`), for 91 total source-level tests across `/game` (46 domain, 7 content, 2 CLI, 36 app).

## Combat direction

- Approved direction recorded across ADR-P012 through ADR-P016: Path of Exile 2-inspired action combat in Project ARPG's own terms. Combat is skill-led, spatial, player-issued, positional, and includes an active grid-validated Evade (`grants_invulnerability: false`) and readable non-homing enemy telegraphs. Selecting an enemy (`LMB`) inspects/selects only and never moves or auto-attacks; click-to-move (`LMB` ground) remains the approved movement baseline.

## Licensing

- Repository-wide custom licence added at root: strictly non-commercial use only, with mandatory Project ARPG attribution, source-repository link, and explicit modification disclosure for public forks/implementations.
- Commercial use requires prior express written permission; any fee and terms are separately negotiated.
- `game/LICENSE` now points to the root licence; `game/Cargo.toml` and all four Rust crates inherit the custom `LicenseRef-Project-ARPG-NonCommercial` identifier.
- Historical caveat: earlier revisions of `game/LICENSE` offered MIT or Apache-2.0 terms. Rights already validly granted under those earlier terms are not retroactively revoked. See [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md), finding L-001.

## Not yet verified (Environment blocked — no `cargo`/`rustc` in container)

- `game/Cargo.lock` has **not** been generated yet (`cargo generate-lockfile` not run).
- `cargo fmt --all --check` — **NOT RUN**
- `cargo check --workspace` — **NOT RUN**
- `cargo test --workspace` — **NOT RUN**
- `cargo clippy --workspace --all-targets` — **NOT RUN**
- `cargo run -p arpg_content_check -- assets/data` — **NOT RUN**
- Native Bevy application launch and Phase 0 / Phase 1 / Phase 2 / Phase 3 manual smoke tests (`cargo run -p arpg_app`) — **NOT VERIFIED**

## Audit findings carried forward

- Post-Phase 2 static review completed against HEAD `d37947ff3823983c6dbef2a1c1b6c1c54020c35f`; Phase 3 subsequently replaced the temporary Phase 2 auto-repeat target harness (`R-009`) in source. Static hygiene checks ran against the Phase 3 tree, but compile/lint/test/runtime verification remain unexecuted (`NO_RUST_TOOLCHAIN`). See [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md).
- Resolved in source: camera projection/follow ordering (`F-001`), malformed navigation obstacle rejection (`F-002`), invalid player spawn protection (`F-003`), and Phase 2 selected-target auto-repeat replacement (`R-009` superseded in source by Phase 3 explicit action combat); execution evidence remains pending on a Rust-enabled PC.
- Residual limitations: navigation clearance is grid/sampled-segment based rather than continuous capsule collision (`R-001`, `R-002`), determinism and performance remain unprofiled (`R-003`, `R-004`), movement/Phase 3 combat tuning remains provisional (`R-005`, `R-006`, `R-010`), enemy target picking uses spherical proxies (`R-007`), and combatant-vs-combatant separation pushout is not yet modeled (`R-008`). See [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md).
- No Cargo or native Bevy checks have been executed; all such checks remain NOT RUN / NOT VERIFIED. The latest workbench lint/build checks are also NOT RUN after the audit corrections.

## Current next milestone

When a Rust-enabled PC is available, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, content validation (`assets/data` + test fixtures), and the native smoke test against `/game`; fix any compiler, lint, or runtime feel issues exposed, then update Phase 0 through Phase 3 acceptance statuses with executed evidence. Also run root `npm run lint` and `npm run build` to validate the 2026-12-10 workbench corrections.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.
