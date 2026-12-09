# Project Status

**As of:** 2026-12-09  
**Current milestone:** Phase 2 — Combat and Enemy Foundation implemented in `/game` source (**In progress**, awaiting Cargo and native PC validation; Phase 0 and Phase 1 validation also remain pending).

## Confirmed

- Root workbench checks passed (`npm run lint` / `tsc --noEmit` and `npm run build` exited with code `0`).
- Rust workspace under `/game` contains four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.97.1` (Bevy `0.20.1` documented MSRV, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` APIs used (`WindowResolution::new(u32, u32)`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`, `SystemSet`/`configure_sets`, `ButtonInput<MouseButton>`, `Capsule3d`, `ChildOf`, `TransformPlugin`, `TimeUpdateStrategy::ManualDuration`, `EntityCommands::despawn`, `SystemParam`) were cross-checked against `docs.rs/bevy/0.20.1`.
- Google AI Studio workbench export targets `project-arpg/game/`, excludes docs and CI files, and root `.gitignore` ignores `/game/target/`.
- The root Three.js arena and `src/engine/navigation.ts` remain prototype/workbench code only; their scene dimensions and obstacle layout are not authoritative and must not be treated as Rust runtime parity.
- Phase 0 source hardening committed: ground clicks are constrained to the finite 64m x 64m ground mesh in local space; camera projection FOV/distance values have finite fallbacks and bounds; content loading rejects a missing `zones/` directory or a directory with no RON files; unreachable namespace validation was removed because `ZoneId` already enforces the namespace.
- Added focused unit tests for ground bounds and camera projection sanitization, plus loader tests for missing content roots/directories, and corrected the headless startup test for Bevy's deferred state transition tick. These tests are source-level additions only; they have **not** been executed.
- Phase 1 technical design (`docs/phase-1/PHASE_1_SPEC.md`) implemented in `/game` source:
  - Added pure Rust `arpg_domain::navigation` and `arpg_domain::movement` with 16 domain unit tests (source-level, unexecuted).
  - Updated `arpg_app` with `GameplaySet` (`core.rs`), `NavWorld` obstacle footprints and walkable spawn (`world.rs`), `PlayerPlugin` (`player.rs`), move-only LMB cursor raycasting (`input.rs`), exponential camera follow ordered after `sync_camera_projection` (`camera.rs`), and headless gameplay integration tests (`app.rs`).
  - Navigation grid construction rejects non-finite or negative obstacle geometry and non-finite world bounds (`F-002`); player spawn refuses non-walkable spawn positions (`F-003`).
- Phase 2 combat foundation (`docs/phase-2/PHASE_2_SPEC.md`) implemented in `/game` source:
  - Added pure Rust `arpg_domain::combat` (`Health`, `DamageResult`, `AttackProfile`, `AttackState`, `EnemyAiState`, `EnemyBehaviorConfig`, `evaluate_enemy_ai_state`, `sanitize_action_speed_multiplier`, `is_within_melee_range`, `needs_approach_retarget`, `ray_sphere_intersection`) with 10 pure-domain unit tests (source-level, unexecuted).
  - Added `arpg_app::plugins::combat` (`CombatPlugin`, `CombatTargetSelection`, `CombatantHealth`, `CombatAttack`, `TargetableProxy`, `ApproachTracker`, `HitFlashState`, `AttackCueState`, `DeathPresentationState`, `CombatDamageMessage`, `AttackCueMessage`, `CombatDeathMessage`, and `VisualSync` health bar / flash / strike cue / death lifecycle systems).
  - Added `arpg_app::plugins::enemy` (`EnemyPlugin`, spawning two walkable melee enemies at `(-4.0, -5.5)` and `(2.5, -6.0)`, `Idle -> Chasing -> Attacking -> Dead` transitions, navigation-grid chase pathing via `NavWorld`, and melee retaliation chained after `resolve_player_combat`).
  - Updated `arpg_app::plugins::core` (`GameplaySet::{Input, Navigation, Movement, Combat, CameraFollow, VisualSync}`), `input.rs` (`LmbCaptureMode`, `pick_nearest_enemy_hit`, `evaluate_pointer_ray`, plus 1 picking unit test), `player.rs` (player health, target-aware obstacle-avoiding approach, action-speed-scaled wind-up/cooldown melee attack), and `app.rs` (registered `CombatPlugin`/`EnemyPlugin` and added 8 Phase 2 headless integration tests for a total of 17 `app.rs` headless tests, source-level, unexecuted).

## Combat direction correction\n\n- Approved high-level direction recorded as ADR-P012: Path of Exile 2-inspired action combat in Project ARPG's own terms. Combat is skill-led, spatial, player-issued, positional, and includes an active evade and readable enemy telegraphs. Selecting an enemy alone must not trigger automatic attacks.\n- The current Phase 2 selected-target auto-repeat melee is explicitly classified as a temporary technical test harness for health/damage/timer/AI/feedback plumbing, not the final combat interaction. Do not extend this model into Phase 3.\n- Phase 3's next design/implementation target is the first action-combat vertical slice: explicit attack input, spatial targeting, per-action commitment/cancellation, movement coexistence, dodge/evade, and enemy telegraph lifecycle. Existing click-to-move remains the movement baseline.\n\n## Licensing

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
- Native Bevy application launch and Phase 0 / Phase 1 / Phase 2 manual smoke tests (`cargo run -p arpg_app`) — **NOT VERIFIED**

## Audit findings carried forward

- Post-Phase 2 static review completed against HEAD `d37947ff3823983c6dbef2a1c1b6c1c54020c35f`: no additional definite source-level defect established in the bounded review; this is not compile/runtime sign-off. The schedule, target-selection separation, navigation reuse, combat ordering, and test inventory were inspected. See the Phase 2 post-implementation review in [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md).

- Resolved in source: camera projection/follow ordering (`F-001`), malformed navigation obstacle rejection (`F-002`), and invalid player spawn protection (`F-003`); regression coverage/source-level tests exist and await local execution.
- Residual limitations: navigation clearance is grid/sampled-segment based rather than continuous capsule collision (`R-001`, `R-002`), determinism and performance remain unprofiled (`R-003`, `R-004`), movement/combat tuning remains provisional (`R-005`, `R-006`), enemy target picking uses spherical proxies (`R-007`), and combatant-vs-combatant separation pushout is not yet modeled (`R-008`). See [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md).
- No Cargo or native Bevy checks have been executed; all such checks remain NOT RUN / NOT VERIFIED.

## Current next milestone

When a Rust-enabled PC is available, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, content validation, and the native smoke test against `/game`; fix any compiler, lint, or runtime feel issues exposed, then update Phase 0, Phase 1, and Phase 2 acceptance statuses with executed evidence.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.
