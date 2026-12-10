# Project ARPG

Project ARPG is a single-player, 3D action role-playing game (ARPG) built with Rust and Bevy. Its design target is a dark-fantasy, loot-driven experience inspired by the systemic depth of the Path of Exile series, while remaining achievable as an independently developed project.

This repository is a monorepo:
- The repository root contains the Google AI Studio-assisted development workbench (React, TypeScript, Vite, Three.js).
- `/game` is the authoritative Rust/Bevy game workspace and runtime.
- `/docs` contains project-wide design, architecture, decisions, roadmap, and development standards.

The Three.js arena in the workbench is a prototyping and tooling surface. It is not the authoritative game runtime. The playable game is the Bevy application under `/game`.

## Licence

**Project ARPG is source-available, not open-source under an OSI-approved licence.**

The repository is licensed under the custom [Project ARPG Non-Commercial Attribution and Modification Notice Licence](LICENSE).

- Private, personal, educational, research, and other strictly non-commercial use is permitted subject to the licence.
- Non-commercial forks and implementations are permitted, but must clearly credit Project ARPG, link to this original repository, and explicitly disclose that the fork or implementation has been modified.
- Commercial use is not permitted without prior, express written approval from the copyright holder. Any commercial fee and terms must be agreed separately in writing.
- Third-party dependencies and materials remain under their own licences.

**Historical licence notice:** an earlier revision of the Rust workspace included an MIT/Apache-2.0 dual-licence notice. This update cannot retroactively revoke rights already granted for copies or versions distributed under those earlier terms. See section 10 of [LICENSE](LICENSE).

The same terms apply to the Rust workspace under `/game`; see [game/LICENSE](game/LICENSE). The custom licence does not replace third-party dependency licences.

## Current project status

The current milestone is **Phase 5 — Character Progression**. Phase 0, Phase 1, Phase 2, Phase 3, Phase 4, and Phase 5 Rust/Bevy source implementations are in place under `/game` (pure-domain navigation, movement, action lifecycle, spatial targeting, Evade, skill catalog, enemy telegraph combat, items/modifiers, 20-slot inventory, 3-slot equipment, character stat aggregation, deterministic loot generation, bounded leveling & XP, core attributes, connected passive DAGs, and versioned `SaveFileV3`/`SaveFileV1`+`SaveFileV2`-migration DTOs in `arpg_domain`; RON zone/skill/enemy/modifier/item/loot-table/passive validation in `arpg_content`; plus explicit player skills, Evade, enemy telegraphs, deterministic enemy drops, interactive pickups, dark-fantasy HUD, `[I]` inventory/equipment UI, `[P]` progression UI, live stat integration, and RON save/load in `arpg_app`); Cargo compilation, tests, Clippy, content validation, and native Bevy smoke tests remain **unverified** pending a Rust-enabled PC. See [Project Status](docs/PROJECT_STATUS.md).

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
10. [Phase 2 Specification](docs/phase-2/PHASE_2_SPEC.md) — initial health/damage/feedback foundation (temporary auto-repeat model retired in Phase 3).
11. [Phase 3 Specification](docs/phase-3/PHASE_3_SPEC.md) — PoE2-inspired action combat, spatial targeting, Evade, enemy telegraphs, and RON combat schemas.
12. [Phase 4 Specification](docs/phase-4/PHASE_4_SPEC.md) — Equipment, inventory, deterministic loot, comparison UI, stat integration, and versioned save/load.
13. [Phase 5 Specification](docs/phase-5/PHASE_5_SPEC.md) — Character progression, XP/leveling, core attributes, connected RON passive DAG, `[P]` UI, and `SaveFileV3`/migration with persistent enemy reward history.

## Repository layout

```text
/
├── LICENSE                 # Repository-wide non-commercial licence
├── src/                    # Google AI Studio workbench (React/TS/Three.js)
├── package.json            # Workbench dependencies and scripts
├── docs/                   # Authoritative project documentation
│   ├── phase-0/
│   ├── phase-1/
│   ├── phase-2/
│   ├── phase-3/
│   ├── phase-4/
│   ├── phase-5/
│   └── ...
└── game/                   # Rust/Bevy game workspace
    ├── Cargo.toml          # Workspace manifest (Bevy =0.20.1, edition 2024, MSRV 1.97.1)
    ├── LICENSE             # Points to repository-wide licence
    ├── rust-toolchain.toml # Pins Rust 1.97.1 with rustfmt and clippy
    ├── README.md           # Game build, run, and Linux prerequisite instructions
    ├── crates/
    │   ├── arpg_app/
    │   ├── arpg_domain/
    │   ├── arpg_content/
    │   └── arpg_content_check/
    ├── assets/data/
    │   ├── zones/
    │   ├── skills/
    │   ├── enemies/
    │   ├── modifiers/
    │   ├── items/
    │   ├── loot_tables/
    │   └── passives/
    └── tests/fixtures/
```

Note: `game/Cargo.lock` is pending generation via `cargo generate-lockfile` in a Rust-enabled environment.

Phase 0 through Phase 5 currently have detailed implementation specifications. Phases 6 onward are documented in the full roadmap with goals and expected outcomes; their detailed plans will be written just before implementation, not prematurely.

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
