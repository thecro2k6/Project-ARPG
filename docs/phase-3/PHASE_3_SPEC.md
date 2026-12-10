# Phase 3 Specification — PoE2-Inspired Action Combat and Skill Foundation

**Status:** In progress — specification and Phase 3 `/game` implementation authored; Cargo compilation, Clippy, tests, content validation, and native PC smoke tests remain unexecuted pending a Rust-enabled host.  
**Last updated:** 2026-12-10  
**Target:** Authoritative Rust/Bevy runtime under `/game`  
**Prerequisite source:** Phase 1 player, navigation, movement, and camera systems; Phase 2 combat health, damage, enemy proxy selection, and feedback plumbing (with Phase 2's selected-target auto-repeat melee harness explicitly retired).  
**Validation note:** Phase 0, Phase 1, and Phase 2 Cargo/native validation remains outstanding (`NOT RUN` / `NOT VERIFIED`). Phase 3 adds its own automated and manual validation debt until executed on a Rust-enabled host. Do not mark any phase **Accepted** without executed verification evidence.

---

## 1. Boundaries and Authority

- **Authoritative game runtime:** `/game` (`arpg_domain`, `arpg_content`, `arpg_content_check`, `arpg_app`).
- **Root workbench:** The React/TypeScript/Vite/Three.js application at repository root remains a development/prototyping workbench only and is unchanged by Phase 3 gameplay.
- **No CI workflows:** Do not add GitHub Actions workflows or depend on CI checks.
- **Domain/ECS separation:** All deterministic combat rules, targeting geometry, action lifecycles, cancellation rules, evade displacement math, skill definitions, and enemy telegraph lifecycles reside in `arpg_domain` with zero Bevy dependencies. `arpg_app` owns ECS entities, components, messages, input sampling, navigation/movement orchestration, and visual feedback.

---

## 2. Combat Direction & Design Rules (ADR-P012)

Phase 3 delivers the first playable **Path of Exile 2-inspired action-combat vertical slice** in Project ARPG's own terms:

1. **Selection never auto-attacks:** Left-clicking a living enemy selects it as an informational/inspection target (`CombatTargetSelection.selected_enemy`) only. It never issues a ground movement request and never initiates an automatic attack loop.
2. **Explicit player commands:** Every offensive skill and defensive evade requires an explicit player input (`MouseButton::Right`, `Q`, `W`, `Space`, configurable via `ActionBindings`).
3. **Click-to-move remains the movement baseline:** Left-clicking and holding on walkable ground navigates via `NavGrid2d` without silently becoming an attack command. No WASD or controller bindings are added.
4. **Spatial aiming and hit validation:** Skills resolve against explicit world-space directions, ground positions, or spatial area shapes (`MeleeCapsule`, `MeleeSector`, `Circle`), not automatic damage against a selected entity ID.
5. **Action lifecycle and commitment:** Every action executes an explicit state machine (`Idle -> Windup -> Active -> Recovery -> Completed` or `Interrupted`) with per-skill, per-phase movement and cancellation policies and single-resolution strike guards.
6. **Active defence without assumed i-frames:** Evade is a first-class action that traverses `NavGrid2d` clear space. Phase 3 explicitly configures `grants_invulnerability: false`: avoiding enemy damage requires physically moving out of the enemy's committed telegraph geometry before the strike resolves.
7. **Readable non-homing enemy threats:** Enemies progress through `Idle -> Chasing -> Telegraphing -> Attacking -> Recovery -> Returning -> Dead`. Once `Telegraphing` commits an origin, facing, and `AreaShape`, the attack does not re-aim/home onto a dodging player.

---

## 3. Input and Targeting Model (ADR-P013)

### 3.1 Control Contract (`ActionBindings` resource)

All bindings live in a configurable `ActionBindings` ECS resource (Provisional defaults):

| Input | Intent | Behaviour |
|---|---|---|
| `LMB` (on enemy proxy) | Select / inspect enemy | Sets `CombatTargetSelection.selected_enemy`. Never emits movement; never triggers an attack. |
| `LMB` (on ground, press/hold) | Click-to-move | Navigates via `NavGrid2d` (`GroundMoveRequest`). Clears enemy selection. Cancels active skill only if the active phase permits `move_cancels_*`. |
| `RMB` (`MouseButton::Right`) | **Basic Strike** (`skill.basic_strike`) | Directional close-range cleave aimed toward cursor world ground point (or facing fallback). |
| `Q` (`KeyCode::KeyQ`) | **Heavy Strike** (`skill.heavy_strike`) | Committed high-damage directional cleave aimed toward cursor world ground point. |
| `W` (`KeyCode::KeyW`) | **Area Burst** (`skill.area_burst`) | Ground-targeted radial AoE centered at cursor ground point (clamped to `max_cast_range`, no enemy target needed). |
| `Space` (`KeyCode::Space`) | **Defensive Evade** (`skill.evade`) | Fixed-distance grid-validated dash toward cursor aim (or current movement/facing fallback). |

### 3.2 Cursor Aiming & Fallbacks

- In `GameplaySet::Input`, the cursor is raycast onto the `Y = 0` ground plane every frame when over the primary window (`CursorWorldAim` resource), independent of whether LMB is held.
- **Directional aiming (`resolve_aim_direction`):** Uses `(cursor_aim - player_pos)` normalized in `(x, z)`. If cursor aim is absent or coincident (`distance <= 1e-4`), falls back to selected enemy direction (if one is selected for headless convenience) or the player's current `facing_yaw`.
- **Ground-targeted aiming (`resolve_ground_target`):** Uses `cursor_aim` clamped to `max_cast_range` from `player_pos`; if cursor aim is absent, projects `min(3.5, max_cast_range)` along `facing_yaw`.

---

## 4. Action Lifecycle, Movement & Cancellation Policies (ADR-P014)

Every player action runs through `arpg_domain::action::ActionRuntime`:

- **Phases (`ActionPhase`):**
  1. `Idle`: No active action.
  2. `Windup`: Pre-strike commitment/telegraph. Hit has not resolved.
  3. `Active`: Strike resolution window (`resolve_strike_window` triggers **strictly once** on `Active` entry via `has_resolved_active_window` guard) or Evade physical displacement.
  4. `Recovery`: Post-strike follow-through before returning to neutral stance.
  5. `Interrupted`: Observable transition state set when cancelled by movement, Evade, skill replacement, or death; transitions back to `Idle` on next tick or immediate action start.
  6. `Completed`: Observable transition state set when `Recovery` finishes cleanly; transitions back to `Idle` on next tick or immediate action start.
- **Zero-windup actions:** `windup_seconds = 0.0` is valid. The `try_begin_action` outcome must be carried into Combat so an action entering `Active` during Navigation still resolves its one-shot active effect exactly once in the same frame.
- **Independent cooldowns & speed scaling:**
  - `SkillCooldowns` (`BTreeMap<SkillId, f32>`) tracks per-skill cooldown remaining independently of movement speed and global action lock.
  - Cooldown for offensive skills starts when `Active` commits (so cancelling a windup with Evade does not consume the skill's cooldown); Evade starts its cooldown on initiation (and is non-cancellable).
  - `scales_with_action_speed: true` scales `Windup`/`Active`/`Recovery` progression by `sanitize_action_speed_multiplier` (`0.0..=10.0`), leaving flat damage, cooldown recovery, and fixed Evade distance/timing unscaled.
- **Movement policies per phase (`MovementPolicy`):**
  - `FullyMobile`: normal click-to-move continues uninhibited.
  - `MovementReduced { speed_multiplier }`: active route continues at reduced speed.
  - `StationaryCommitted`: stops active click-to-move on entry and suppresses locomotion during that phase.
  - `MovementProducing`: action owns `NavGrid2d`-validated displacement (`Evade`). This policy is supported only during `Active`; `ActionSpec::validate` rejects it in `Windup` or `Recovery` because the runtime creates and advances displacement only during the active window.
- **Cancellation matrix (`PhaseCancellationPolicy`):**
  - Evaluated explicitly per phase (`windup`, `active`, `recovery`) against `ActionInterruptReason::{PlayerMove, Evade, SkillReplace, IncomingDamage, CombatantDied, ExternalCancel}` (with explicit `damage_cancels_windup: false` on all Phase 3 baseline skills).

---

## 5. Initial Phase 3 Skills (`assets/data/skills/*.ron`)

All tuning values are **provisional** and authored in validated RON files under `game/assets/data/skills/`:

| Skill ID | Shape & Targeting | Windup / Active / Recovery / CD (s) | Damage | Movement Policy | Cancellation Rules |
|---|---|---|---:|---|---|
| `skill.basic_strike` | `Directional`, `MeleeSector(range: 2.1m, half_angle: 55 deg)` | `0.16 / 0.08 / 0.22 / 0.0` | `12.0` | Windup & Active: `StationaryCommitted`; Recovery: `MovementReduced(0.55)` | `Evade` cancels Windup & Recovery; `PlayerMove` cancels Recovery |
| `skill.heavy_strike` | `Directional`, `MeleeCapsule(range: 2.7m, half_width: 0.75m)` | `0.42 / 0.10 / 0.38 / 1.40` | `28.0` | All phases: `StationaryCommitted` | High commitment: `Evade` cancels Windup & Recovery; `PlayerMove` cannot cancel any phase |
| `skill.area_burst` | `GroundTargeted(max_range: 7.5m)`, `Circle(radius: 2.2m)` | `0.28 / 0.10 / 0.28 / 2.60` | `22.0` | Windup & Active: `StationaryCommitted`; Recovery: `MovementReduced(0.45)` | `Evade` cancels Windup & Recovery; `PlayerMove` cancels Recovery |
| `skill.evade` | `Directional`, `Circle(radius: 0.05m)` (utility) | `0.02 / 0.22 / 0.14 / 1.10` | `0.0` | Windup & Recovery: `StationaryCommitted`; Active: `MovementProducing` (`4.2m`, `grants_invulnerability: false`) | Non-cancellable during Evade (except death) |

---

## 6. Enemy Telegraph & Combat Lifecycle (ADR-P015)

- **State machine (`EnemyAiState`):** `Idle -> Chasing -> Telegraphing -> Attacking -> Recovery -> Returning -> Dead`.
- **Telegraph commitment:** When within `trigger_range` and off cooldown, enemy locks `committed_origin`, `committed_yaw`, and `committed_shape` and enters `Telegraphing`. No homing/re-aiming occurs once `Telegraphing` begins.
- **Spatial strike resolution:** On entering `Attacking`, `resolve_strike` fires once, evaluating `shape_hits_target` against the player's current planar position and body radius (`0.35 m`). If the player moved or Evaded out of the committed geometry, the strike misses (`0.0` damage).
- **Leash & Return:** Exceeding `leash_radius` from spawn `home_position` (outside an active `Attacking` strike) transitions to `Returning` along `NavGrid2d` back to `home_position` (returning to `Idle` on arrival, or re-engaging if player returns inside `aggro_radius`).
- **Two courtyard enemy variants (`assets/data/enemies/*.ron`):**
  1. `enemy.ashen_stalker` (`(-4.0, -5.5)`): HP `50`, move `2.8 m/s`, aggro `9.0 m`, leash `18.0 m`, `MeleeSector(1.9m, 55 deg)`, telegraph `0.55 s`, damage `8.0`, cooldown `1.10 s`.
  2. `enemy.ashen_mauler` (`(2.5, -6.0)`): HP `75`, move `2.3 m/s`, aggro `9.5 m`, leash `18.0 m`, `MeleeCapsule(2.4m, 0.85m)`, telegraph `0.85 s`, damage `14.0`, cooldown `1.65 s`.

---

## 7. Authoritative ECS Schedule (`Update` during `AppState::InWorld`)

```text
GameplaySet::Input
  └─ sample cursor world aim, enemy selection (LMB), move intent (LMB), and action intents (RMB/Q/W/Space)
GameplaySet::Navigation
  └─ process player action requests & cancellations, click-to-move routing, and enemy chase/return navigation
GameplaySet::Movement
  └─ step player nav locomotion (subject to MovementPolicy) and enemy chase/return locomotion
GameplaySet::Combat
  ├─ tick player ActionRuntime and resolve player action transitions / spatial strikes
  ├─ step active Evade displacement after player action transitions
  └─ resolve enemy telegraph/strike lifecycles after Evade has updated the player position
GameplaySet::CameraFollow
  └─ smooth camera follow and zone-edge clamping
GameplaySet::VisualSync
  └─ update click marker, selection ring, action cues, Area Burst ground ring, Evade trail, enemy telegraph footprint, health bars, hit flashes, and death despawn
```

---

## 8. Content Validation (`arpg_content`, `arpg_content_check`)

- Schema version: `CURRENT_CONTENT_VERSION = 1`.
- RON directories under `assets/data/`:
  - `zones/*.ron` (`ZoneMetadata`, `zone.<name>`)
  - `skills/*.ron` (`SkillDefinition`, `skill.<name>`)
  - `enemies/*.ron` (`EnemyArchetypeDefinition`, `enemy.<name>`)
- Cross-bundle & schema validation rejects:
  - Unsupported `content_version`
  - Duplicate IDs across any records
  - Empty `display_name`
  - Invalid skill definitions (negative damage, negative/non-finite durations, non-positive melee/AoE radii/angles/ranges, invalid Evade displacement or speed multiplier, non-finite values)
  - Invalid enemy definitions (non-positive HP/speed/aggro, `leash < aggro`, invalid telegraph/active/recovery/cooldown timings, invalid attack geometry, non-finite values)

---

## 9. Explicit Phase 3 Exclusions

Do **not** implement in Phase 3:
- Passive skill trees, character levels, or XP progression
- Full support-gem/socket/link customization systems
- Inventory, equipment, item drops, loot filters, or crafting
- Full armor/evasion/resistance/critical/status-ailment math matrices
- Boss encounters, campaign zone transitions, or multi-zone saves
- WASD movement, controller input, production HUD/menus, audio, or final skeletal animations

---

## 10. Automated & Manual Verification Plan

### Pure-domain unit tests (`arpg_domain`)
- `SkillId` and `EnemyArchetypeId` namespace validation.
- All `ActionPhase` transitions (`Idle -> Windup -> Active -> Recovery -> Completed` and `Interrupted`), single-resolution `Active` window invariant under normal and large clamped `dt`, and independent per-skill cooldown tracking.
- Action cancellation matrix across `PlayerMove`, `Evade`, `SkillReplace`, and `CombatantDied`.
- `MovementPolicy` effects on locomotion.
- Spatial geometry checks (`MeleeSector`, `MeleeCapsule`, `Circle`) for hits, misses, and boundary angles/distances.
- `Evade` grid-stepped displacement, wall/pillar blocking without teleportation, and `grants_invulnerability: false` semantics.
- Enemy lifecycle (`Idle -> Chasing -> Telegraphing -> Attacking -> Recovery -> Returning -> Dead`), locked non-homing telegraph geometry, and invalid-config rejection.

### Content & CLI validator tests (`arpg_content`, `arpg_content_check`)
- Valid `assets/data` and `tests/fixtures/valid` containing zones, skills, and enemies.
- Rejection fixtures for invalid skill damage/durations/radii, invalid enemy telegraph/leash configs, duplicate IDs, and unsupported schema versions.

### Headless Bevy integration tests (`arpg_app`)
- Enemy selection sets `CombatTargetSelection` without attacking or moving.
- Ground click-to-move navigates without issuing an attack.
- Explicit Basic Strike, Heavy Strike, Area Burst, and Evade inputs execute and apply spatial damage / grid displacement.
- Evade stops before obstacles (`NavGrid2d`) rather than teleporting across blocked cells.
- Player dodging out of an enemy's committed telegraph takes zero damage; staying inside (or evading through with `grants_invulnerability: false`) takes damage.
- Ground move cancels Basic Strike recovery (`MovementReduced`/cancel) without cancelling Heavy Strike windup; Evade cancels Heavy Strike windup.
- Enemy telegraph visual state, hit flash, enemy death cleanup, player death lock, and simultaneous two-enemy variant combat.

### Native manual smoke test (Rust-enabled host required)
1. Launch `cargo run -p arpg_app` and verify courtyard, player, and both distinct enemies (`Ashen Stalker` and `Ashen Mauler`) spawn cleanly.
2. Left-click an enemy: verify target ring appears, player does NOT move or auto-attack.
3. Left-click/hold ground: verify responsive click-to-move clears target and navigates around pillars.
4. Aim cursor and press `RMB` (`Basic Strike`), `Q` (`Heavy Strike`), and `W` (`Area Burst`): verify distinct visuals, timings, cooldowns, and spatial hits against enemies without requiring selection.
5. Let an enemy telegraph appear (`Telegraphing` ground shape), then press `Space` (`Evade`) perpendicular to the telegraph: verify player dashes along clear space, stops if blocked by a pillar, and avoids the strike.
6. Defeat both enemies and verify death feedback and cleanup; test player defeat stops all actions cleanly.

---

## 11. Phase 3 Acceptance Criteria

Phase 3 is **Accepted** only when all of the following are verified with executed evidence on a Rust-enabled host:
1. `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, and `cargo clippy --workspace --all-targets` pass cleanly.
2. `cargo run -p arpg_content_check -- assets/data` succeeds on all zones, skills, and enemy archetypes.
3. All Phase 3 pure-domain, content, and headless Bevy integration tests pass.
4. Native `cargo run -p arpg_app` manual smoke test passes with no regression to Phase 1 movement/camera or Phase 2 health/damage/feedback.
5. `docs/PROJECT_STATUS.md`, `docs/AUDIT_FINDINGS.md`, and `docs/DECISIONS.md` record actual test evidence and any remaining limitations.
