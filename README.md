# Project ARPG

Project ARPG is a single-player, fully 3D action role-playing game with a **warm-fantasy, stylized hand-painted 3D** identity and fixed-angle isometric presentation.

**Target runtime:** Godot 4.7.2 Standard  
**Primary language:** statically typed GDScript 2.0  
**Target hardware reference:** GTX 970 4 GB VRAM / 16 GB RAM; provisional 1080p/60 FPS target.

The project is built around responsive skill-led combat, meaningful character builds, itemization, handcrafted exploration, and replayable progression.

## Project direction

- Engine/language: Godot 4.7.2 Standard + GDScript 2.0. Godot .NET/C# is not the target.
- Visual identity: warm fantasy, stylized hand-painted 3D. See docs/ART_DIRECTION.md.
- Camera: fixed-angle isometric-style 3D; final projection and settings are benchmarked.
- Gameplay: single-player, click-to-move baseline, explicit player-issued combat actions.
- Asset interchange: Blender to GLB/glTF. ComfyUI-assisted concept/texture work is optional and subject to model/node licensing.
- AssetGen remains a separate engine-neutral tool. Project ARPG owns its own art direction, asset specifications, approvals and asset register; the game does not depend on AssetGen at runtime.

## Migration state

The primary runtime is Godot 4.7.2 Standard + statically typed GDScript 2.0 under `godot/`. The former Rust/Bevy gameplay domain, authored-content behavior, application gameplay systems and Phase 0–7 feature set have been ported into the Godot runtime through the M9 boss/crafting/replay slice. The Rust workspace under `game/` is retained temporarily as a read-only migration reference; Rust RON persistence/import is explicitly out of scope. Do not implement new primary game features in Rust.

Automated Godot verification currently passes: 225 core/persistence, 56 navigation, 56 combat, 66 action, 103 item, 59 progression, 78 campaign, 30 save/runtime and 63 boss/crafting/replay assertions; integrated scene smoke tests, editor import, headless startup and `git diff --check` also pass. Native GTX 970 captures and the latest user-reported runtime screenshot show the benchmark at 100 FPS (the apparent 100 FPS ceiling); this is positive native performance evidence, not yet a sustained 1080p certification. Native gameplay acceptance is still blocked by a post-transition movement failure and a save/load crash after transition. See `docs/PROJECT_STATUS.md` and `docs/MIGRATION_LEDGER.md` for the acceptance findings and remaining gates.

The root React/TypeScript/Vite/Three.js workbench remains separate. Its long-term retention, integration or removal is not yet decided.

## Start here

1. docs/PROJECT_CHARTER.md
2. docs/GAME_DESIGN.md
3. docs/ARCHITECTURE.md
4. docs/DECISIONS.md
5. docs/GODOT_MIGRATION_PLAN.md
6. docs/MIGRATION_LEDGER.md
7. docs/ART_DIRECTION.md
8. docs/ROADMAP.md
9. docs/DEFINITION_OF_DONE.md
10. docs/AI_WORKFLOW.md
11. docs/GODOT_PROJECT_STRUCTURE.md

## Repository map

- LICENSE
- docs/ — product, design, architecture and migration source of truth
- game/ — legacy Rust/Bevy source and RON content; temporary read-only parity reference pending explicit archival/removal approval
- src/ — existing React/TypeScript/Three.js workbench; disposition open
- godot/ — primary Godot 4.7.2 Standard GDScript runtime, authored Resources, scenes and tests

## Licence

**Project ARPG is source-available, not open-source under an OSI-approved licence.** The repository is licensed under the custom Project ARPG Non-Commercial Attribution and Modification Notice Licence (LICENSE).

- Private, personal, educational, research and other strictly non-commercial use is permitted subject to the licence.
- Non-commercial forks and implementations must credit Project ARPG, link to this original repository and explicitly disclose modifications.
- Commercial use is not permitted without prior, express written approval from the copyright holder. Any commercial fee and terms must be agreed separately in writing.
- Third-party dependencies, models, nodes, generated assets and other materials remain subject to their own licences and terms.
- Historical MIT/Apache-2.0 rights granted under earlier Rust workspace revisions are not retroactively revoked; see section 10 of LICENSE.

## Source-of-truth rules

- Product, engine, language and art direction decisions are recorded in docs/DECISIONS.md.
- Gameplay requirements are defined in the design baseline and phase specifications, translated to Godot before implementation.
- Godot is the sole primary runtime target. Rust source is temporary read-only reference material; Rust RON persistence/import is not required.
- The workbench is not a runtime dependency.
- Update affected documentation and the migration ledger with implementation changes.
- Never claim validation passed unless the exact check was executed.

## Development

Use the Godot editor and commands in `godot/README.md` and `godot/tests/README.md`. Do not use Cargo as the target game build workflow. Legacy Rust tests are not Godot acceptance evidence. Native interaction, target-hardware profiling and export verification remain separate acceptance gates.
