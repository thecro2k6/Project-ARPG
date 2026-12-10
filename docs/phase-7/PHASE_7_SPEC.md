# Phase 7 Specification — Bosses, Crafting, and Replay

**Status:** Design baseline approved; pure-domain, authored-content, SaveFileV5 foundations, and Wayfarer's Anvil crafting station/UI are present in source. Boss and Echo replay runtime integration remain pending; native verification is outstanding.  
**Authoritative runtime:** /game (Rust 1.97.1 provisional, Bevy =0.20.1 provisional; pure rules in arpg_domain, authored RON in arpg_content).  
**Prerequisite source:** Phases 0–6. Phase 6 PC/native acceptance remains pending and must not be represented as accepted.  
**Governing decisions:** ADR-P037 through ADR-P041.

## 1. Objective

Turn the three-zone campaign slice into a replayable ARPG loop by adding:
1. One mechanically distinct, multi-phase boss encounter in the Obsidian Sanctum.
2. A deterministic, data-driven crafting station and bounded affix-upgrade recipe.
3. A repeatable boss Echo challenge with explicit entry cost, stable run identity, anti-duplication rules, and persistent results.

Integrate with existing action combat, enemy telegraphs, item/affix catalog, inventory, deterministic loot, campaign objectives, and versioned saves. Do not create parallel item, combat, or reward models.

## 2. Explicitly in scope

### 2.1 Obsidian Warden boss encounter

- Add one named boss, **The Obsidian Warden**, as the culminating encounter in zone.obsidian_sanctum.
- The boss has a stable authored boss ID and stable encounter/spawn identity. It must not be represented as an ordinary enemy with only inflated health/damage.
- Implement a dedicated deterministic boss state machine in the pure domain layer:
  - Dormant
  - Engaging
  - PhaseOne
  - PhaseTransition
  - PhaseTwo
  - PhaseThree
  - Defeated
- Three combat phases are entered at health thresholds of 70% and 35%. Threshold crossings are one-shot and cannot be skipped by a single high-damage hit. If one hit crosses both thresholds, process transitions in order with a bounded transition state; do not run two transitions in one update.
- Each phase changes the boss threat pattern, not merely numerical damage:
  - Phase I: deliberate directional cleave and committed ground slam.
  - Phase II: faster alternating cleave/slam cadence plus clearly telegraphed multi-point shardfall.
  - Phase III: shorter recovery and overlapping but spatially readable attack patterns; always preserve an opportunity to evade.
- At least three distinct attacks, each with authored telegraph shape, wind-up, active window, recovery, damage, and cooldown bounds.
- Telegraphs lock origin, orientation, and target geometry at commitment. No post-commit homing.
- Damage resolves once per attack. Evade remains non-invulnerable; avoidance requires leaving committed attack geometry before resolution.
- Phase transitions cancel the current attack safely, clear stale telegraphs, and provide a visible transition cue with a minimum reaction interval.
- Boss attacks are deterministic from stable encounter/run seed and attack sequence, not ECS entity order or wall-clock randomness.
- Boss damage, health, timings, radii, and movement are authored and validated. Values remain provisional until native balance testing.
- Boss defeat emits one stable campaign encounter-clear event and grants first-clear XP/reward only once through existing consumed-reward and paid-spawn safeguards.
- Boss presentation includes distinct scale/silhouette, health bar/name, phase cue, attack telegraphs, hit/death feedback. Placeholder meshes are acceptable.

### 2.2 Crafting station and deterministic affix tempering

- Add one authored crafting station in the Ashen Courtyard, available after the first campaign objective. It must be reachable and visibly identifiable.
- Add a minimal [C] crafting interface respecting UiInputCapture; no world movement, attacks, pickup, or interaction may leak through the UI.
- Add stable RecipeId and versioned RON recipe definitions.
- Initial recipe: **Temper Equipment**.
  - Target: one equipped or inventory Weapon, Armor, or Trinket.
  - Normal -> Magic: consumes 2 item.ashen_shard; adds exactly one eligible, previously absent affix.
  - Magic -> Rare: consumes 3 item.ashen_shard; adds exactly one eligible, previously absent affix, resulting in exactly two distinct affixes.
  - Rare items cannot be tempered further in this phase.
  - Supply items cannot be targets.
- Affix choice uses the existing validated ItemCatalog and category eligibility. Never duplicate a ModId or invent a modifier.
- Crafting is deterministic: use an explicit persisted crafting sequence/counter as seed input. Identical catalog, item, recipe, and sequence must produce identical output.
- The operation is atomic: validate target, rarity, eligible affix pool, material quantity, and output item before consuming materials or mutating the item. Any failure leaves inventory, equipment, item IDs, and materials unchanged.
- Preserve target ItemInstanceId; crafting modifies the existing item rather than silently replacing identity.
- Crafting must work for equipped items without unequip/re-equip duplication or stat-cache drift. Reconcile derived stats and max health under the existing non-healing rule.
- Crafting results show old/new rarity, added affix, material cost, and success/failure reason.
- No free reroll, arbitrary affix removal, currency vendor, stash, or full crafting tree.

### 2.3 Boss Echo replay challenge

- After the Obsidian Warden's first campaign defeat, an authored Echo Altar becomes interactable in the Obsidian Sanctum.
- Starting an Echo challenge requires explicit interaction and consumes 1 item.ashen_shard. No implicit entry, no entry while dead, and no entry while a blocking UI is open.
- Echo challenge replays the same boss mechanics in a dedicated replay run; it does not respawn or reset the campaign's first-clear boss encounter.
- Every run receives a monotonic persisted ReplayRunId and deterministic seed derived from the campaign character's replay sequence. Do not use transient ECS entity IDs or system time.
- Replay state records completed run count, current/last run identity and status, and best completion duration if a deterministic simulation-time source is available. Otherwise defer best-time tracking.
- Echo boss has a bounded challenge modifier: increase boss health and modestly reduce recovery by authored multipliers; no random or unbounded level scaling.
- Replay boss defeat grants a dedicated replay loot-table roll, but **no XP, no passive/attribute points, and no campaign objective rewards**.
- Replay loot reward identity is keyed by ReplayRunId; the same run cannot pay twice after save/load, death, or zone reload.
- A failed/dead/abandoned replay attempt does not refund the entry shard. The run is marked failed/abandoned and cannot later pay loot. A new attempt requires a new shard and run ID.
- Save/load must define an unambiguous active-run policy. Preferred: persist active run ID, seed, status, and entry cost at run start; restoring an active run reconstructs the boss at authored start state for that same run ID and seed. It must not consume another shard or create a new run. If this cannot be made transactionally safe, explicitly block save/load during active replay and document the crash/restart limitation; do not claim unsupported resumability.

## 3. Domain architecture

### 3.1 New stable IDs

Add strongly typed BossId (boss.<name>) and RecipeId (recipe.<name>), plus ReplayRunId as a monotonic non-zero integer newtype. IDs must reject invalid values, serialize explicitly, and have tests.

### 3.2 Boss domain

- New pure-domain module arpg_domain::boss owns phase thresholds, phase transitions, attack commitment, one-shot resolution guards, and cooldowns. Attack selection/timing integration and replay modifiers remain runtime work.
- No Bevy, wall-clock, rendering, or ECS dependencies.
- State transitions consume explicit elapsed simulation time and explicit health/attack events.
- Reuse existing AreaShape / targeting vocabulary where possible.
- Validate finite timers, non-negative damage, ordered thresholds, and required attack patterns.
- Test threshold crossing, skipped-threshold handling, attack sequencing, telegraph lock, interruption, replay scaling, and single-resolution semantics.

### 3.3 Crafting domain

- New pure-domain module arpg_domain::crafting owns recipe definitions, validation, material cost, eligible-affix selection, deterministic roll, and atomic application. A Bevy crafting request processor, authored Wayfarer's Anvil trigger, [C] proximity interaction, and selected-item temper UI are wired in source; native interaction and equipped-item stat reconciliation remain unverified.
- Operate against existing Inventory, EquipmentState, ItemCatalog, and ItemInstance; do not duplicate those models.
- A crafting command identifies target by stable ItemInstanceId and location (inventory slot or equipment slot). Validate that location still contains that exact item.
- Calculate and validate complete result before committing material consumption and target replacement together.
- Test rarity transitions, category eligibility, duplicate-affix prevention, insufficient materials, invalid target, no eligible affixes, equipped targets, deterministic repeatability, and atomic failure.

### 3.4 Replay domain

- Pure-domain replay state stores monotonic run sequence, active/last run, run seed, status, completed count, and reward idempotency.
- Replay entry is a transaction combining material consumption and run creation. Either both commit or neither does.
- Completion is idempotent by ReplayRunId; failed/abandoned runs cannot later be completed.
- Replay rewards use existing item/loot generation and stable item-instance ID generator, with deterministic run seed.
- Test entry cost, repeated start request, active-run restore, failure, abandon, completion, duplicate completion, and reward prevention.

## 4. Authored content and validation

Add:
- assets/data/bosses/obsidian_warden.ron
- assets/data/recipes/temper_equipment.ron
- assets/data/loot_tables/obsidian_echo.ron (or a dedicated replay reward definition compatible with current loot contracts)

Extend ContentBundle, loader, catalog construction, and arpg_content_check to load and validate boss and recipe definitions. Reject unsupported schema versions, duplicate IDs, empty names, non-finite/out-of-range values, invalid phase thresholds, duplicate/missing attack IDs, missing boss/enemy/loot/affix/item references, invalid recipe material/category references, impossible rarity/affix outputs, and replay reward tables that grant progression XP or campaign rewards.

All required Phase 7 authored files must be non-empty. Invalid authored content fails closed; no built-in boss/recipe fallback may be playable.

## 5. Runtime integration

- Integrate boss into existing campaign/encounter and enemy-spawn lifecycle without weakening stable spawn identity or anti-duplication rules.
- Keep boss behavior in a dedicated plugin/system set with deterministic ordering relative to player actions, evade, enemy attack resolution, and death.
- Boss telegraphs resolve after player evade displacement in the established Phase 3 ordering contract.
- Add boss UI cues without obscuring player/enemy telegraphs or existing UI.
- Crafting UI opens only at the authored station after the courtyard objective is complete; the request processor independently revalidates station identity, zone, objective, proximity, content validity, and player life state. Native input-capture behavior remains to be verified.
- Crafting mutations trigger existing stat aggregation and health reconciliation.
- Echo Altar unlocks only after first-clear boss encounter is recorded.
- Replay run start, defeat, failure, zone unload, save/load, and reward generation are explicit state transitions, not inferred from entity presence.

## 6. Persistence — SaveFileV5

- Bump SAVE_SCHEMA_VERSION to 5. (Implemented in the domain save DTO; runtime active-replay reconstruction remains pending.)
- Add SaveFileV5 DTO with all V4 fields plus crafting operation sequence and replay state (next run ID, completed count, active/last run, seed/status, claimed replay reward run IDs as needed).
- Persist any boss state that must survive a save boundary. Prefer reconstructing authored campaign boss state from durable encounter clear state and active replay state rather than serializing ECS.
- Preserve migrations: V1 -> V2 -> V3 -> V4 -> V5; V2 -> V3 -> V4 -> V5; V3 -> V4 -> V5; V4 -> V5. (Domain DTO and migration source now exist; execution is pending.)
- Validate all new IDs, counters, active-run consistency, replay status, item/material state, and campaign boss references before mutating runtime.
- Save restoration is staged and atomic. If replay reconstruction is selected, restore deterministic run seed and start-state boss without charging entry cost again.
- Add serialization round-trip, malformed-state rejection, and all legacy migration tests.
- Do not serialize ECS entities or renderer state.

## 7. UI and player feedback

- Crafting station prompt and compact crafting panel; recipe costs and eligible target slots are explicit.
- Boss name/health/phase indicator and distinct telegraph/phase-transition cues.
- Echo Altar locked/unlocked prompt, entry cost, current run state, completed replay count, and reward feedback.
- All panels block world input while interactive.
- Failure messages explain why a craft/replay start was rejected.
- Keep UI compact and functional; no production art pass.

## 8. Explicitly out of scope

Multiple bosses, procedural boss generation, full raid mechanics, multiplayer, skill-tree overhaul, new damage/defense matrices, status ailments, vendors, currency economy, stash, item filters, full affix reroll/removal, crafting trees, endgame maps, procedural dungeons, leaderboards, online services, production art/audio/cinematics, controller/WASD movement.

## 9. Implementation order

1. Inspect Phase 0–6 source, docs, current main, and item/loot/campaign/save contracts.
2. Add domain IDs and pure boss/crafting/replay models with tests.
3. Add content schemas, RON loaders, catalogs, validation, and positive/negative fixtures.
4. Add SaveFileV5 DTO and migrations before runtime persistence integration.
5. Integrate boss encounter and first-clear reward.
6. Integrate crafting station and atomic crafting UI.
7. Integrate Echo replay lifecycle and deterministic reward.
8. Update docs, audit exploits/races/invalid content, and report exact checks.

## 10. Definition of Done

- [ ] Boss has three meaningful phases and at least three distinct readable attacks.
- [ ] Boss telegraphs lock geometry and resolve exactly once.
- [ ] Evade ordering permits spatial dodge without i-frames.
- [ ] First-clear boss reward and campaign state are idempotent across death, revisits, and save/load.
- [ ] Crafting recipe is authored, validated, deterministic, and atomic.
- [ ] Crafting consumes correct materials and adds exactly one valid unique affix per rarity tier.
- [ ] Equipped-item crafting updates stats without free healing or identity loss.
- [ ] Echo replay unlocks after first clear, costs one shard per run, and has stable persisted run identity.
- [ ] Replay grants no XP/campaign progression and cannot duplicate loot.
- [ ] Active replay save/load behavior is implemented and tested, or explicitly blocked with honest limitation.
- [ ] SaveFileV5 round-trips and V1–V4 migrations pass.
- [ ] Content checker validates Phase 7 RON and rejects invalid fixtures.
- [ ] Headless tests cover boss, crafting, replay, persistence, idempotency, and failure atomicity.
- [ ] Formatting, workspace check, tests, Clippy, content checker, and native smoke tests pass.
- [ ] Docs/audit updated; no Phase 6 acceptance claim without Phase 6 evidence.


## 11. Implementation progress (2026-12-10)

- Implemented typed BossId, BossAttackId, RecipeId, ReplayRunId and pure-domain boss, crafting, and replay modules with source tests.
- Added boss/recipe RON schemas, loader and validator integration, production boss/recipe/Echo loot assets, positive fixtures, and invalid boss/recipe fixtures.
- Added GameItemCatalog Phase 7 catalogs and a fail-closed Phase 7 availability error when required boss/recipe/Echo loot definitions are missing.
- Added deterministic atomic crafting request processing to the Bevy item plugin. The Wayfarer's Anvil trigger, [C] proximity interaction, selected-item Temper Selected control, and authoritative station/objective/proximity/alive-state validation are now implemented in source.
- Added SaveFileV5, V1–V4 migrations, replay-state validation, and runtime save/restore resources. Save/load is temporarily blocked during active Echo runs and rejects V5 snapshots containing an active run until boss reconstruction is implemented.
- Rust tests, content checker, formatting, Clippy, and native runtime remain **NOT RUN / NOT VERIFIED**.


## 12. Reward transaction correction (2026-12-10)

- Added ReplayState::complete_run_transactionally. It requires reward preparation to succeed before committing the completed-run counter and rewarded-run identity.
- Reward preparation must be side-effect-free outside temporary staged values. The caller commits the returned reward payload only after the replay-state transaction succeeds.
- Added regression source tests for preparation failure atomicity and successful completion.
- The runtime must stage inventory, item-instance ID allocation, and world-drop output together. Do not mark a replay rewarded before the entire loot payload is prepared.
- Tests remain **NOT RUN**.


## 13. Replay save-history hardening (2026-12-10)

- The non-transactional completion primitive is now private; external callers must use complete_run_transactionally for reward-bearing completion.
- ReplayState validation rejects skipped run IDs, a last-run identity that is not the latest allocation, and reward-ledger entries that are not older than the last resolved run.
- Added regression source coverage for completed-then-failed history and malformed saved sequence state.
- Validation remains **NOT RUN**.


## 14. Crafting station runtime integration (2026-12-10)

- Added `loc.crafting_anvil` to the courtyard's authored location triggers as the Wayfarer's Anvil. Existing zone loader, campaign catalog, and world marker rendering provide the station's data and visible marker.
- [C] opens/closes the existing inventory/equipment surface only when the player is within the authored station radius and the first courtyard objective is complete.
- Added a Temper Selected control. It emits a crafting request with the selected target location and stable ItemInstanceId.
- The request processor repeats the station, zone, objective, content-validity, and alive-state checks server-side (authoritative ECS side), so synthetic or stale UI requests cannot bypass the station.
- R-035 corrected in source.
- Formatting, compile, test, and native interaction checks remain **NOT RUN**.


## 15. Phase 1–7 audit reconciliation (2026-12-10)

- The Wayfarer's Anvil station/UI is implemented in source; it is no longer outstanding implementation work. Native UI/input behavior and equipped-item stat reconciliation are still unverified.
- The Bevy Obsidian Warden runtime, boss phase/telegraph presentation, first-clear campaign reward integration, Echo Altar interaction, replay boss lifecycle/rewards, and active-run reconstruction remain unimplemented.
- Phase 6 campaign validity must be enforced before player creation as well as before other gameplay systems. R-038 records that `PlayerPlugin::spawn_player` currently lacks this guard; Phase 6 is not yet fully fail-closed.
- No Phase 7 acceptance is claimed. Rust formatting, compilation, tests, Clippy, content validation, and native boss/crafting/replay verification remain NOT RUN / NOT VERIFIED.


## 16. Extended static audit and implementation handoff (2026-12-11)

The current static audit adds three open source findings that must be corrected before Phase 7 runtime integration:

- **R-039:** Loot-table, rarity, and affix weighted selection truncate totals above u32::MAX even though validation permits larger u64 totals. Use a deterministic full-range sampler or reject unsupported totals consistently.
- **R-040:** A SaveFileV4 invalid-version test still expects supported schema 4 although the V5 migration reports supported schema 5. Update the stale expectation and execute the focused test.
- **R-041:** Recipe validation allows a category with only one eligible affix even though the recipe promises both Normal-to-Magic and Magic-to-Rare upgrades requiring two distinct affixes.
- **R-043:** Boss definition validation requires phase coverage but does not enforce the specification's minimum of three distinct attacks.

R-038 remains open: player creation is not independently gated on GameCampaignCatalog::is_valid().

The current implementation handoff is recorded in docs/superpowers/plans/2026-12-11-phase-7-runtime-completion.md. It sequences these corrections before adding the boss encounter and Echo runtime. The existing Wayfarer's Anvil trigger, [C] interaction, selected-item crafting UI, and authoritative request checks are implemented in source; only native behavior and equipped-stat reconciliation remain unverified.

The Obsidian Warden still lacks its authored campaign encounter/spawn identity and Bevy runtime integration, first-clear reward wiring, boss presentation, and deterministic AI/telegraph schedule. The Echo Altar, replay entry/exit runtime, replay boss spawn, dedicated reward transaction integration, and restart reconstruction are also absent. SaveFileV5 domain state alone does not constitute a playable replay system.

All findings are based on static inspection. Cargo formatting, compilation, tests, Clippy, content validation, and native gameplay checks remain **NOT RUN / NOT VERIFIED**. Phase 7 remains In Progress and unaccepted.
