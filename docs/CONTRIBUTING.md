# Contribution and AI-Assisted Development Guide

This project may be developed with Google AI Studio and other coding assistants. These tools are implementation aids; they do not override the source of truth.

## 1. Before making changes

Read, in order:
1. `README.md`
2. `docs/PROJECT_CHARTER.md`
3. The relevant sections of `docs/GAME_DESIGN.md` and `docs/ARCHITECTURE.md`
4. `docs/DECISIONS.md`
5. The active phase specification
6. `docs/DEFINITION_OF_DONE.md`

Inspect the current repository before editing. Do not assume a generated scaffold matches the current branch.

## 2. Instruction hierarchy

When instructions conflict, use this order:
1. Explicit, current user direction.
2. Accepted decisions in `docs/DECISIONS.md`.
3. Project charter and architecture.
4. Current phase specification.
5. Roadmap and design baseline.
6. Existing implementation and generated templates.

If the conflict cannot be resolved without changing an accepted decision, stop and ask for approval. Do not silently reinterpret requirements.

## 3. AI implementation rules

Every implementation prompt should state:
- Repository root and target application (`/` workbench or `/game` runtime).
- Active phase and allowed scope.
- Relevant source-of-truth documents.
- Explicit exclusions.
- Acceptance criteria and exact validation commands.
- Requirement to inspect before editing and summarize changed files.
- Requirement not to overwrite unrelated files or generate fake success reports.

AI tools must not:
- Move or replace the root workbench to create a Rust project.
- Place Rust workspace files at repository root.
- Treat Three.js prototype code as production game runtime.
- Add unapproved gameplay features from future phases.
- Change approved decisions without updating the decision log and requesting approval where required.
- Claim a build, test, or manual check passed unless it was actually run.

## 4. Workbench and export safety

The workbench's generated Rust scaffold/export must place game files beneath `game/`. It must not overwrite root `package.json`, Vite configuration, React source, or project-wide documentation.

Do not blindly unzip generated output over the repository. Inspect archive paths first and confirm that generated files target only intended locations. Maintain both Node and Rust ignore rules in the root `.gitignore` without removing existing rules.

## 5. Change hygiene

- Keep changes focused and reviewable.
- Update documentation in the same change as material behavior or architecture changes.
- Keep generated templates synchronized with canonical source files; avoid maintaining two divergent copies of the same specification.
- Include test evidence and known limitations in the completion report.
