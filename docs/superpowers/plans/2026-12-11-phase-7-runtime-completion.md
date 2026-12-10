# Phase 7 Runtime Completion Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close the confirmed Phase 6/7 correctness gaps, then deliver the Obsidian Warden campaign encounter and deterministic Echo replay runtime using the approved Phase 7 design.

**Architecture:** First correct the campaign fail-closed gap and five additional source/content integrity findings. Then add a campaign-owned boss encounter definition that reuses existing encounter/reward persistence, integrate a dedicated boss runtime with the existing player action/evade schedule, and finally add an Echo Altar whose entry and reward transactions persist stable run identity and deterministic state. Keep all combat rules in pure Rust domain modules and all Bevy orchestration in app plugins.

**Tech Stack:** Rust 2024, Bevy =0.20.1, RON 0.12, serde 1.0, existing arpg_domain / arpg_content / arpg_app crates.

**Spec:** docs/phase-7/PHASE_7_SPEC.md; prerequisite docs/phase-6/PHASE_6_SPEC.md; ADR-P037 through ADR-P041 in docs/DECISIONS.md.

## Global Constraints

- /game is the authoritative runtime; the root Three.js workbench is not gameplay authority.
- arpg_domain must remain independent of Bevy.
- Preserve click-directed movement and explicit player-issued actions; enemy selection never auto-attacks.
- Boss telegraphs lock geometry and resolve after player evade displacement; evade has no invulnerability frames.
- Stable IDs, deterministic simulation, idempotent rewards, staged mutations, and versioned DTO saves are mandatory.
- Do not serialize ECS entities or renderer state.
- Do not add GitHub Actions or hand-author Cargo.lock; generate it with Cargo on the Rust-enabled PC.
- Apply TDD to every source correction: write the regression test, observe RED, implement the minimum correction, observe GREEN, then run the relevant crate/workspace suite.
- Work directly on main for the established Google AI Studio synchronization workflow.
- No phase is Accepted until its own Cargo, content-check, and required native evidence is recorded.
- If a Rust-enabled PC is unavailable, continue only with source/documentation preparation; mark every unexecuted check NOT RUN and do not bypass RED→GREEN.

## Review Focus

- Invalid campaign content must prevent every gameplay entity spawn, including player creation.
- Large authored weight pools must preserve reachability and probability across the full validated numeric range.
- Recipe validation must guarantee every advertised rarity transition is achievable for every allowed category.
- Boss defeat/reward events must remain idempotent across death, zone revisit, save/load, and duplicate messages.
- Echo entry cost, run identity, boss reconstruction, and reward generation must survive crashes without free entry or duplicate loot.
- Phase transitions, interrupted attacks, zero/large frame deltas, and player evade ordering must not create invisible or unavoidable boss damage.

---

### Task 1: Close R-038 campaign fail-closed player spawning

**Files:**
- Modify: game/crates/arpg_app/src/plugins/player.rs
- Test: game/crates/arpg_app/src/app.rs

**Interfaces:**
- Consume existing GameCampaignCatalog::is_valid() -> bool.
- Preserve NavWorld walkability and Health validation.

- [ ] Add a headless test named invalid_campaign_catalog_does_not_spawn_player. Construct the gameplay app with an invalid GameCampaignCatalog, transition to InWorld, update deferred commands, and assert zero Player entities.
- [ ] Add/retain a positive assertion named valid_campaign_catalog_spawns_exactly_one_player.
- [ ] Run the focused invalid-catalog test and observe the expected RED failure before changing production code.
- [ ] Add the catalog validity guard at the beginning of spawn_player, log the load error/status, and return before entity creation.
- [ ] Run both focused tests GREEN, then the arpg_app tests.
- [ ] Re-run the Phase 6 campaign startup/transition/save-load integration tests.

### Task 2: Correct R-039 weighted sampling range and overflow handling

**Files:**
- Modify: game/crates/arpg_domain/src/loot.rs

**Interfaces:**
- Reuse DeterministicRng::next_u64().
- Replace all three truncated u32 sampling paths: RarityWeights::pick, roll_loot_table, and roll_distinct_affixes.

- [ ] Add tests named loot_table_sampling_supports_total_weight_above_u32, rarity_sampling_supports_total_weight_above_u32, and affix_sampling_supports_total_weight_above_u32.
- [ ] Add a deterministic bounded-u64 draw using rejection sampling; define behavior for zero bounds and avoid modulo bias.
- [ ] Change weight accumulation to checked_add and reject totals that overflow u64 rather than saturating or wrapping.
- [ ] Use the same full-range bounded draw for entry, rarity, and affix selection.
- [ ] Preserve deterministic output for identical seed and authored content.
- [ ] Run arpg_domain loot tests and the full arpg_domain suite.

### Task 3: Correct R-040 stale V5 migration assertion

**Files:**
- Modify: game/crates/arpg_domain/src/save.rs

- [ ] Run rejects_bad_version_invalid_campaign_refs_and_blocked_zone_position before changing the assertion and observe the expected mismatch: actual supported schema 5 versus expected 4.
- [ ] Update the unsupported-version assertion to expect supported schema 5.
- [ ] Re-run the focused save test GREEN and then run the full arpg_domain suite.

### Task 4: Correct R-041 crafting recipe affix-pool validation

**Files:**
- Modify: game/crates/arpg_domain/src/crafting.rs
- Test: game/crates/arpg_domain/src/crafting.rs and/or game/crates/arpg_content/src/validation.rs

- [ ] Add test crafting_recipe_rejects_category_with_only_one_eligible_affix.
- [ ] Add a positive test for a category with at least two distinct eligible affixes.
- [ ] Require at least two distinct catalog affixes for every allowed category because the recipe advertises both Normal→Magic and Magic→Rare.
- [ ] Retain category, duplicate-ID, material-category, and positive-cost validation.
- [ ] Confirm the runtime still excludes an already rolled ModId when selecting the second affix.
- [ ] Run crafting domain tests and content validation tests.

### Task 5: Author and validate a campaign-owned boss encounter identity

**Files:**
- Modify: game/crates/arpg_domain/src/campaign.rs
- Modify: game/crates/arpg_content/src/definitions/mod.rs
- Modify: game/crates/arpg_content/src/validation.rs
- Modify: game/crates/arpg_app/src/plugins/enemy.rs
- Modify: game/assets/data/zones/obsidian_sanctum.ron
- Add/modify: positive and negative campaign/content fixtures

**Interface direction:**
- Add a dedicated BossEncounterDef to the authored zone/campaign model rather than representing the Warden as an ordinary EnemyCombatConfig with inflated values.
- BossEncounterDef carries stable EncounterId, BossId, EnemySpawnId, walkable planar spawn position, optional RewardId, and first-clear XP.
- CampaignCatalog must register boss encounter IDs and spawn IDs alongside ordinary encounter identities, reject duplicates across both kinds, validate walkability/reachability, and expose boss-encounter lookup.
- Reuse CampaignRuntimeState.cleared_encounters and consumed_rewards for persisted first-clear idempotency. Reuse the paid-spawn ledger for the stable boss spawn reward identity where appropriate.
- Generic enemy spawning must skip boss spawn definitions; the dedicated boss plugin owns their entity lifecycle.
- The content validator must cross-check BossId against the authored boss catalog.

- [ ] Add a pure-domain test named boss_definition_rejects_fewer_than_three_distinct_attacks.
- [ ] Add pure-domain tests for duplicate boss encounter/spawn IDs, unknown BossId cross-reference, blocked/unreachable boss spawn, and campaign reward idempotency.
- [ ] Add the boss encounter to the Obsidian Sanctum at an authored walkable location and assign stable encounter/spawn/reward IDs.
- [ ] Update objective reachability/encounter references if the first-clear encounter is required for campaign progression; do not make unrelated existing progression objectives impossible.
- [ ] Add positive and invalid fixtures and run content validation tests.

### Task 6: Implement the Obsidian Warden Bevy runtime

**Files:**
- Add: game/crates/arpg_app/src/plugins/boss.rs
- Modify: game/crates/arpg_app/src/plugins/mod.rs
- Modify: game/crates/arpg_app/src/plugins/combat.rs
- Modify: game/crates/arpg_app/src/plugins/input.rs
- Modify: game/crates/arpg_app/src/plugins/campaign.rs
- Modify: game/crates/arpg_app/src/app.rs

**Interfaces:**
- Load validated BossDefinition values from GameItemCatalog.
- Use BossRuntimeState from arpg_domain::boss.
- Reuse shared combatant health, target-proxy, damage, and visual vocabulary where appropriate, while keeping boss AI and phase logic dedicated.
- Register a dedicated boss gameplay system set with explicit order after player actions/evade and before campaign reward tracking/zone reload.

- [ ] Add headless tests for one boss spawn per uncleared encounter, no spawn after first clear, correct spawn on sanctum revisit, and boss target selection by player skills.
- [ ] Add tests for attack commitment locking origin/facing/shape, one-shot damage resolution, cooldown progression, and interruption on phase transition.
- [ ] Add tests proving evade displacement occurs before boss attack resolution and that moving outside the committed geometry avoids damage.
- [ ] Spawn a dedicated boss entity from BossEncounterDef; do not route it through ordinary enemy AI.
- [ ] Implement deterministic phase/attack selection using authored attack order, simulation delta, and run/encounter seed; never use wall-clock or ECS entity order.
- [ ] Implement locked telegraph presentation, active resolution, recovery, phase transition cues, boss health/name/phase UI, and defeat feedback.
- [ ] On first campaign defeat, mark the boss encounter cleared, record stable spawn/reward identity, and grant first-clear XP/reward exactly once.
- [ ] Run all boss, combat, campaign, and app headless tests.

### Task 7: Add the authored Echo Altar and gated replay entry

**Files:**
- Modify: game/crates/arpg_domain/src/campaign.rs
- Modify: game/crates/arpg_content/src/definitions/mod.rs
- Modify: game/crates/arpg_content/src/validation.rs
- Modify: game/crates/arpg_app/src/plugins/campaign.rs
- Modify: game/crates/arpg_app/src/plugins/items.rs
- Modify: game/crates/arpg_app/src/plugins/inventory_ui.rs
- Modify: game/assets/data/zones/obsidian_sanctum.ron

**Interface direction:**
- Add an explicit authored altar/interactable definition; do not infer an Echo Altar from arbitrary proximity or a generic location trigger.
- The altar is unlocked only when the Warden's campaign encounter is recorded as cleared.
- Entry uses ReplayState::start_run with one Ashen Shard, stable ReplayRunId, and deterministic seed. No entry while dead, UI-blocked, already active, or without sufficient material.

- [ ] Add tests for altar locked before first clear and interactable after first clear.
- [ ] Add tests for duplicate interaction, dead-player interaction, UI input capture, insufficient shards, and atomic entry rollback.
- [ ] Add the authored Echo Altar to the Obsidian Sanctum at a walkable/reachable position.
- [ ] Add explicit player interaction and status UI showing entry cost, lock state, active run, and completed run count.
- [ ] Stage inventory and ReplayState changes before committing run entry.

### Task 8: Implement replay boss lifecycle and transactional replay rewards

**Files:**
- Modify: game/crates/arpg_app/src/plugins/boss.rs
- Modify: game/crates/arpg_app/src/plugins/items.rs
- Modify: game/crates/arpg_domain/src/replay.rs only if tests expose a domain gap
- Modify: game/crates/arpg_app/src/app.rs

- [ ] Add tests for replay boss scaling using validated BossReplayModifiers and deterministic run seed.
- [ ] Add tests proving replay boss defeat grants no XP, no campaign objective completion, and no first-clear campaign reward.
- [ ] Add tests proving failed/dead/abandoned runs never grant loot and do not refund the entry material.
- [ ] Stage the loot roll, item-instance ID generator, inventory/world-drop output, and ReplayState completion together.
- [ ] Use ReplayState::complete_run_transactionally; never commit external inventory/world-drop effects from the preparation closure.
- [ ] Key reward idempotency by ReplayRunId and reject duplicate completion/reward messages.
- [ ] Cleanly resolve replay state and remove replay-scoped entities on completion, failure, abandonment, death, or zone unload.
- [ ] Run replay, loot, inventory, campaign, and app headless tests.

### Task 9: Make active replay restart semantics durable

**Files:**
- Modify: game/crates/arpg_app/src/plugins/items.rs
- Modify: game/crates/arpg_app/src/plugins/boss.rs
- Modify: game/crates/arpg_domain/src/save.rs only if SaveFileV5 invariants need extension
- Modify: game/crates/arpg_app/src/app.rs

**Chosen implementation direction:** Implement the preferred ADR-P040 path: persist the active run identity/seed and the consumed entry cost atomically at run start, then reconstruct the boss at its authored start state from the same ReplayRunId/seed on load. Do not charge again or allocate another run ID. SaveFileV5 remains the current schema unless a new durable field is proven necessary.

- [ ] Add a test that a run-start persistence failure leaves runtime inventory, ReplayState, and boss entities unchanged.
- [ ] Add a test that a successful entry persists the reduced shard count and active run before boss spawn.
- [ ] Add save/load tests that reconstruct an active replay boss from the same ID/seed without a second shard charge.
- [ ] Add crash-boundary tests for entry persisted before spawn, boss defeated before reward commit, and reward committed before entity cleanup.
- [ ] Remove the temporary active-run save/load rejection only after reconstruction tests pass.
- [ ] Persist resolved Completed/Failed/Abandoned status and reward ledger atomically so a restart cannot refund a failed entry or pay twice.
- [ ] Keep the DTO free of ECS entity/render state.

### Task 10: Close R-042 fixture coverage, final audit, docs, and acceptance evidence

**Files:**
- Modify: docs/PROJECT_STATUS.md
- Modify: docs/AUDIT_FINDINGS.md
- Modify: docs/phase-7/PHASE_7_SPEC.md
- Modify: docs/ROADMAP.md
- Modify: README.md and game/README.md where status or content layout changed

- [ ] Add invalid_version to the invalid fixture directory list in game/crates/arpg_content_check/src/main.rs and retain a CLI assertion that the on-disk fixture is rejected.
- [ ] Re-audit all phase 7 requirements against implementation and tests.
- [ ] Close R-038 through R-043 only with observed regression-test evidence (R-042 is a fixture/test-matrix correction).
- [ ] Run cargo fmt --all --check, cargo check --workspace, cargo test --workspace, cargo clippy --workspace --all-targets, and cargo run -p arpg_content_check -- assets/data.
- [ ] Launch the native game and verify campaign startup, Warden phases/telegraphs/evade, first-clear reward, crafting, Echo entry/exit, replay loot, save/load, restart reconstruction, and duplicate reward prevention.
- [ ] Record exact toolchain, command output, test counts, content counts, and native scenarios.
- [ ] Keep Phase 6 and Phase 7 unaccepted until their respective Definition of Done evidence is complete.

---

## Plan rulings

- **Ruling:** Keep the Wayfarer's Anvil implementation and extend its tests rather than rebuilding the crafting UI — it is already integrated in source and is not the remaining Phase 7 feature gap. Cost if wrong: an unobserved UI architecture issue may require refactoring after native verification.
- **Ruling:** Model the Warden as a dedicated BossEncounterDef, not as a normal enemy archetype — the approved spec explicitly requires a mechanically distinct boss and the current EnemyCombatConfig cannot represent boss phase/telegraph lifecycle cleanly. Cost if wrong: campaign integration may require more domain plumbing than a shared enemy spawn wrapper.
- **Ruling:** Prefer active replay reconstruction with atomic run-start persistence over the temporary save/load block — this follows ADR-P040's preferred path and prevents an application crash from silently rolling back the entry fee/run identity to an older save. Cost if wrong: additional persistence complexity and more crash-boundary cases to verify.
- **Ruling:** Correct R-038–R-043 before gameplay expansion — these are confirmed startup, weighted-selection, save-test, and recipe-validation defects. Cost if wrong: later boss/replay work could build on known-invalid integrity assumptions.

## Execution boundary

This plan prepares implementation only. No source correction or new Phase 7 runtime is claimed as implemented by the plan document itself. Every source task remains gated by a test-first RED→GREEN cycle. Cargo and native verification may be performed when the Rust-enabled PC is available; their absence does not prevent authoring code later, but it prevents acceptance claims.
