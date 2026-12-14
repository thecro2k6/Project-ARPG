# Project ARPG — Godot Runtime

New runtime scaffold for the approved migration to **Godot 4.7 + statically typed GDScript 2.0**.

## Current state

- Project configuration and a minimal scene hierarchy are staged.
- Startup scene: primitive-only warm-fantasy forest benchmark shell.
- No production art, gameplay systems, save system, navigation, combat, inventory or progression have been ported.
- Renderer selection is deferred pending the GTX 970 4 GB benchmark.
- No external GDScript test framework or plugin has been added.

Open this directory as a Godot project. The entry point is `project.godot`; the configured main scene is `scenes/main/main.tscn`.

The exact Godot 4.7 patch installed on the development PC must be recorded during M0. Do not claim the project has been editor-imported or run until it has actually been checked.

## Structure

- `scenes/` — runtime scene composition.
- `scripts/application/` — startup and orchestration.
- `scripts/domain/` — deterministic gameplay rules and value models.
- `scripts/gameplay/` — Godot-facing actor/system integration.
- `scripts/presentation/` — camera, UI and visual feedback.
- `resources/` — typed authored definitions and zone data.
- `assets/` — source/imported visual and audio content.
- `tests/` — automated tests and fixtures.

See `../docs/GODOT_PROJECT_STRUCTURE.md` and root `docs/` before extending this scaffold.
