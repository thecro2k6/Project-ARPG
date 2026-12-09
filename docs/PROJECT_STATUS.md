# Project Status

**As of:** 2026-12-09  
**Current milestone:** Pre-Phase 0 / foundation preparation

## Confirmed

- Product direction is recorded in the project charter and design baseline.
- Repository is a monorepo: root is the existing Google AI Studio workbench; game runtime target is `/game`.
- Bevy/Rust is the authoritative game runtime; Three.js is a prototyping/workbench tool.
- Phase 0 scope and acceptance criteria are documented.

## Not yet verified or implemented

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
