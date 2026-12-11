# Phase 2 Specification — Combat and Enemy Foundation

**Status:** Implemented as a combat foundation prototype — awaiting Cargo & native PC validation. The automatic repeat attack against a selected target is a temporary Phase 2 test harness, not the approved final combat interaction model. Phase 3 must replace/extend it with the explicit action-combat direction in ADR-P012. Phase 0 and Phase 1 validation also remain pending.  
**Last updated:** 2026-12-11
**Target:** Authoritative Rust/Bevy runtime under `/game`  
**Prerequisite source:** Phase 1 player, movement, navigation, and camera systems  
**Validation note:** Phase 0 and Phase 1 Cargo/native validation remains outstanding. That debt must remain visible, and Phase 2 adds its own automated/manual validation debt until executed on the development PC. Do not mark Phase 0, Phase 1, or Phase 2 Accepted without executed evidence.

---

## 1. Objective

Deliver the smallest complete real-time combat loop in which the player can select and engage enemies, both sides can deal damage, health reaches zero deterministically, and hit/death states are visually readable.

This phase proves basic health, damage, enemy AI, approach, attack timing, and feedback plumbing. It is a technical foundation prototype, not the final combat design. In particular, the selected-target automatic repeat melee loop is only a temporary test harness. Do not extend it into the skill system or treat it as the intended player combat experience. ADR-P012 defines the approved combat direction.

## 2. Scope

### Included

- Pure Rust combat-domain rules in `arpg_domain`.
- Player health and a single repeatable basic melee attack.
- Enemy health and one basic melee attack profile.
- Enemy selection through the existing rendered-camera input path.
- Target-aware player approach using existing navigation/movement foundations.
- A small encounter of two instances of one simple melee enemy archetype.
- Basic enemy behavior: idle, acquire/aggro, approach/chase, attack, and death.
- Attack cadence, range checks, damage application, target invalidation, and death handling.
- Readable placeholder feedback for attack, hit, health, and death.
- Headless domain and Bevy integration tests.
- Updated project status, audit ledger, and decision log for any material new decisions.

### Explicit exclusions

- Skills, skill gems, support gems, hotbars, skill trees, or multiple player abilities.
- Ranged attacks, projectiles, area damage, damage-over-time, status ailments, critical strikes, armor, resistances, elemental damage, stagger, or complex hit reactions.
- Inventory, equipment, item drops, loot, crafting, currency, or rewards.
- Character levels, attributes, passive trees, experience, or progression.
- Bosses, elite affixes, procedural encounters, spawning waves, or a broad enemy roster.
- Production HUD, menus, quest UI, audio, final character/enemy assets, skeletal animation, or animation state machines.
- Save/load, networking, multiplayer, or ECS-world serialization.
- A new physics engine or claim of continuous collision detection.

Do not implement future-phase systems as speculative prerequisites.

## 3. Phase 2 gameplay contract

### 3.1 Input and target selection

- Preserve the existing left-mouse ground movement behavior, including press/hold retarget and release persistence.
- **Phase 2 prototype behaviour only:** a left-click that hits a targetable enemy selects that enemy and drives the temporary basic-attack test loop. It must not also emit a ground movement command. This is not the final input contract.
- A left-click on valid ground clears the current combat target and retains Phase 1 movement semantics.
- Invalid/out-of-bounds ground input must not corrupt the current valid movement destination.
- Use the same camera transform/projection that corresponds to the rendered frame. Keep ray construction coherent with the existing ordered input pipeline.
- Implement a small, explicit target hit proxy (e.g. a sphere centered on the enemy's upper body) and a tested ray/proxy intersection helper. Do not add a third-party picking dependency for this phase.
- If multiple proxies intersect the ray, choose the nearest positive hit; use a stable deterministic tie-break for equal/near-equal hits.
- Clear or invalidate a target when its entity is dead, despawned, no longer targetable, or otherwise invalid. Never retain a stale entity reference as a valid target.
- A selected target remains selected while the player approaches and attacks. Selecting a different enemy replaces the target immediately.
- Empty-ground movement explicitly cancels the attack intent so movement and attack commands cannot compete.

### 3.2 Player basic melee attack

- **Temporary Phase 2 test harness:** one basic melee attack is automatically repeated against the selected target when the player is within attack range and the attack cooldown is ready. This proves attack timing/damage plumbing only. It is explicitly superseded as the final player-facing combat model by ADR-P012; do not reuse automatic target-following attacks as the default Phase 3 skill execution pattern.
- If the selected target is outside attack range, the player approaches a valid point within range using the existing navigation grid and movement-domain rules. Do not move directly through obstacles.
- If the target moves, update the approach destination only when the target's navigation cell changes or its position exceeds a configurable retarget threshold. Do not run A* every frame.
- When an attack begins, resolve a single discrete damage event after a short configurable wind-up. Revalidate target existence, alive state, and range at resolution time; a target that moved out of range or died during wind-up receives no hit.
- The attack cadence must not produce multiple hits from one wind-up or duplicate damage because of ECS system ordering.
- Keep attack timing independent from locomotion acceleration/deceleration. Apply the player's action-speed modifier to attack timing only through a clearly documented, finite, non-negative rule. Do not accidentally multiply damage or movement distance by attack speed.
- The player cannot attack while dead. A target change or movement command cancels or safely invalidates any pending attack wind-up.
- No attack should occur merely because the player is moving over an enemy or because a ground movement request was issued.

### 3.3 Enemy behavior

- Spawn two instances of one melee enemy archetype at validated, walkable positions in the test courtyard. Keep positions configurable and validate them against `NavWorld` before spawning.
- Enemy state machine: `Idle -> Chasing -> Attacking -> Dead`, with transitions back from `Attacking` to `Chasing` when the player leaves range and from `Chasing` to `Idle` when the player leaves the configured leash/aggro area.
- Enemies acquire the player inside a configurable aggro radius, approach using the existing navigation grid, and attack only when within their melee range and their cooldown is ready.
- Replan enemy routes only when the player changes navigation cell, a retarget threshold is crossed, or the current route becomes invalid.
- Enemy movement must respect the same walkability checks and bounded timestep principles as the player. Do not create a second independent pathfinding implementation.
- Enemies stop attacking and stop pathing once dead. Dead enemies cannot be selected or damaged again.
- If the player dies, enemies stop attacking; no respawn/revive mechanic is added in this phase.

### 3.4 Health and damage rules

- Implement combat-domain types in `arpg_domain` without Bevy dependencies.
- Health has a finite positive maximum and a current value constrained to `0..=maximum`.
- Damage input must be finite and non-negative. Invalid/non-finite damage must not introduce NaN/Inf into health or ECS state; reject or safely treat it as zero with a documented result.
- Applying damage clamps current health at zero and reports whether the hit was applied and whether it caused the alive-to-dead transition.
- Repeated damage to a dead combatant has no further effect.
- Use a deliberately simple flat-damage model. Do not add resistances, armor, damage types, criticals, or mitigation in Phase 2.
- Keep attack configuration separate from current attack runtime state (cooldown, wind-up, pending target).
- All timers must handle non-finite or negative delta values safely and avoid firing more than once per completed wind-up.

### 3.5 Readable placeholder feedback

- Show a compact health indicator above each enemy and the player using simple world-space geometry or another lightweight Bevy-native method. Keep it legible from the fixed camera.
- Provide a brief hit flash/tint when damage is applied.
- Provide a visible attack cue (e.g. a short weapon/arc/strike primitive or clear body feedback) at the moment an attack resolves. Do not create a complex VFX framework.
- On death, visibly transition the combatant to a dead presentation and remove it from active targeting/AI. A short deterministic death presentation followed by despawn is acceptable.
- Feedback must be driven by combat events/state transitions, not by repeatedly polling and re-triggering the same effect every frame.
- Avoid permanent debug gizmos as the only hit/death feedback.

## 4. Provisional tuning values

These are initial test values, not locked design decisions. Keep them in named configuration structs and tune only after native play testing.

| Parameter | Initial value |
|---|---:|
| Player maximum health | 100 |
| Enemy maximum health | 50 |
| Player basic attack damage | 12 |
| Enemy basic attack damage | 5 |
| Player melee range | 2.0 m |
| Enemy melee range | 1.7 m |
| Player attack wind-up | 0.20 s |
| Player attack cooldown | 0.75 s |
| Enemy attack wind-up | 0.35 s |
| Enemy attack cooldown | 1.20 s |
| Enemy aggro radius | 9.0 m |
| Enemy leash radius | 18.0 m |
| Enemy/player approach retarget threshold | 0.75 m |
| Hit flash duration | 0.12 s |
| Death presentation duration | 0.60 s |

All distances are planar unless the target hit proxy explicitly requires a 3D ray intersection. Validate finite values and sensible bounds when configurations are constructed. Do not present these project-specific tuning values as universal constants.

## 5. Architecture and implementation guidance

### 5.1 Domain layer

Add `arpg_domain::combat` for engine-independent rules, for example:

- Validated health state and health errors.
- Damage amount/application outcome.
- Basic attack profile validation.
- Attack timer/wind-up/cooldown state transitions.
- Pure range and timing helpers where useful.

Prefer small domain APIs with explicit invariants. Do not introduce a generic combat framework or future skill abstraction.

### 5.2 Bevy application layer

Keep ECS ownership in `arpg_app`:

- Combatant/player/enemy marker components and runtime state wrappers.
- Target selection resource/component and targetable hit-proxy data.
- Enemy spawn/configuration and AI state.
- Attack intent, pending wind-up, cooldown, and combat event orchestration.
- Health bar, hit flash, attack cue, and death presentation.

Use the existing `NavWorld`, `NavGrid2d`, movement-domain functions, player components, camera, and gameplay schedule. Do not duplicate navigation, arrival, or movement math.

### 5.3 Schedule

Extend the existing ordered gameplay pipeline without introducing ambiguous writers. The intended high-level order is:

`Input -> Navigation -> Movement -> Combat -> CameraFollow -> VisualSync`

- Input identifies enemy hits or ground movement and writes one unambiguous intent.
- Navigation resolves player/enemy approach destinations and throttles replanning.
- Movement advances player and enemy movement.
- Combat advances attack timers, validates ranges/targets, applies damage once, and emits state-transition feedback.
- Camera follow remains after gameplay movement.
- Visual sync updates marker, health indicators, hit flash, and death presentation.

If the current code requires a different safe placement, document the reason and preserve same-frame intent handling and deterministic ordering. Avoid conflicting mutable access to the same entities/resources.

### 5.4 Content and configuration

- Keep this phase's two-enemy test encounter and its single archetype narrowly scoped.
- Prefer explicit typed configuration in code for this first combat slice unless the existing content loader can support an enemy definition without destabilizing the zone schema.
- Do not prematurely redesign all RON schemas or the content pipeline. If enemy definitions are added to RON, include schema versioning, validation, stable IDs, fixtures, and content-check coverage.
- Do not put gameplay rules in display names, file names, or array positions.

## 6. Automated tests

### 6.1 Pure-domain tests (`arpg_domain`)

Cover at least:

- Valid health construction; reject zero, negative, NaN, and infinite maximum health.
- Damage clamps health to zero and reports the lethal transition exactly once.
- Zero, negative, NaN, and infinite damage behavior is explicit and does not corrupt health.
- Dead health cannot be reduced or killed repeatedly.
- Attack profile rejects invalid ranges, timing, damage, and non-finite values.
- Wind-up resolves exactly once when its timer completes.
- Cooldown prevents attacks until ready and then permits exactly one next attack.
- Action-speed scaling is finite, bounded according to the documented rule, and does not alter damage.
- Large/invalid frame deltas cannot create repeated or skipped damage events.

### 6.2 Headless Bevy integration tests (`arpg_app`)

Cover at least:

- Two enemies spawn at valid walkable positions with unique runtime entities.
- Clicking a target proxy selects that enemy and does not issue a ground movement request.
- Clicking empty ground clears target and retains Phase 1 click-to-move behavior.
- Nearest ray hit wins when multiple enemy proxies overlap along the ray.
- Selecting a second enemy replaces the first target.
- Player approaches an out-of-range target without crossing blocked navigation cells.
- Player attack wind-up applies exactly one damage event when valid.
- Target death or moving out of range during wind-up cancels the hit.
- Player attack cooldown and action-speed modifier produce the expected cadence.
- Enemy aggro/chase/attack transitions occur at the configured ranges and cooldown.
- Enemy attacks reduce player health exactly once per attack.
- Enemy death disables targeting, AI, and further damage, then completes the death lifecycle.
- Player death disables movement/attack and stops enemy attacks.
- Stale/despawned targets are cleared safely.
- Hit/death presentation state transitions are triggered once and expire correctly.

Tests must be deterministic and headless; do not rely on wall-clock sleeps or GPU rendering.

## 7. Native manual smoke test

On a Rust-enabled PC:

1. Launch the Bevy app and confirm the Phase 1 courtyard/player/camera still work.
2. Confirm two enemies spawn without overlapping the player, obstacles, or each other.
3. **Phase 2 prototype check only:** left-click an enemy; it becomes selected, the player approaches if necessary, then the temporary basic attack repeats. This verifies the foundation prototype, not the intended final combat feel.
4. Left-click empty ground: target/attack intent clears and the player moves using Phase 1 behavior.
5. Observe enemy health reduction, hit feedback, and enemy death/removal.
6. Allow an enemy to approach and attack the player; observe player health reduction.
7. Kill both enemies and verify no dead enemy remains targetable or attacking.
8. Allow player health to reach zero in a controlled test and verify player movement/attacks and enemy attacks stop.
9. Verify camera follow, obstacle navigation, and marker behavior remain intact.
10. Confirm no attack is triggered by a ground movement click and no movement request is emitted by an enemy-target click.

## 8. Workspace validation

Run from `/game` when a Rust-enabled host is available:

```bash
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
cargo run -p arpg_content_check -- assets/data
cargo run -p arpg_app
```

Also preserve root workbench integrity with `bun run lint` and `bun run build` when the relevant environment is available.

A command not executed must be reported as **NOT RUN**. Do not claim a build, test, Clippy run, content validation, or native smoke test passed without actual output. PC-only checks do not block source implementation.

## 9. Phase 2 acceptance

Phase 2 is **Accepted** only when:

1. The complete player-versus-enemy combat loop works in the native application.
2. All required domain and headless integration tests pass.
3. Workspace formatting, check, tests, Clippy, and content validation pass.
4. Manual smoke-test evidence is recorded.
5. Phase 1 movement/camera behavior has not regressed.
6. `docs/PROJECT_STATUS.md`, `docs/AUDIT_FINDINGS.md`, and any materially affected decisions/specifications reflect actual evidence and remaining limitations.

Phase 0 and Phase 1 validation debt remains separate. Do not mark either earlier phase Accepted without its own evidence.

---

## 10. Implementation sequence

1. **Completed:** Inspected current `/game` code and this specification before editing.
2. **Completed in source:** Implemented pure combat-domain invariants in `arpg_domain::combat` (`Health`, `DamageResult`, `AttackProfile`, `AttackState`, `EnemyAiState`, `EnemyBehaviorConfig`, `ray_sphere_intersection`, `needs_approach_retarget`) with 10 pure-domain unit tests (source-level, unexecuted).
3. **Completed in source:** Added ECS combatant health, attack runtime, targetable spherical proxies, and event-driven visual feedback components in `arpg_app::plugins::combat`.
4. **Completed in source:** Added nearest-hit enemy ray picking (`pick_nearest_enemy_hit`, `evaluate_pointer_ray`) and `LmbCaptureMode` separation in `arpg_app::plugins::input` (plus 1 picking unit test, source-level, unexecuted).
5. **Completed in source:** Integrated target-aware player approach and basic melee attack cadence in `arpg_app::plugins::player` with action-speed scaling (`0.0..=10.0`) that leaves flat damage unchanged.
6. **Completed in source:** Added `arpg_app::plugins::enemy` spawning two walkable melee enemies (`(-4.0, -5.5)` and `(2.5, -6.0)`), `Idle -> Chasing -> Attacking -> Dead` transitions, navigation-grid chase replanning, and melee retaliation.
7. **Completed in source:** Added one-shot damage/cue/death messages and lightweight Bevy placeholder health bars, hit flashes, strike cues, selection rings, and fallen/despawn death presentation under `GameplaySet::VisualSync`.
8. **Completed in source:** Registered `CombatPlugin` and `EnemyPlugin` in `app.rs` and added 8 headless Bevy integration tests covering every state transition, range/wind-up cancellation, enemy aggro/kill/player-death, stale despawns, and input separation (source-level, unexecuted).
9. **Completed:** Updated `docs/PROJECT_STATUS.md`, `docs/AUDIT_FINDINGS.md`, `docs/DECISIONS.md`, `docs/phase-2/PHASE_2_SPEC.md`, and `game/README.md`.
10. **Pending execution on the development PC:** Use the committed `game/Cargo.lock` and execute `cargo fmt`, `check`, `test`, `clippy`, `arpg_content_check`, and perform the native `cargo run -p arpg_app` manual smoke test.


## 11. Combat-direction clarification (ADR-P012)

The approved project direction is now **deliberate, skill-led action combat**, not a universal enemy-target-lock/auto-attack loop. The Phase 2 implementation remains useful as a technical test harness for health, damage, timers, enemy AI, approach navigation, and feedback, but it must not be treated as the final player combat interaction.

Phase 3 must design and implement a coherent first action-combat slice with these requirements:

1. **Explicit action intent:** enemy selection is informational/targeting state only. An attack occurs only after the player issues the relevant attack or skill input.
2. **Spatial targeting:** support ground/directional/area targeting where appropriate. A single selected entity must not replace skill-specific aim and hit validation. Keep target-lock optional and skill-specific.
3. **Movement coexistence:** the player can reposition while fighting. Each action defines whether it is mobile, movement-producing, stationary/committed, or interruptible. Ground movement must not silently become an attack command.
4. **Action lifecycle:** model at least wind-up, active/resolution, and recovery, with explicit interruption/cancel rules. Prevent duplicate resolution and validate hit geometry at the correct action phase.
5. **Active evade:** add a responsive dodge/evade action with explicit displacement, collision, recovery, and damage interaction. Do not grant invulnerability frames by assumption; define and test the exact rule.
6. **Enemy threat readability:** enemy attacks have telegraph/commit/resolve/recovery phases or an equivalent explicit lifecycle. Player damage must be attributable to a readable threat, not an invisible timer.
7. **Skill identity:** at least the initial Phase 3 abilities must differ in spatial pattern or behaviour, not only damage/cooldown numbers.
8. **Animation-ready architecture:** gameplay action state must expose stable cues for animation/VFX/audio without making the domain depend on Bevy animation or rendering.

Do not prematurely add a complete support-gem system, passive tree, full damage/defence matrix, broad skill catalogue, controller bindings, or WASD movement in this correction. Those remain scoped decisions for their relevant phases.
