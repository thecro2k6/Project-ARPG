# AI-Assisted Implementation Workflow

This is the operating contract for Google AI Studio and other coding assistants contributing to Project ARPG.

## Required context

Before editing, inspect the repository and read README.md, docs/PROJECT_CHARTER.md, docs/GAME_DESIGN.md, docs/ARCHITECTURE.md, docs/DECISIONS.md, docs/GODOT_MIGRATION_PLAN.md, docs/ART_DIRECTION.md, docs/DEFINITION_OF_DONE.md, and the active migration/gameplay specification.

## Target and boundaries

- Target engine: Godot 4.7 (latest compatible stable 4.7 patch).
- Language: GDScript 2.0, statically typed by default.
- Do not use Godot .NET/C#.
- New runtime work belongs in the Godot project directory established by M0 (planned /godot; inspect before assuming it exists).
- /game is the legacy Rust/Bevy reference implementation. Do not add new primary game features there.
- The root React/TypeScript/Vite/Three.js workbench is separate and its future disposition remains undecided. Do not merge it into the Godot runtime or delete it.
- AssetGen is a separate engine-neutral utility. Do not duplicate its generation/transfer/provenance implementation or make the game depend on it at runtime.

## Implementation rules

- Read the relevant existing phase specification and port its gameplay contracts; translate engine-specific instructions instead of copying Bevy/Rust APIs.
- Use static typing, explicit return types and typed collections. Avoid dynamic Variant flows unless justified and validated.
- Keep deterministic domain logic independent of scene-tree ordering, physics callback order, wall-clock time and transient Node instance IDs.
- Prefer Resources for authored content and stable IDs for persistent references.
- Validate required content and fail closed with actionable diagnostics; no silent fallback to placeholder gameplay.
- Persist explicit versioned DTOs, never a scene-tree dump. Test migrations and failure atomicity.
- Keep scenes focused and scripts cohesive. Use signals for decoupled notifications, not hidden state mutation.
- Avoid speculative frameworks, dependencies, global managers and premature abstractions.
- Preserve the warm-fantasy, stylized hand-painted 3D art direction and GTX 970 performance constraint.
- Do not copy proprietary assets, names, lore, UI, or implementation details from other games.
- Do not invent licenses or assume generated model outputs are unrestricted. Maintain per-asset provenance and license records.

## Copy/paste implementation prompt

You are implementing Project ARPG. The checked-in documentation is the source of truth.

First inspect the repository. Read README.md, docs/PROJECT_CHARTER.md, docs/GAME_DESIGN.md, docs/ARCHITECTURE.md, docs/DECISIONS.md, docs/GODOT_MIGRATION_PLAN.md, docs/ART_DIRECTION.md, docs/DEFINITION_OF_DONE.md, and the active specification.

TARGET:
Godot 4.7 GDScript project. Do not use .NET/C#.

ACTIVE MILESTONE:
[Specify M0-M10 and exact scope.]

TASK:
[Describe the bounded task.]

ALLOWED SCOPE:
[List only the systems and files this task may change.]

EXPLICIT EXCLUSIONS:
[List systems that must not be implemented.]

ACCEPTANCE CRITERIA:
[Copy observable criteria from the active specification and migration ledger.]

VALIDATION:
Run the exact Godot headless/editor/test commands documented by the repository. Run native visual checks when available. Record commands and actual output.

RULES:
- Inspect before editing; preserve unrelated existing files and behavior.
- Treat the Rust implementation as reference behavior, not the target runtime.
- Translate gameplay contracts idiomatically; do not mechanically port ECS patterns.
- Do not invent or silently change product, gameplay, engine or art decisions.
- If documentation conflicts, stop and report the conflict rather than guessing.
- Do not hold source implementation solely because a local PC check is unavailable.
- Never report tests/builds/manual checks as passed unless actually executed.
- Keep the workbench separate and do not duplicate AssetGen.
- Update affected documentation and migration ledger in the same change.
- Do not leave placeholders or mocks presented as finished behavior.

FINAL REPORT:
Summarize behavior delivered, files changed, exact commands and results, manual checks performed, known limitations and documentation updated. Clearly mark anything not run or not verified.

## Validation discipline

Godot-specific commands and test framework are to be pinned during M0 after checking the installed engine version. Do not guess command-line flags or introduce a testing framework without recording the choice. Headless tests supplement, but do not replace, native visual/manual checks for camera, lighting, animation, collision and complete gameplay.

## Collaboration

- One integration owner controls the canonical branch and resolves conflicts.
- Parallel agents must work on isolated branches/worktrees or clearly separated file ownership.
- Never have multiple agents edit the same working tree or shared files concurrently.
- Give each agent bounded tasks with explicit inputs, outputs and acceptance criteria.
- Keep accepted project work on main unless the user explicitly changes branch policy.
