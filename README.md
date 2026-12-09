# Project ARPG

Project ARPG is a single-player, 3D action role-playing game (ARPG) built with Rust and Bevy. Its design target is a dark-fantasy, loot-driven experience inspired by the systemic depth of the Path of Exile series, while remaining achievable as an independently developed project.

This repository is a monorepo:
- The repository root contains the Google AI Studio-assisted development workbench (React, TypeScript, Vite, Three.js).
- `/game` is the authoritative Rust/Bevy game workspace and runtime.
- `/docs` contains project-wide design, architecture, decisions, roadmap, and development standards.

The Three.js arena in the workbench is a prototyping and tooling surface. It is not the authoritative game runtime. The playable game is the Bevy application under `/game`.

## Current project status

The current milestone is **Phase 1 — Player, Camera, and Movement**. The Phase 0 Rust/Bevy workspace and source implementation are in place; its Cargo compilation, tests, Clippy, content validation, and native Bevy smoke test remain **unverified** pending a Rust-enabled PC. The Phase 1 specification is implementation-ready, and its implementation may proceed without waiting for those Phase 0 PC-only checks. See [Project Status](docs/PROJECT_STATUS.md).

## Start here

1. [Project Charter](docs/PROJECT_CHARTER.md) — vision, pillars, and constraints.
2. [Game Design Baseline](docs/GAME_DESIGN.md) — approved design direction and open questions.
3. [Architecture](docs/ARCHITECTURE.md) — repository layout and technical boundaries.
4. [Roadmap](docs/ROADMAP.md) — phase sequence and expected outcomes.
5. [Decision Log](docs/DECISIONS.md) — accepted, provisional, and open decisions.
6. [Definition of Done](docs/DEFINITION_OF_DONE.md) — required engineering and validation standards.
7. [AI Workflow](docs/AI_WORKFLOW.md) — reusable instructions for Google AI Studio and other coding assistants.
8. [Phase 0 Specification](docs/phase-0/PHASE_0_SPEC.md) — first implementation scope and acceptance criteria.
9. [Phase 1 Specification](docs/phase-1/PHASE_1_SPEC.md) — implementation-ready scope, technical design, sequence, and acceptance criteria.

## Repository layout

```text
/
├── src/                    # Google AI Studio workbench (React/TS/Three.js)
├── package.json            # Workbench dependencies and scripts
├── docs/                   # Authoritative project documentation
│   ├── phase-0/
│   └── ...
└── game/                   # Rust/Bevy game workspace
    ├── Cargo.toml          # Workspace manifest (Bevy =0.20.1, edition 2024, MSRV 1.97.1)
    ├── rust-toolchain.toml # Pins Rust 1.97.1 with rustfmt and clippy
    ├── README.md           # Game build, run, and Linux prerequisite instructions
    ├── crates/
    │   ├── arpg_app/
    │   ├── arpg_domain/
    │   ├── arpg_content/
    │   └── arpg_content_check/
    ├── assets/data/zones/
    └── tests/fixtures/
```

Note: `game/Cargo.lock` is pending generation via `cargo generate-lockfile` in a Rust-enabled environment.

Only Phase 0 and Phase 1 currently have detailed implementation specifications. Phases 2 onward are documented in the full roadmap with goals and expected outcomes; their detailed plans will be written just before implementation, not prematurely.\n\n## Source-of-truth rules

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

Game (from `/game`, requires Rust `1.97.1` via `rustup` and Linux Vulkan/X11/Wayland dev packages; see `game/README.md`):
```bash
cd game
cargo generate-lockfile
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p arpg_content_check -- assets/data
cargo run -p arpg_app
```

Consult [Architecture](docs/ARCHITECTURE.md) and [Definition of Done](docs/DEFINITION_OF_DONE.md) before adding dependencies or changing project structure.
