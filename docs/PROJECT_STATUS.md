# Project Status

**As of:** 2026-12-09  
**Current milestone:** Phase 2 — Detailed specification ready; implementation pending. Phase 1 source is implemented but remains In progress pending Cargo and native validation; Phase 0 validation also remains outstanding.

## Confirmed

- Root workbench checks passed after reconciling `/game` templates (`npm run lint` and `npm run build` exited with code `0`).
- Rust workspace created under `/game` with four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.97.1` (Bevy `0.20.1` documented MSRV, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` APIs used (`WindowResolution::new(u32, u32)`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`, `SystemSet`/`configure_sets`, `ButtonInput<MouseButton>`, `Capsule3d`, `ChildOf`, `TransformPlugin`, `TimeUpdateStrategy::ManualDuration`) were cross-checked against `docs.rs/bevy/0.20.1`.
- Google AI Studio workbench export targets `project-arpg/game/`, excludes docs and CI files, and root `.gitignore` ignores `/game/target/`.
- The root Three.js arena and `src/engine/navigation.ts` remain prototype/workbench code only; their scene dimensions and obstacle layout are not authoritative and must not be treated as Rust runtime parity.
- Phase 0 source hardening committed: ground clicks are constrained to the finite 64m x 64m ground mesh in local space; camera projection FOV/distance values have finite fallbacks and bounds; content loading rejects a missing `zones/` directory or a directory with no RON files; unreachable namespace validation was removed because `ZoneId` already enforces the namespace.
- Added focused unit tests for ground bounds and camera projection sanitization, plus loader tests for missing content roots/directories, and corrected the headless startup test for Bevy's deferred state transition tick. These tests are source-level additions only; they have **not** been executed.
- Phase 1 technical design (`docs/phase-1/PHASE_1_SPEC.md`) revised and implemented in `/game` source:
  - Added pure Rust `arpg_domain::navigation` (`NavGrid2d`, rounded-corner Minkowski obstacle inflation, connected components, deterministic integer-cost A*, supercover grid + world LOS string-pulling, bounded destination clamping) and `arpg_domain::movement` (`MovementConfig`, `MovementModifiers`, `PlanarMovementState`, scalar speed projection on direction changes, held-cursor A* throttling, distance-budget waypoint traversal, overshoot-free arrival) with 16 domain unit tests (source-level, unexecuted).
  - Updated `arpg_app` with `GameplaySet::{Input, Navigation, Movement, CameraFollow, VisualSync}` (`core.rs`), `NavWorld` obstacle footprints and walkable spawn (`world.rs`), `PlayerPlugin` capsule placeholder & navigation/movement integration (`player.rs`), move-only LMB press/hold/release cursor raycasting and arrival-hiding marker (`input.rs`), exponential camera follow with `8.0 m` edge clamping and projection synchronization explicitly ordered before the per-frame camera-follow transform update (`camera.rs`), plus `build_headless_gameplay_app()` and 8 headless Bevy Phase 1 gameplay integration tests plus the headless lifecycle test (source-level, unexecuted), including a regression test for projection-sync/follow ordering.
  - Navigation grid construction now rejects non-finite or negative obstacle geometry and non-finite computed world bounds; regression coverage includes malformed circle and AABB footprints (source-level, unexecuted).
  - Player spawning now refuses a configured position that is outside walkable navigation space instead of logging a warning and creating an invalid player entity.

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
- Native Bevy application launch and Phase 0 / Phase 1 manual smoke test (`cargo run -p arpg_app`) — **NOT VERIFIED**

## Audit findings carried forward

- Resolved in source: camera projection/follow ordering, malformed navigation obstacle rejection, and invalid player spawn protection; regression coverage/source-level tests were added. See [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md) for finding IDs, affected files, commits, and required follow-up evidence.
- Residual limitation: navigation clearance is grid/sampled-segment based, not continuous capsule collision; narrow-passage results remain grid/orientation dependent. Determinism and performance claims are bounded/unprofiled, and movement tuning remains provisional.
- No Cargo or native Bevy checks have been executed as part of the audit; all such checks remain NOT RUN / NOT VERIFIED.

## Current next milestone

When a Rust-enabled PC is available, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, content validation, and the native smoke test against `/game`; fix any compiler, lint, or runtime feel issues exposed, then update Phase 0 and Phase 1 acceptance statuses with executed evidence.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.
