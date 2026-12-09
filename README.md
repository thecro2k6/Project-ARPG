# Project ARPG

Project ARPG is a single-player, 3D action role-playing game (ARPG) built with Rust and Bevy. Its design target is a dark-fantasy, loot-driven experience inspired by the systemic depth of the Path of Exile series, while remaining achievable as an independently developed project.

This repository is a monorepo:
- The repository root contains the Google AI Studio-assisted development workbench (React, TypeScript, Vite, Three.js).
- `/game` is the authoritative Rust/Bevy game workspace and runtime.
- `/docs` contains project-wide design, architecture, decisions, roadmap, and development standards.

The Three.js arena in the workbench is a prototyping and tooling surface. It is not the authoritative game runtime. The playable game is the Bevy application under `/game`.

## Current project status

The project is in pre-Phase 0 foundation preparation. The repository currently contains the workbench and the project documentation; the Rust game workspace is planned under `/game`. Do not assume a playable Bevy game or completed Phase 0 exists until its acceptance checks pass. See [Project Status](docs/PROJECT_STATUS.md).

## Start here

1. [Project Charter](docs/PROJECT_CHARTER.md) — vision, pillars, and constraints.
2. [Game Design Baseline](docs/GAME_DESIGN.md) — approved design direction and open questions.
3. [Architecture](docs/ARCHITECTURE.md) — repository layout and technical boundaries.
4. [Roadmap](docs/ROADMAP.md) — phase sequence and expected outcomes.
5. [Decision Log](docs/DECISIONS.md) — accepted, provisional, and open decisions.
6. [Definition of Done](docs/DEFINITION_OF_DONE.md) — required engineering and validation standards.
7. [AI Workflow](docs/AI_WORKFLOW.md) — reusable instructions for Google AI Studio and other coding assistants.
8. [Phase 0 Specification](docs/phase-0/PHASE_0_SPEC.md) — first implementation scope and acceptance criteria.

## Repository layout

```text
/
├── src/                    # Google AI Studio workbench (React/TS/Three.js)
├── package.json            # Workbench dependencies and scripts
├── docs/                   # Authoritative project documentation
│   ├── phase-0/
│   └── ...
└── game/                   # Rust/Bevy game workspace (to be established)
    ├── Cargo.toml
    ├── Cargo.lock
    ├── crates/
    ├── assets/
    ├── docs/
    └── tests/
```

The layout above describes the intended structure. A path marked as planned is not necessarily present yet.

## Source-of-truth rules

- These documents define intended behavior and constraints; implementation must conform or a decision must be recorded here first.
- `docs/DECISIONS.md` records material decisions, their status, and rationale.
- Phase specifications define bounded implementation scope and verifiable acceptance criteria.
- If code, generated prompts, workbench templates, and documentation disagree, do not silently choose one. Identify the conflict and reconcile it against the decision log.
- Update documentation in the same change that alters an approved design, architecture, workflow, or acceptance criterion.

## Development

The workbench and game are separate applications with separate toolchains.

Workbench:
```bash
npm install
npm run dev
npm run lint
npm run build
```

Game (once `/game` exists):
```bash
cd game
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

Consult [Architecture](docs/ARCHITECTURE.md) and [Definition of Done](docs/DEFINITION_OF_DONE.md) before adding dependencies or changing project structure.
