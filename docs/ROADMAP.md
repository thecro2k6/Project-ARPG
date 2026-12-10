# Development Roadmap

**Status:** Directional roadmap; phase details are refined before implementation  
**Last updated:** 2026-12-11

**Current execution state:** Phase 7 is In Progress. Phase 6 has an open fail-closed startup defect (R-038: player creation is not gated by campaign catalog validity). The Phase 7 Wayfarer's Anvil crafting interaction is implemented in source; Obsidian Warden and Echo replay runtime integration remain incomplete. Phases 0–7 are not accepted pending their required executed validation evidence. See [Project Status](PROJECT_STATUS.md) and [Audit Findings](AUDIT_FINDINGS.md).

The roadmap is ordered to reduce risk: establish a buildable foundation, prove movement and combat, then expand content and progression. A phase is complete only when its acceptance criteria pass and its documentation is updated.

## Phase 0 — Project foundation

**Goal:** Establish a reproducible Rust/Bevy workspace and prove the minimum 3D interaction loop.

Expected outcomes:
- Rust workspace under `/game` with the agreed crate boundaries.
- Bevy application builds and opens a 3D window.
- Fixed-angle isometric-style camera, ground plane, and basic lighting.
- Mouse raycast onto the ground plane.
- World-space hit position is visible/debuggable.
- Click marker displays the selected ground position.
- Formatting, workspace check, tests, and Clippy pass.

Explicit exclusions: player movement/controller, combat, enemies, AI, skills, inventory, loot, progression, campaign, and production UI.

Specification: [Phase 0](phase-0/PHASE_0_SPEC.md).

## Phase 1 — Player, camera, and movement

**Goal:** Establish a controllable player character and reliable click-to-move navigation.

Expected outcomes include placeholder player representation, deterministic 2D grid A* navigation with static obstacle handling, immediate click-to-move retargeting, smooth fixed-angle camera follow with zone-edge clamping, and automated tests for movement/domain contracts. Implementation may start once the Phase 1 specification is sufficiently defined. Phase 0's source work is the prerequisite; PC-only compilation, test, Clippy, and native smoke checks remain required for verified acceptance but do not block Phase 1 implementation.

Specification: [Phase 1](phase-1/PHASE_1_SPEC.md).

## Phase 2 — Combat and enemy foundation

**Goal:** Prove the core combat loop against a small set of enemies.

Expected outcomes include target selection, player attack/action, enemy health and damage, basic enemy behavior, readable hit/death feedback, and tests for combat rules. Keep the initial enemy roster deliberately small.

Specification: [Phase 2](phase-2/PHASE_2_SPEC.md).

## Phase 3 — Skills and combat identity

**Goal:** Establish the first playable slice of Path of Exile 2-inspired action combat and introduce the initial skill system.

Expected outcomes include explicit player-issued attack/skill actions (selection alone never auto-attacks), spatial/directional/area targeting, per-action wind-up/active/recovery and interruption rules, movement/action coexistence, a responsive evade/dodge action with explicit collision/damage semantics, readable enemy attack telegraphs, and a small set of abilities with meaningfully different behaviours. Keep click-to-move as the approved movement baseline; do not silently add WASD. Support-gem or skill-modifier depth should be incremental, not a complete replica. Phase 2's auto-repeat selected-target melee is a temporary test harness and must not become the default Phase 3 execution model.

Specification: [Phase 3](phase-3/PHASE_3_SPEC.md).

## Phase 4 — Equipment, inventory, and loot

**Goal:** Establish the item lifecycle from drop to evaluation, pickup, inventory, and equipment.

Expected outcomes include stable item identity, item definitions, inventory/equipment rules, loot generation constraints, UI interaction, and save/load coverage.

Specification: [Phase 4](phase-4/PHASE_4_SPEC.md).

## Phase 5 — Character progression

**Goal:** Deliver meaningful longer-term character development.

Expected outcomes include approved attributes and progression rules, passive progression interface/data, respec policy if applicable, and deterministic tests.

Specification: [Phase 5](phase-5/PHASE_5_SPEC.md).

## Phase 6 — Zones and campaign loop

**Goal:** Connect handcrafted zones into a playable progression path.

Expected outcomes include zone transitions, encounter placement, persistence/loading policy, checkpoints, campaign objectives, and a representative end-to-end loop. Current source contains the three-zone campaign and transient-drop forfeiture policy, but R-038 remains open: invalid campaign content can still allow the independently registered player spawn system to create a Player entity. Do not accept Phase 6 until the test-first spawn guard and full campaign validation are verified.

Specification: [Phase 6](phase-6/PHASE_6_SPEC.md).

## Phase 7 — Bosses, crafting, and replay systems

**Goal:** Add a high-value boss encounter, deterministic equipment crafting, and a replayable boss challenge without compromising campaign or reward integrity.

Expected outcomes:
- Three-phase Obsidian Warden boss with distinct spatial attacks, committed telegraphs, phase transitions, and idempotent first-clear rewards (domain/content foundation present; Bevy runtime and first-clear campaign integration not implemented).
- Authored Wayfarer's Anvil station interaction and atomic Normal→Magic→Rare affix tempering using existing Ashen Shard materials and catalog affixes (source integration present; native verification pending).
- Unlockable Echo replay challenge with persisted run identity, deterministic rewards, entry cost, and no repeatable XP/campaign progression (domain/save foundations present; Bevy runtime not implemented).
- SaveFileV5 and explicit V1–V4 migrations.
- Pure-domain boss, crafting, and replay tests; strict RON validation; headless and native vertical-slice verification.

Specification: [Phase 7](phase-7/PHASE_7_SPEC.md).

## Phase 8 — Polish, optimization, and release

**Goal:** Stabilize and package a complete single-player release.

Expected outcomes include performance profiling and remediation, accessibility and usability pass, save integrity, crash/error handling, asset/license audit, packaging, documentation, and release validation.

## Phase exit rule

Do not mark a phase accepted merely because its source code exists. A later phase may begin when its prerequisite source/design work is sufficiently complete and known risks are recorded; PC-only checks may remain pending and must be carried forward explicitly. Do not claim the earlier phase is accepted until its acceptance evidence exists. Roadmap dates and duration estimates are intentionally omitted until velocity is measured.
