# Project ARPG

Project ARPG is a single-player, 3D action role-playing game (ARPG) built with Rust and Bevy. Its design target is a dark-fantasy, loot-driven experience built around deep, interconnected loot, character-building, and combat systems, while remaining achievable as an independently developed project.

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

The current milestone is **Phase 7 — Bosses, Crafting, and Replay**. The authoritative `/game` workspace now contains Phase 1–6 movement, combat, inventory/loot, progression, and campaign foundations, plus Phase 7 boss/crafting/replay domain and content foundations, `SaveFileV5` with V1–V4 migrations, and a station-gated Wayfarer's Anvil crafting interaction. Phase 6 still has an open fail-closed startup defect: the player spawn system does not yet reject an invalid campaign catalog (R-038). Phase 7 remains incomplete: the Obsidian Warden runtime/first-clear reward and Echo replay runtime/reconstruction are not implemented. Phases 0–7 remain unaccepted. The last recorded Rust checks before commit `eee19ec` include formatting, 108 domain/content/content-check tests, and production content validation passing; Clippy exited successfully with warnings. The latest Bevy app API migration has not yet been compiled or tested, full app compilation was previously blocked by missing `wayland-client` development files, and native gameplay remains unverified. See [Project Status](docs/PROJECT_STATUS.md) and [Engineering Audit Findings](docs/AUDIT_FINDINGS.md).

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
11. [Phase 3 Specification](docs/phase-3/PHASE_3_SPEC.md) — explicit, skill-led action combat, spatial targeting, Evade, enemy telegraphs, and RON combat schemas.
12. [Phase 4 Specification](docs/phase-4/PHASE_4_SPEC.md) — Equipment, inventory, deterministic loot, comparison UI, stat integration, and versioned save/load.
13. [Phase 5 Specification](docs/phase-5/PHASE_5_SPEC.md) — Character progression, XP/leveling, core attributes, connected RON passive DAG, `[P]` UI, and persistent enemy reward history.
14. [Phase 6 Specification](docs/phase-6/PHASE_6_SPEC.md) — Three-zone campaign, objectives, encounters, checkpoints, and `SaveFileV4`; R-038 fail-closed player-spawn guard remains open.
15. [Phase 7 Specification](docs/phase-7/PHASE_7_SPEC.md) — Obsidian Warden boss, station-gated deterministic crafting, Echo replay, and `SaveFileV5`; boss and replay runtime remain incomplete.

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
│   ├── phase-6/
│   ├── phase-7/
│   └── superpowers/
└── game/                   # Rust/Bevy game workspace
    ├── Cargo.toml          # Workspace manifest (Bevy =0.20.1, Rust 1.100.1 toolchain, MSRV 1.97.1)
    ├── Cargo.lock          # Cargo-generated dependency lockfile
    ├── LICENSE             # Points to repository-wide licence
    ├── rust-toolchain.toml # Pins Rust 1.100.1 with rustfmt and clippy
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

Note: `game/Cargo.lock` is committed; Cargo is the only supported way to regenerate it after dependency changes.

Phase 0 through Phase 7 have detailed implementation specifications. The `/game` source is the authoritative runtime; a phase is not accepted until its own automated, content, and required native evidence is recorded.

## Source-of-truth rules

- These documents define intended behavior and constraints; implementation must conform or a decision must be recorded here first.
- `docs/DECISIONS.md` records material decisions, their status, and rationale.
- Phase specifications define bounded implementation scope and verifiable acceptance criteria.
- If code, generated prompts, workbench templates, and documentation disagree, do not silently choose one. Identify the conflict and reconcile it against the decision log.
- Update documentation in the same change that alters an approved design, architecture, workflow, or acceptance criterion.

## Development

The workbench and game are separate applications with separate toolchains.

Workbench (Bun `1.4.5`, declared in `package.json`; `bun.lock` is the committed lockfile):
```bash
bun install --frozen-lockfile
bun run dev
bun run lint
bun run build
```

Game (from `/game`, requires Rust `1.100.1` via `rustup` (workspace MSRV `1.97.1`) and Linux Vulkan/X11/Wayland dev packages; see `game/README.md`):
```bash
cd game
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p arpg_content_check -- assets/data
cargo run -p arpg_app
```

Consult [Architecture](docs/ARCHITECTURE.md) and [Definition of Done](docs/DEFINITION_OF_DONE.md) before adding dependencies or changing project structure.
