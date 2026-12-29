# Development Roadmap

**Status:** Godot migration feature implementation complete through M9; M10 native acceptance and stabilization in progress
**Last updated:** 2026-12-29

## Current execution state

**Current milestone: M10 — Native Gameplay Acceptance and Stabilization.** M0, M1 and M2 are accepted. M3–M9 gameplay feature implementations are present and automated-test verified, but native functional acceptance is not complete.

The native GTX 970 benchmark has demonstrated approximately 100 FPS: both M1 Vulkan Forward+ captures at 1280×720 recorded 100 FPS, and the latest user-reported runtime screenshot showed the FPS pegged at 100. This is a positive observed benchmark result, likely at the current 100 FPS ceiling. It is not a sustained frametime/1% low study or a 1080p certification.

The current native acceptance blockers are player movement failing after a zone transition and a save/load attempt after transition hanging and eventually crashing the debug game session. Character attribute controls and other UI text are clipped/overflowing, and the playable environment has no anvil for native crafting acceptance. Resolve these before adding more gameplay features.

See [Godot Migration Plan](GODOT_MIGRATION_PLAN.md), [Project Status](PROJECT_STATUS.md) and [Migration Ledger](MIGRATION_LEDGER.md).

## Migration workstream

M0–M9 implementation scope is delivered in Godot 4.7.2 Standard/GDScript 2.0. Rust RON import is excluded; the legacy Rust workspace remains a temporary reference pending parity review and explicit archival/removal approval. The former Rust campaign/content has been adapted to the approved Eldermere warm-fantasy direction, so strict legacy content-ID parity is not the acceptance target.

### M10 — Native Gameplay Acceptance and Stabilization (current)
1. Diagnose and fix movement loss after zone transition.
2. Diagnose and fix save/load hang/crash after transition; test save/restore across zones and sessions.
3. Correct Character panel attribute control clipping, Passive panel text overflow and clipped control instructions.
4. Add an anvil to a playable environment and exercise the crafting flow.
5. Complete native acceptance for navigation, combat, skills, inventory/equipment/loot, progression, campaign/checkpoints, boss, crafting and Echo replay.
6. Record acceptance evidence and regressions; do not mark features accepted based on automated tests alone.

### Subsequent production gates
- **Rendering/performance:** retain the demonstrated 100 FPS GTX 970 benchmark observation; collect extended frametime/1% low data in representative scenes, certify the 1080p/60 FPS target, and compare Forward+, Mobile and Compatibility only against agreed visual criteria.
- **Vertical slice:** production-quality forest/settlement or ruin, animated hero, multiple enemies, complete encounter/quest/loot loop, polished UI, audio and atmosphere.
- **Asset pipeline:** repeatable free asset specification, generation, validation, licensing/provenance, GLB/glTF integration, optimization and acceptance.
- **World/content production:** resolve Eldermere geography and build regions/zones, quests, enemies, equipment, dungeons and bosses.
- **Release preparation:** export-target persistence, save integrity, performance, accessibility, packaging, license audit and QA.

## Migration completion rule

The feature port is implemented through M9. The Rust-to-Godot migration is not formally accepted until M10 defects are corrected and required native gameplay scenarios pass. Production-art, expanded-content and release gates are subsequent game-production work, not evidence that the gameplay feature port was never implemented.
