import type { RepoFile } from '../types/arpg';

export const ASSETS_AND_DOCS_FILES: RepoFile[] = [
  // ── Assets & RON Data ────────────────────────────────────────────────────
  {
    path: 'assets/README.md',
    category: 'assets',
    language: 'markdown',
    summary: 'Asset directory convention for 3D glTF/GLB art and RON data definitions.',
    content: `# Project ARPG Assets

- \`data/zones/\` — RON zone metadata definitions validated by \`arpg_content_check\`.
- \`characters/\`, \`monsters/\`, \`environments/\`, \`weapons/\`, \`armour/\` — Future Blender glTF/GLB exports (Phase 1+).
- \`textures/\`, \`materials/\`, \`audio/\`, \`effects/\`, \`ui/\` — Future runtime assets budgeted for GTX 970 (4 GB VRAM).
`,
  },
  {
    path: 'assets/data/zones/phase0_test_ground.ron',
    category: 'assets',
    language: 'ron',
    summary: 'Primary Phase 0 dark-fantasy courtyard zone definition.',
    content: `(
    content_version: 1,
    id: "zone.phase0_test_ground",
    display_name: "Ashen Courtyard (Phase 0)",
)
`,
  },
  {
    path: 'assets/data/zones/forgotten_ruins.ron',
    category: 'assets',
    language: 'ron',
    summary: 'Secondary connected zone metadata fixture.',
    content: `(
    content_version: 1,
    id: "zone.forgotten_ruins",
    display_name: "Forgotten Ruins",
)
`,
  },

  // ── Test Fixtures ────────────────────────────────────────────────────────
  {
    path: 'tests/fixtures/valid/zones/test_zone.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Valid zone fixture used by arpg_content_check unit tests.',
    content: `(
    content_version: 1,
    id: "zone.test_arena",
    display_name: "Test Arena",
)
`,
  },
  {
    path: 'tests/fixtures/invalid_duplicate/zones/duplicate_a.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Duplicate ID fixture (first occurrence).',
    content: `(
    content_version: 1,
    id: "zone.shared_crypt",
    display_name: "Shared Crypt A",
)
`,
  },
  {
    path: 'tests/fixtures/invalid_duplicate/zones/duplicate_b.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Duplicate ID fixture (conflicting occurrence).',
    content: `(
    content_version: 1,
    id: "zone.shared_crypt",
    display_name: "Shared Crypt B",
)
`,
  },
  {
    path: 'tests/fixtures/invalid_version/zones/bad_version.ron',
    category: 'fixtures',
    language: 'ron',
    summary: 'Unsupported schema version fixture for regression tests.',
    content: `(
    content_version: 99,
    id: "zone.future_vault",
    display_name: "Future Vault",
)
`,
  },

  // ── Documentation & ADRs ─────────────────────────────────────────────────
  {
    path: 'docs/ARCHITECTURE.md',
    category: 'docs',
    language: 'markdown',
    summary: 'Crate dependency graph, coordinate conventions, ECS plugin boundaries, and rendering target.',
    content: `# Project ARPG — Technical Architecture

## 1. Crate Dependency Graph

\`\`\`text
arpg_app
  ├── arpg_domain
  └── arpg_content ──▶ arpg_domain

arpg_content_check
  └── arpg_content ──▶ arpg_domain
\`\`\`

### Hard Rules
- \`arpg_domain\` **never** depends on Bevy or \`arpg_app\`.
- \`arpg_content\` **never** depends on \`arpg_app\` or executes gameplay systems.
- Only Phase 0 plugins (\`CorePlugin\`, \`CameraPlugin\`, \`WorldPlugin\`, \`InputPlugin\`) are registered.

## 2. World & Coordinate Conventions

- **Up Axis**: \`+Y\` (\`Vec3::Y\`)
- **Ground Plane**: \`XZ\` plane at \`Y = 0.0\`
- **Scale**: \`1.0\` world unit = \`1.0\` meter (reference sentinel stands ~1.8m tall)
- **Camera Projection**: Configurable narrow-FOV Perspective (\`38°\`, PoE-style parallax) or Orthographic.

## 3. Rendering & Hardware Baseline

- Target resolution: \`1920 × 1080\` at \`60 FPS\`
- Hardware budget: NVIDIA GTX 970 (4 GB VRAM)
- No path tracing / heavy post-process GI baselines; single directional shadow caster with controlled frustum.
`,
  },
  {
    path: 'docs/DEVELOPMENT_GUIDELINES.md',
    category: 'docs',
    language: 'markdown',
    summary: 'Rust 2024 conventions, error handling, testing rules, and plugin addition guide.',
    content: `# Development Guidelines

## 1. Rust & Clippy Conventions
- Rust 2024 edition with \`unsafe_code = "forbid"\`.
- Avoid \`unwrap()\` and \`expect()\` in normal execution paths; prefer \`Result\` and \`Option\` combinators.
- Document all public structs, enums, functions, and resources (\`missing_docs = "warn"\`).

## 2. How to Add a New Bevy Plugin
1. Create \`crates/arpg_app/src/plugins/<name>.rs\` defining \`pub struct <Name>Plugin;\` implementing \`Plugin\`.
2. Re-export it from \`crates/arpg_app/src/plugins/mod.rs\`.
3. Register it inside \`build_app()\` in \`crates/arpg_app/src/app.rs\`.
4. Keep pure math and game rules in \`arpg_domain\`; keep Bevy systems focused on gathering ECS components and applying domain results.

## 3. Validation Checklist
Run before every commit:
\`\`\`bash
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p arpg_content_check -- assets/data
\`\`\`
`,
  },
  {
    path: 'docs/ROADMAP.md',
    category: 'docs',
    language: 'markdown',
    summary: 'Phased milestone roadmap from Phase 0 Foundation through Phase 8 Release.',
    content: `# Project ARPG Roadmap

| Phase | Milestone | Status |
| :--- | :--- | :--- |
| **Phase 0** | Foundation (workspace, 3D scene, camera, ground click, content check) | Active Baseline |
| **Phase 1** | Player character, camera follow, and click-to-move navigation | Planned |
| **Phase 2** | Combat pipeline and first monster encounter | Planned |
| **Phase 3** | Active skills, support gems, and skill bar bindings | Planned |
| **Phase 4** | Equipment, randomized affixes, inventory, and loot drops | Planned |
| **Phase 5** | Character progression and passive skill tree | Planned |
| **Phase 6** | Connected handcrafted zones and campaign flow | Planned |
| **Phase 7** | Boss encounters, crafting bench, and endgame loop | Planned |
| **Phase 8** | Polish, GTX 970 profiling, and release packaging | Planned |
`,
  },
  {
    path: 'docs/GAME_DESIGN.md',
    category: 'docs',
    language: 'markdown',
    summary: 'High-level dark-fantasy ARPG design pillars aligned with the approved baseline.',
    content: `# Game Design Overview

## Core Pillars
- **Realistic Dark Fantasy**: Grounded obsidian stonework, iron, and atmospheric lighting.
- **Tactical Isometric Control**: Fixed-angle 3D perspective with crisp click-to-move intent and targeted actions.
- **Composable Character Depth**: Attributes (Strength, Dexterity, Intelligence), active skill + support gem combinations, and central stat aggregation.
- **Data-Driven Content**: All classes, skills, affixes, monsters, and zones authored as validated RON definitions.
`,
  },
  {
    path: 'docs/PROJECT_SPECIFICATION.md',
    category: 'docs',
    language: 'markdown',
    summary: 'Approved Phase 0 technical baseline summary.',
    content: `# Project ARPG — Approved Baseline Specification

- **Engine**: Bevy \`=0.20.1\`
- **Language**: Rust \`2024\` edition
- **Data Definitions**: Strongly typed RON (\`arpg_content\`)
- **Save Format (Future)**: Versioned JSON DTOs (separate from ECS world)
- **Physics (Future)**: Deferred to Phase 1/2 (evaluate Avian3D 0.8)
`,
  },
  {
    path: 'docs/decisions/ADR-001-rust-bevy.md',
    category: 'docs',
    language: 'markdown',
    summary: 'ADR-001: Rationale for Rust 2024 and pinned Bevy 0.20.1.',
    content: `# ADR-001: Rust 2024 and Bevy 0.20.1

## Status
Accepted

## Decision
Use Rust (2024 edition) with Bevy pinned strictly to \`=0.20.1\` in the workspace manifest.

## Rationale
- ECS architecture maps cleanly onto ARPG entities, modifiers, and deterministic combat systems.
- Exact version pinning prevents surprise breaking API shifts mid-milestone.
`,
  },
  {
    path: 'docs/decisions/ADR-002-workspace-structure.md',
    category: 'docs',
    language: 'markdown',
    summary: 'ADR-002: Four-crate workspace separation between domain, content, CLI validator, and Bevy client.',
    content: `# ADR-002: Four-Crate Workspace Structure

## Status
Accepted

## Decision
Organize the workspace into \`arpg_domain\`, \`arpg_content\`, \`arpg_content_check\`, and \`arpg_app\`.

## Rationale
- Isolating \`arpg_domain\` from Bevy guarantees fast unit-test compilation and prevents rendering leakage into game math.
- Separating \`arpg_content_check\` allows headless CI content verification without linking graphics dependencies.
`,
  },
  {
    path: 'docs/decisions/ADR-003-data-driven-content.md',
    category: 'docs',
    language: 'markdown',
    summary: 'ADR-003: RON content definitions with namespace.name stable identifiers.',
    content: `# ADR-003: Data-Driven RON Content & Stable IDs

## Status
Accepted

## Decision
Author game definitions in RON deserialized into strongly typed Rust structs with validated \`namespace.identifier\` string IDs (e.g., \`zone.forgotten_ruins\`).

## Rationale
- RON provides readable Rust-native syntax with comments and trailing commas.
- Separating schema-versioned RON definitions from JSON save DTOs keeps content iteration safe.
`,
  },
  {
    path: 'docs/decisions/ADR-004-click-to-move.md',
    category: 'docs',
    language: 'markdown',
    summary: 'ADR-004: Ray-plane ground picking in Phase 0 before Phase 1 navigation graph evaluation.',
    content: `# ADR-004: Click-to-Move Input Foundation

## Status
Accepted

## Decision
In Phase 0, generate a camera ray via \`Camera::viewport_to_world\` and intersect the \`Y = 0\` \`InfinitePlane3d\` after \`TransformSystems::Propagate\`, emitting \`GroundClickMessage\`.

## Rationale
- Validates cursor-to-world accuracy and camera framing before introducing pathfinding or Avian3D physics in Phase 1.
`,
  },
  {
    path: 'docs/milestones/PHASE-0.md',
    category: 'docs',
    language: 'markdown',
    summary: 'Phase 0 completion checklist and verification commands.',
    content: `# Milestone: Phase 0 — Foundation

## Acceptance Checklist
- [x] Four-crate Cargo workspace configured with Rust 2024 & Bevy \`=0.20.1\`
- [x] \`arpg_domain\` compiles and passes tests with zero Bevy dependencies
- [x] \`arpg_content\` deserializes and validates RON definitions (version, namespace, duplicates)
- [x] \`arpg_content_check\` CLI exits non-zero on validation errors
- [x] \`arpg_app\` launches 3D window with fixed-angle isometric camera, ground plane, lighting, and origin markers
- [x] Left-clicking ground raycasts to world coordinates and updates the click marker

## Verification Commands
\`\`\`bash
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p arpg_content_check -- assets/data
\`\`\`
`,
  },
  {
    path: '.github/workflows/ci.yml',
    category: 'root',
    language: 'yaml',
    summary: 'Optional GitHub Actions CI workflow for formatting, unit tests, clippy, and RON checks.',
    content: `name: CI

on:
  push:
    branches: [main]
  pull_request:

jobs:
  validate:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - name: Install Linux Bevy dependencies
        run: |
          sudo apt-get update
          sudo apt-get install -y g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev
      - run: cargo fmt --all --check
      - run: cargo check --workspace
      - run: cargo test --workspace
      - run: cargo clippy --workspace --all-targets
      - run: cargo run -p arpg_content_check -- assets/data
`,
  },
];
