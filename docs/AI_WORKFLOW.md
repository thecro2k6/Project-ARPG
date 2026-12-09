# AI-Assisted Implementation Workflow

This document is the reusable operating contract for Google AI Studio or another coding assistant working in this repository.

## Required context

Before editing, inspect the repository and read:
- `README.md`
- `docs/PROJECT_CHARTER.md`
- `docs/ARCHITECTURE.md`
- `docs/DECISIONS.md`
- `docs/DEFINITION_OF_DONE.md`
- The active phase specification

The repository root is the existing React/TypeScript/Vite/Three.js workbench. The Rust/Bevy game belongs under `/game`. Never move the workbench or put Cargo workspace files at repository root.

## Copy/paste implementation prompt

```text
You are implementing Project ARPG. Treat the checked-in project documentation as the source of truth.

First inspect the repository and read README.md, docs/PROJECT_CHARTER.md,
docs/ARCHITECTURE.md, docs/DECISIONS.md, docs/DEFINITION_OF_DONE.md,
and the active phase specification.

TARGET:
[Specify the exact application and directory, e.g. the Rust game under /game.]

ACTIVE PHASE:
[Specify phase number and title.]

TASK:
[Describe the bounded task.]

ALLOWED SCOPE:
[List only the systems and files this task may change.]

EXPLICIT EXCLUSIONS:
[List systems that must not be implemented.]

ACCEPTANCE CRITERIA:
[Copy the relevant observable criteria from the phase specification.]

VALIDATION:
[Run the exact commands required by the phase specification and Definition of Done.]

RULES:
- Inspect before editing; preserve unrelated existing files and behavior.
- Do not invent or silently change approved product or architecture decisions.
- If documentation conflicts, stop and report the conflict rather than guessing.
- Do not implement future-phase features or speculative abstractions.
- Do not hold implementation of the active phase or a sufficiently specified next phase solely because validation requires a local PC. Record PC-only checks as pending, continue source work, and never report them as passed.
- Do not claim tests/builds/manual checks passed unless you actually ran them.
- Keep the root workbench separate from the /game Rust workspace.
- Update affected documentation and the decision log when an approved decision changes.
- Do not leave placeholders or mocks presented as finished behavior.

FINAL REPORT:
Summarize behavior delivered, files changed, exact commands and results,
manual checks performed, known limitations, and documentation updated.
Clearly mark anything not run or not verified.
```

## Phase-specific rule

For Phase 0, implement only the Rust/Bevy foundation described in
[Phase 0 Specification](phase-0/PHASE_0_SPEC.md). In particular, do not add
player movement, combat, enemies, skills, inventory, loot, or progression.

## Synchronization rule

The docs in this repository are canonical. If the workbench contains embedded
copies of Rust files or specifications for ZIP export, treat those as generated
templates. Keep them synchronized with canonical source files and make sure
exports target `game/`; do not create a second independent source of truth.
