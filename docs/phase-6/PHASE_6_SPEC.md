# Phase 6 Specification — Zones and Campaign Loop

**Status:** Substantial source implementation present; R-032 remains partially open due to the player-spawn fail-closed gap (R-038). Rust/native acceptance validation pending (see `docs/PROJECT_STATUS.md` and `docs/AUDIT_FINDINGS.md`).  
**Authoritative runtime:** `/game` (Rust `1.97.1`, Bevy `=0.20.1`, Pure-domain logic in `arpg_domain`, RON schemas & strict validation in `arpg_content`)  
**Governing decisions:** `ADR-005`, `ADR-009`, `ADR-010`, `ADR-P028` through `ADR-P034`

---

## 1. Objective & Scope

Phase 6 transforms Project ARPG from a single-courtyard combat/gear/progression slice into a connected multi-zone campaign vertical slice. The player can explore three handcrafted connected zones, complete data-driven campaign objectives with idempotent rewards, unlock gated zone transitions, revisit earlier zones without enemy/XP/loot duplication, activate checkpoints, recover from death at the active checkpoint across zones, and persist full campaign state in `SaveFileV4`.

### Explicitly In Scope
1. **Connected Multi-Zone World (`campaign.ashen_march`):**
   - `zone.phase0_test_ground` (`"Ashen Courtyard"`, starting zone)
   - `zone.forgotten_ruins` (`"Forgotten Ruins"`, combat/exploration zone)
   - `zone.obsidian_sanctum` (`"Obsidian Sanctum"`, climax objective/progression zone with return path and unlockable courtyard shortcut)
2. **Deterministic Explicit Zone Transitions (`[E]` / HUD button):**
   - Interactive proximity transitions with optional objective locks.
   - Atomic zone swap: despawns all `ZoneScopedEntity` entities, rebuilds `NavWorld` for destination zone bounds/obstacles, spawns destination environment & uncleared encounters, snaps player and camera to authored `arrival_point`, and resets stale navigation/action/target/evade/pickup states.
3. **Zone Revisits Without Duplication:**
   - Cleared encounters (`cleared_encounters`), defeated spawns (`paid_enemy_xp`), and claimed milestone rewards (`consumed_rewards`) never re-spawn or pay twice across revisits or save reloads.
   - Reconcile encounter completion against the durable paid-spawn ledger after startup/load. If every authored spawn is paid but the encounter-clear event was not recorded, apply the clear event once and grant only rewards not already in `consumed_rewards`.
4. **Data-Driven Campaign Objectives DAG (`assets/data/objectives/*.ron`):**
   - Pure-domain `ObjectiveDefinition` / `ObjectiveStatus` (`NotStarted`, `Active`, `Completed`), prerequisite DAG, event-driven completion (`ZoneEntered`, `EnemySpawnDefeated`, `EncounterCleared`, `LocationReached`, `CheckpointActivated`), and idempotent reward grants.
5. **Checkpoints & Death Recovery (`[E]` activate, `[R]` / UI button respawn):**
   - Walkable zone checkpoints persisted as `active_checkpoint`.
   - Death recovery switches to the active checkpoint's zone if necessary, places the player at the checkpoint, snaps camera, restores HP to 100%, clears dead/combat/action states, and resets living enemies while preserving inventory, gear, progression, objectives, cleared encounters, and consumed rewards.
6. **`SaveFileV4` (`SAVE_SCHEMA_VERSION = 4`) & Migrations:**
   - Persists `SavedCampaignState` alongside all `SaveFileV3` data.
   - Explicit `V1 -> V2 -> V3 -> V4`, `V2 -> V3 -> V4`, and `V3 -> V4` migrations.
   - Cross-zone validation against `CampaignCatalog` + destination zone `NavGrid2d` before mutating runtime state.
7. **Minimal Campaign HUD & Prompts:**
   - Compact top-right Campaign HUD (respecting `UiInputCapture`) showing Active Zone, Active Objective, Active Checkpoint, interactive `[E]` prompt button (or lock reason), `[R]` Respawn button while dead, and status updates.

### Explicitly Out of Scope
- Seamless open-world streaming, procedural dungeons, multiplayer/co-op, NPC dialogue/quest logs, vendors/economy/crafting, bosses beyond the authored encounter slice, endgame/replay maps, character classes/ascendancies, skill/support gems, WASD/controller movement, production art/audio/cinematics.

---

## 2. Domain Architecture (`arpg_domain`)

### 2.1 Strongly Typed Identifiers (`arpg_domain::ids`)
In addition to Phase 0–5 IDs (`ZoneId`, `SkillId`, `EnemySpawnId`, `EnemyArchetypeId`, `ItemDefinitionId`, `ModId`, `LootTableId`, `PassiveNodeId`), Phase 6 adds:
- `CampaignId` (`campaign.<name>`)
- `TransitionId` (`tr.<name>`)
- `CheckpointId` (`chk.<name>`)
- `LocationTriggerId` (`loc.<name>`)
- `ObjectiveId` (`obj.<name>`)
- `EncounterId` (`enc.<name>`)
- `RewardId` (`rew.<name>`)

### 2.2 Navigation Extensions (`arpg_domain::navigation`)
- `NavGrid2d::is_world_walkable(&self, point: PlanarPoint) -> bool` — delegates to `is_world_point_clear`.
- `NavGrid2d::clamp_or_find_nearest_walkable(&self, point: PlanarPoint) -> Option<PlanarPoint>` — returns `point` when walkable, or clamps to zone bounds and finds the nearest clear walkable position within `max_click_clamp_radius` (with deterministic fallback over walkable grid cells).

### 2.4 Fail-closed runtime startup requirement

- Required authored campaign content is authoritative. A baseline catalog retained only to construct Bevy resources is never a playable fallback.
- Every system that creates or enables gameplay entities must independently respect campaign validity, including the player spawn system registered by `PlayerPlugin`. Ordering world setup before player spawning is not a substitute for a validity guard.
- When `GameCampaignCatalog::is_valid()` is false, startup must not create a `Player`, spawn enemies, accept movement/attack/pickup/interaction/respawn commands, process campaign rewards, or perform zone reloads. Diagnostic UI/logging may remain available.
- Add a headless regression test for invalid catalog startup (zero Player entities) and a positive control for valid catalog startup (exactly one Player). The guard and both cases must be executed before this requirement is considered verified.
- **Current audit finding R-038:** `PlayerPlugin::spawn_player` is independently registered on `OnEnter(AppState::InWorld)` and currently lacks the campaign validity check. This requirement is therefore not yet satisfied. The production correction is deferred until the regression test can be run test-first on a Rust-enabled host.

### 2.3 Campaign, Zone, Encounter & Objective Model (`arpg_domain::campaign`)
- **Zones & Topology:**
  - `ZoneDefinition`: `id`, `display_name`, `half_extent`, `cell_size`, `agent_radius`, `max_click_clamp_radius`, `default_entry`, `obstacles`, `transitions`, `checkpoints`, `location_triggers`, `encounters`.
  - `ZoneTransitionDef`: `id`, `display_name`, `position`, `interact_radius`, `destination_zone`, `arrival_point`, `required_objective: Option<ObjectiveId>`.
  - `CheckpointDef`: `id`, `display_name`, `position`, `interact_radius`.
  - `LocationTriggerDef`: `id`, `display_name`, `position`, `trigger_radius`.
- **Encounters:**
  - `EncounterSpawnDef`: `spawn_id: EnemySpawnId`, `archetype_id: EnemyArchetypeId`, `position: PlanarPoint`.
  - `EncounterDef`: `id: EncounterId`, `display_name`, `spawns`, `reward_id: Option<RewardId>`, `reward_xp: u32`.
  - `EncounterStatus`: `NotActivated`, `Active`, `Completed`, `PermanentlyCleared`.
- **Objectives:**
  - `ObjectiveRequirement`: `ClearEncounter(EncounterId)`, `DefeatEnemySpawn(EnemySpawnId)`, `EnterZone(ZoneId)`, `ReachLocation(LocationTriggerId)`, `ActivateCheckpoint(CheckpointId)`.
  - `ObjectiveReward`: `reward_id: RewardId`, `xp: u64`.
  - `ObjectiveStatus`: `NotStarted`, `Active`, `Completed`.
- **Strict Catalog Validation (`CampaignCatalog::new`):**
  - Rejects duplicate IDs across zones, transitions, checkpoints, location triggers, encounters, enemy spawns, objectives, and rewards.
  - Builds and caches `NavGrid2d` per zone; enforces walkability of every `default_entry`, transition `position`, destination `arrival_point`, checkpoint `position`, location trigger `position`, and enemy spawn `position`.
  - Enforces non-empty display names, valid positive radii, reachable zone graph from `starting_zone`, acyclic prerequisite DAG on objectives with no missing/self/duplicate prerequisites, and non-circular objective locks on transitions.
- **Runtime State (`CampaignRuntimeState`):**
  - Tracks `current_zone`, `active_checkpoint`, `visited_zones`, `active_objectives`, `completed_objectives`, `cleared_encounters`, `consumed_rewards`.
  - `apply_event(&mut self, event: CampaignEvent, catalog: &CampaignCatalog) -> CampaignEventOutcome`: marks encounter clears, activates eligible objectives, completes matching active objectives, grants idempotent rewards once per `RewardId`, and returns granted XP + newly activated/completed objective lists.
  - `compute_death_recovery(&self, catalog: &CampaignCatalog) -> DeathRecoveryTarget`: resolves active checkpoint's zone and coordinates (or `starting_zone`'s `default_entry` when no checkpoint is active).

---

## 3. Content Schemas & Authored Campaign (`arpg_content`)

- `ZoneMetadata` adds `#[serde(default)] pub layout: Option<ZoneLayoutContent>`. When `campaigns/*.ron` is present, every referenced zone must provide a valid `layout` (zero silent fallback).
- Added `ObjectiveContentDefinition` (`assets/data/objectives/*.ron`) and `CampaignContentDefinition` (`assets/data/campaigns/*.ron`).
- `validate_bundle` enforces schema versions, non-empty display names, global unique IDs, enemy archetype existence for every `EncounterSpawnDef`, and full `CampaignCatalog::new` structural/walkability/DAG/reachability validation.

### Authored Vertical Slice (`game/assets/data/`)
1. **Campaign (`campaigns/ashen_march.ron`):**
   - `id: "campaign.ashen_march"`, `starting_zone: "zone.phase0_test_ground"`, `starting_checkpoint: Some("chk.courtyard_brazier")`.
2. **Zone 1 — `zone.phase0_test_ground` ("Ashen Courtyard"):**
   - Half-extent `32.0 m`, preserves central plinth `(0,0,r=1.35)` and 4 pillars `(±7.5, ±7.5)`, default entry `(0.0, 3.5)`.
   - Checkpoint `chk.courtyard_brazier` at `(0.0, 6.5)`.
   - Encounter `enc.courtyard_vanguard` (`spawn.courtyard_ashen_stalker` at `(-4.0, -5.5)`, `spawn.courtyard_ashen_mauler` at `(2.5, -6.0)`).
   - Transition `tr.courtyard_to_ruins` at `(0.0, -14.0)` -> `zone.forgotten_ruins` arrival `(0.0, 14.0)` (requires `obj.clear_courtyard`).
3. **Zone 2 — `zone.forgotten_ruins` ("Forgotten Ruins"):**
   - Half-extent `34.0 m`, ruined gate walls and basalt pillars, default entry `(0.0, 14.0)`.
   - Checkpoint `chk.ruins_shrine` at `(-6.0, 11.5)`.
   - Encounters: `enc.ruins_outpost` (`spawn.ruins_stalker_west`, `spawn.ruins_stalker_east`) and `enc.ruins_warden_pack` (`spawn.ruins_mauler_warden`, `spawn.ruins_stalker_escort`).
   - Transitions: `tr.ruins_to_courtyard` at `(0.0, 17.0)` -> `zone.phase0_test_ground` arrival `(0.0, -11.0)` (always open); `tr.ruins_to_sanctum` at `(0.0, -17.0)` -> `zone.obsidian_sanctum` arrival `(0.0, 13.5)` (requires `obj.break_ruins_blockade`).
4. **Zone 3 — `zone.obsidian_sanctum` ("Obsidian Sanctum"):**
   - Half-extent `28.0 m`, inner ritual pillars and sanctum altar dais, default entry `(0.0, 13.5)`.
   - Checkpoint `chk.sanctum_altar` at `(-5.5, 10.5)`.
   - Encounter `enc.sanctum_guardians` (`spawn.sanctum_mauler_keeper`, `spawn.sanctum_stalker_acolyte`).
   - Location Trigger `loc.sanctum_reliquary` at `(0.0, -9.5)` (`trigger_radius: 2.8`).
   - Transitions: `tr.sanctum_to_ruins` at `(0.0, 16.5)` -> `zone.forgotten_ruins` arrival `(0.0, -14.0)`; `tr.sanctum_to_courtyard` shortcut at `(9.5, 11.5)` -> `zone.phase0_test_ground` arrival `(6.0, 4.5)` (requires `obj.reclaim_sanctum`).
5. **Objective DAG (`objectives/*.ron`):**
   - `obj.clear_courtyard` (root, `ClearEncounter("enc.courtyard_vanguard")`, reward `rew.courtyard_cleared` +40 XP) -> unlocks `tr.courtyard_to_ruins`.
   - `obj.enter_ruins` (prereq `obj.clear_courtyard`, `EnterZone("zone.forgotten_ruins")`, reward `rew.ruins_scouted` +30 XP).
   - `obj.break_ruins_blockade` (prereq `obj.enter_ruins`, `ClearEncounter("enc.ruins_warden_pack")`, reward `rew.ruins_blockade_broken` +80 XP) -> unlocks `tr.ruins_to_sanctum`.
   - `obj.reclaim_sanctum` (prereq `obj.break_ruins_blockade`, `ReachLocation("loc.sanctum_reliquary")`, reward `rew.sanctum_reclaimed` +150 XP) -> unlocks `tr.sanctum_to_courtyard`.

---

## 4. Persistence Contract (`SaveFileV4`)

`arpg_domain::save::SAVE_SCHEMA_VERSION = 4`.
- Adds `SavedCampaignState` (`current_zone`, `active_checkpoint`, `visited_zones`, `active_objectives`, `completed_objectives`, `cleared_encounters`, `consumed_rewards`) to `SaveFileV4`.
- Retains explicit DTOs & migrations: `SaveFileV1 -> SaveFileV2 -> SaveFileV3 -> SaveFileV4`, `V2 -> V3 -> V4`, and `V3 -> V4`.
- Validation ensures unknown/corrupt future schemas, unknown zones, unknown checkpoints, invalid objective DAG state, unknown encounters/rewards, or unwalkable `player_position` in `current_zone` fail atomically without mutating live ECS or campaign state.
- Atomic staged write (`write_save_atomically`) is preserved.
- **Ground-loot policy (ADR-P035):** Uncollected `WorldPickup` entities are intentionally transient and are not serialized. They are forfeited when leaving a zone, loading a save, or performing cross-zone checkpoint recovery. The runtime must tell the player when saving excludes unclaimed drops and when a zone reload discards them. Collected inventory items remain fully persistent. This is an explicit trade-off; do not imply unclaimed loot survives a zone or application reload.

---

## 5. Runtime Integration (`arpg_app`)

- `CampaignPlugin` manages `GameCampaignCatalog`, `CampaignRuntime`, `ZoneScopedEntity`, `ZoneInteractRequest`, `RespawnAtCheckpointRequest`, and the minimal top-right Campaign HUD (`UiBlockerNode`).
- **Fail-closed content rule:** if the required authored campaign bundle is missing, malformed, or invalid, initial zone setup, world input, enemy spawning, campaign tracking/interactions, zone reloads, and save/load must be disabled. A built-in baseline may exist only as an inert resource-construction placeholder and must never be used for gameplay when loading fails.
- `ActionBindings` adds `interact_key: KeyCode::KeyE` and `respawn_key: KeyCode::KeyR`.
- `GameplaySet::Input` reads `nav_world.half_extent()` rather than a hardcoded extent constant so zones of varying sizes support accurate ground clicks and cursor aim.
- Saving (`[F5]`) writes `SaveFileV4`; Loading (`[F9]`) validates against `GameCampaignCatalog` + `GameItemCatalog` + `GamePassiveCatalog`, swaps/reloads the destination zone atomically, places player and camera cleanly, and clears transient `WorldPickup`s.


## 6.1 Audit corrections (2026-12-10)

- Populated the campaign manifest, all four objective definitions, and all three zone layouts; repaired the valid content-check fixture's zone/campaign/objective files.
- Runtime campaign entry points reject missing/invalid authored campaign content. The built-in baseline is retained only as an inert resource-construction placeholder.
- Encounter state is reconciled against `PaidEnemyXpLedger` after startup/load so a fully defeated encounter cannot remain incomplete because its final clear event was not saved. Domain regression tests cover partial paid sets, full completion, and idempotent repeat reconciliation (source added; execution pending).
- Ground drops follow ADR-P035: unclaimed drops are forfeited on zone departure, save load, or cross-zone recovery; the player receives a status warning. This does not provide persistent world-drop recovery.
- Cargo/content validation and native checks remain **NOT RUN**; RON syntax and runtime behavior still require local verification. R-038 must be closed with a test-first player-spawn guard before Phase 6 can be considered implementation-complete.


## 12. Audit addendum — fail-closed player creation (2026-12-10)

Static review confirmed that world setup, input, enemy spawning, campaign tracking, interactions, zone reloads, and save/load reject an invalid campaign catalog. However, `PlayerPlugin` independently registers `spawn_player` on `OnEnter(AppState::InWorld)`, and that system currently has no `GameCampaignCatalog` guard. The player can therefore still be created when authored campaign content is invalid. This is tracked as **R-038 (High)** in `docs/AUDIT_FINDINGS.md`.

Required closure: add a headless invalid-catalog startup regression test, observe it fail, add the guard, observe it pass, and run the workspace suite. This correction was not applied in the static-only environment because neither `cargo` nor `rustc` is installed. Phase 6 remains In Progress and unaccepted.
