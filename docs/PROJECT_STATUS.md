# Project Status

**As of:** 2026-12-09  
**Current milestone:** Phase 1 — In progress (specification complete; runtime implementation may proceed; Phase 0 local validation remains pending)

## Confirmed

- Root workbench checks passed after reconciling `/game` templates (`npm run lint` and `npm run build` exited with code `0`).
- Rust workspace created under `/game` with four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.97.1` (Bevy `0.20.1` documented MSRV, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` APIs used (`WindowResolution::new(u32, u32)`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`) were cross-checked against `docs.rs/bevy/0.20.1`.
- Google AI Studio workbench export targets `project-arpg/game/`, excludes docs and CI files, and root `.gitignore` ignores `/game/target/`.
- Phase 0 source hardening committed: ground clicks are constrained to the finite 64m x 64m ground mesh in local space; camera projection FOV/distance values have finite fallbacks and bounds; content loading rejects a missing `zones/` directory or a directory with no RON files; unreachable namespace validation was removed because `ZoneId` already enforces the namespace.
- Added focused unit tests for ground bounds and camera projection sanitization, plus loader tests for missing content roots/directories. These tests are source-level additions only; they have **not** been executed.
- Corrected the headless startup test to account for Bevy applying state transitions on the subsequent schedule iteration. This is a source-level test correction and remains unexecuted.
- Phase 1 technical design prepared (`docs/phase-1/PHASE_1_SPEC.md`) with Phase 0 compatibility audit, navigation strategy evaluation (`ADR-P007`), camera follow specification (`ADR-P008`), and ordered `Update` pipeline design (`ADR-P010`). The movement contract was subsequently revised and audited against PoE1-style responsive cursor-directed move-only controls: hold-to-retarget (`0.15 m` same-cell threshold), persistent destination on release, scalar segment speed with zero lateral momentum on direction changes, overshoot-free arrival, and explicit non-negative clamping for `base * movement_speed_multiplier * action_speed_multiplier` (`ADR-P009`). Numeric values remain provisional; Phase 1 runtime implementation is the active next task. Phase 0 local validation remains pending but does not block implementation.

## Not yet verified (Environment blocked — no `cargo`/`rustc` in container)

- `game/Cargo.lock` has **not** been generated yet (`cargo generate-lockfile` not run).
- `cargo fmt --all --check` — **NOT RUN**
- `cargo check --workspace` — **NOT RUN**
- `cargo test --workspace` — **NOT RUN**
- `cargo clippy --workspace --all-targets` — **NOT RUN**
- `cargo run -p arpg_content_check -- assets/data` — **NOT RUN**
- Native Bevy application launch and manual ground-click smoke test (`cargo run -p arpg_app`) — **NOT VERIFIED**

## Current next milestone

Continue Phase 1 implementation under `/game` while preserving a clear list of unverified checks. When a Rust-enabled PC is available, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, content validation, and the native smoke test; fix any failures and then update Phase 0 acceptance status.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.
