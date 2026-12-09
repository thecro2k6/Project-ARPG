# Project Status

**As of:** 2026-12-09  
**Current milestone:** Pre-Phase 0 / foundation preparation

## Confirmed

- The Google AI Studio workbench export now targets `project-arpg/game/`; it excludes embedded documentation and CI files so it cannot overwrite the root source of truth.
- The root `.gitignore` now excludes `/game/target/` while retaining the existing Node/workbench rules.
- The embedded scaffold's Bevy `=0.20.1` pin is a real published release; its documented minimum Rust version is `1.97.1`. The combination is not yet build-verified in this repository.

- Product direction is recorded in the project charter and design baseline.
- Repository is a monorepo: root is the existing Google AI Studio workbench; game runtime target is `/game`.
- Bevy/Rust is the authoritative game runtime; Three.js is a prototyping/workbench tool.
- Phase 0 scope and acceptance criteria are documented.

## Not yet verified or implemented

- The embedded Phase 0 Rust templates have not been extracted into `/game` or validated as a coherent build. They must be treated as draft source, not as accepted implementation.
- The workbench's existing TypeScript build/lint has not been run after the exporter change.

- Rust workspace under `/game`.
- Selected/pinned Rust toolchain and Bevy release.
- Buildable Bevy application.
- 3D scene, camera, ground, and lighting.
- Mouse raycast, ground-plane intersection, and click marker.
- Automated Rust test suite and passing Rust quality checks.
- Native application smoke test.

## Current next milestone

Implement [Phase 0](phase-0/PHASE_0_SPEC.md), beginning with toolchain/version selection and creation of the Rust workspace under `/game`.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.
