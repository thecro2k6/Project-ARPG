# Godot Migration Ledger

**Status:** M0, M1 and M2 accepted; M3 navigation and world traversal is in progress.

**Last updated:** 2026-12-17

This ledger tracks porting from the former Rust/Bevy implementation to Godot 4.7.2 Standard/GDScript. Legacy source is a reference only. Status changes require evidence.

## Engine baseline

- Implementation and validation baseline: Godot 4.7.2 Standard.
- Language: statically typed GDScript 2.0.
- Godot .NET/C# and .NET runtime dependencies: excluded.
- Godot 4.8 Standard: possible near-completion upgrade evaluation only, behind a separate-branch compatibility and full-regression gate.

| Legacy area | Required behavior | Godot target | Automated evidence | Manual evidence | Status |
|---|---|---|---|---|---|
| M0 bootstrap | Godot project, scene/input conventions, typed GDScript standards, headless validation and migration controls | `godot/project.godot`, startup scene, scripts/resources/assets/tests layout | Godot 4.7.2 editor scan; 50 assertions; native Vulkan 1.4 / Forward+ runtime exit 0 on GTX 970; clean 1280×720 engine viewport capture at `docs/evidence/m0-godot-4.7.2-gtx970.png` | Native editor opened the project and loaded `main.tscn`; GPU viewport capture reviewed. Headless dummy renderer still emits a material diagnostic, not reproduced natively. | Accepted — 2026-12-15 |
| M2 domain/content/persistence foundation | Strict stable IDs, versioned authored-content headers, fail-closed catalogs, duplicate detection, deterministic diagnostics, Rust-compatible SplitMix64/encounter seed derivation, typed gameplay save payload and catalog-backed detached restore preparation | `godot/scripts/domain/content_id.gd`, `content_definition.gd`, `content_catalog_validator.gd`, `content_catalog.gd`, `content_graph_validator.gd`, `content_registry.gd`, `content_resource_loader.gd`, `deterministic_rng.gd`, `save_document.gd`, `save_game_state.gd`, `save_game_state_validator.gd`, `save_restore_builder.gd`, `save_restore_candidate.gd`, `save_runtime_state.gd`, `saved_inventory_slot.gd`, `saved_equipment_state.gd`, `saved_campaign_state.gd`, `saved_replay_state.gd`, `saved_replay_run.gd`, `save_codec.gd`, `save_migrator.gd`, `save_store.gd`, `unsigned_64_codec.gd`, plus item/modifier/skill/passive/enemy/zone/encounter/objective/reward/campaign/loot/recipe/boss/boss-attack/transition/checkpoint/location-trigger Resources | 50 baseline assertions at M0 acceptance; current combined runner passes 224 assertions covering typed payload validation, authored graph references/DAGs, detached restore preparation, revision-checked transactional restore, save envelope/migrations and typed file-store behavior | Seventeen authored Resource families, deterministic Resource-file discovery and cross-catalog validation are implemented, including boss/attack and transition/checkpoint/location-trigger definitions; scene/runtime projection integration remains pending; campaign/replay and inventory/equipment save payloads now use typed nested DTOs | Accepted — user acceptance recorded 2026-12-16; Godot-native save lineage; Rust RON import explicitly excluded; candidate preparation is detached; live domain state changes only at the revision-checked commit boundary |
| Project foundation / Phase 0 | 3D scene, ground picking, camera and basic interaction | M1 benchmark scene plus M3 ground projection/camera follow | M1/M3 scene smoke verifies camera ray projection, movement and camera bounds | Native mouse click and camera framing review pending | In Progress — ground projection and camera integration delivered in M3 |
| Navigation / Phase 1 | Cursor-directed click-to-move, held retargeting, deterministic grid A*, obstacle inflation, no corner cutting, path smoothing, scalar movement kinematics, zone bounds and edge-clamped camera follow | `nav_grid_2d.gd`, `planar_movement_state.gd`, `zone_navigation_definition.gd`, `zone_definition.gd`, authored `benchmark_meadow_zone.tres` and navigation resource, `benchmark_forest.gd` | M3 navigation suite: 53 assertions, 0 failures; M1/M3 scene smoke: 0 failures; M2 regression: 224 assertions, 0 failures; Godot 4.7.2 editor import and headless startup pass | Native mouse picking/held retarget, obstacle clearance and camera framing require live GTX 970 playtest and user review | In Progress — first implementation slice delivered 2026-12-17 |
| Combat / Phase 2 | Health, damage, target selection, enemy lifecycle and feedback | Combat domain + player/enemy scenes | Domain and integration tests | Combat loop and hit/death feedback | Not started |
| Skills / Phase 3 | Explicit actions, spatial targeting, evade, telegraphs, cancellation rules | Skill resources + combat runtime | Skill/action/telegraph tests | Readable combat at target zoom | Not started |
| Items / Phase 4 | Stable instances, inventory/equipment transactions, deterministic loot, saves | Item resources + inventory UI/runtime | Transaction, loot and save tests | Pickup/equip/compare/save/load | Not started |
| Progression / Phase 5 | XP, levels, attributes, passive graph and stat aggregation | Progression domain/resources/UI | Invariant and migration tests | Level, allocate/refund/respec | Not started |
| Campaign / Phase 6 | Zones, objectives, encounters, checkpoints, death recovery | Campaign resources + zone scenes | Catalog, lifecycle and save tests | Zone traversal/revisit/recovery | Not started |
| Boss/crafting/replay / Phase 7 | Boss phases, station crafting, replay economy and idempotent rewards | Boss, crafting and replay systems/scenes | State-machine/transaction/reward tests | Boss, crafting and replay loop | Not started |
| M1 visual benchmark | Warm-fantasy isometric playable test scene, readable player/enemy and telegraph, basic melee and magical ability, procedural environment and target-hardware reference capture | `godot/scenes/world/benchmark_forest.tscn`, `godot/scripts/world/benchmark_forest.gd` | `godot/tests/benchmark_smoke.gd` checks scene composition, movement, melee, spell, 90-patch MultiMesh and grass vertex colours; 224 M2 domain/persistence assertions remain passing | User accepted the refined benchmark as adequate for the migration test runtime on 2026-12-15. Native GTX 970 captures: `docs/evidence/m1-procedural-benchmark-gtx970.png` and `docs/evidence/m1-procedural-refinement-gtx970.png`; metrics and limitations at `docs/evidence/M1_BENCHMARK_NOTES.md` | Accepted — 2026-12-15; production art and sustained performance certification explicitly deferred |

## Status definitions

- **Not started:** no Godot implementation.
- **In progress:** implementation underway; acceptance incomplete.
- **Verified:** automated checks and required manual checks pass, but broader phase acceptance may remain.
- **Accepted:** all phase exit criteria and evidence are recorded.

Do not mark legacy Rust tests as Godot migration evidence. Link Godot test output, screenshots/performance records and commits when updating statuses.
