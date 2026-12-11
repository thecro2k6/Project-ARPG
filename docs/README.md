# Documentation Index

This folder contains the authoritative project documentation.

| Document | Purpose |
|---|---|
| [Project Charter](PROJECT_CHARTER.md) | Vision, pillars, constraints, and non-goals |
| [Project Status](PROJECT_STATUS.md) | Current milestone, verified state, and next step |
| [Engineering Audit Findings](AUDIT_FINDINGS.md) | Durable findings, corrections, residual risks, and outstanding validation debt |
| [Game Design Baseline](GAME_DESIGN.md) | Approved gameplay direction and explicitly open design questions |
| [Architecture](ARCHITECTURE.md) | Repository layout, crate boundaries, data, persistence, and testing |
| [Roadmap](ROADMAP.md) | Full phase sequence and expected outcomes from foundation through release |
| [Decision Log](DECISIONS.md) | Accepted, provisional, and open decisions |
| [Definition of Done](DEFINITION_OF_DONE.md) | Engineering and validation standards |
| [Contribution Guide](CONTRIBUTING.md) | Human and AI-assisted workflow |
| [AI Workflow](AI_WORKFLOW.md) | Reusable coding-assistant implementation contract |
| [Phase 0 Specification](phase-0/PHASE_0_SPEC.md) | Foundation implementation scope and acceptance criteria |
| [Phase 1 Specification](phase-1/PHASE_1_SPEC.md) | Player, navigation, movement, camera follow, implementation sequence, and acceptance criteria |
| [Phase 2 Specification](phase-2/PHASE_2_SPEC.md) | Targeting, basic combat, enemy behavior, health, damage, feedback, and acceptance criteria |
| [Phase 3 Specification](phase-3/PHASE_3_SPEC.md) | explicit, skill-led action combat, skills, spatial targeting, Evade, enemy telegraphs, and RON combat schemas |
| [Phase 4 Specification](phase-4/PHASE_4_SPEC.md) | Equipment, fixed 20-slot inventory, deterministic loot tables, comparison UI, stat sync, and versioned save/load |
| [Phase 5 Specification](phase-5/PHASE_5_SPEC.md) | Character progression, XP/leveling, attributes, connected RON passive DAG, `[P]` UI, and versioned progression saves |
| [Phase 6 Specification](phase-6/PHASE_6_SPEC.md) | Three-zone campaign, objectives, encounters, checkpoints, SaveFileV4, and persistent campaign state |
| [Phase 7 Specification](phase-7/PHASE_7_SPEC.md) | Three-phase boss, deterministic affix crafting, Echo replay, SaveFileV5, and anti-duplication contracts |

## Active implementation plan

- [Phase 7 Runtime Completion Plan](superpowers/plans/2026-12-11-phase-7-runtime-completion.md) — test-first corrections for R-038–R-043, then the Obsidian Warden and Echo replay runtime handoff.

## Licensing

The repository-wide `LICENSE` defines the terms for original Project ARPG material. It permits strictly non-commercial use and non-commercial forks subject to attribution and explicit modification disclosure. Commercial use requires prior written permission. Third-party materials remain under their own licences.

## Phase planning policy

The roadmap documents every planned phase with its goal and expected outcomes. **Phase 0 through Phase 7 have detailed implementation specifications.** A phase specification becomes the implementation source of truth when that phase is approached; later phases remain at roadmap level until their design context is needed.

A later phase may begin when its prerequisites are sufficiently defined. Pending PC-only validation does not by itself block implementation of a later phase, but no phase may be marked accepted without its own required evidence.

Update the relevant document in the same change as any material change to its subject. The decision log is the index of record for decisions that affect multiple documents or implementation phases.
