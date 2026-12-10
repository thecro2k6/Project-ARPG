# Architecture and Product Decision Log

This is the authoritative record of decisions that materially constrain product behavior, architecture, or workflow. Update it when a decision changes; do not silently rewrite history.

## Status definitions

- **Accepted:** approved baseline; changes require an explicit superseding decision.
- **Provisional:** preferred direction, subject to validation before implementation hardens it.
- **Open:** not decided; implementation must not assume an answer.
- **Superseded:** replaced by a later decision; retained for history.

## Accepted decisions

| ID | Decision | Rationale / consequence |
|---|---|---|
| ADR-001 | Single-player is the initial product mode. | Avoids networking, server authority, matchmaking, and online-service scope. |
| ADR-002 | Use Rust and Bevy for the game runtime. | Establishes the implementation language and engine. |
| ADR-003 | Use a 3D fixed-angle isometric-style camera. | Defines the core presentation and spatial interaction model. |
| ADR-004 | Use click-to-move controls. | Establishes the primary navigation interaction. |
| ADR-005 | Use handcrafted connected zones rather than an open world. | Controls content scope and supports authored encounter pacing. |
| ADR-006 | Target a realistic dark-fantasy visual direction. | Guides art and presentation decisions. |
| ADR-007 | Keep the existing Google AI Studio workbench at repository root and place the Rust game workspace under `/game`. | Prevents Rust scaffolding/export from overwriting the existing React/Vite application. |
| ADR-008 | The Bevy runtime is authoritative; Three.js is a workbench/prototyping tool only. | Prevents two competing implementations of gameplay. |
| ADR-009 | Keep core domain rules independent of Bevy where practical. | Enables fast deterministic tests and limits engine coupling. |
| ADR-010 | Use explicit versioned save DTOs, not direct ECS-world serialization. | Makes persistence intentional and migration-capable. |
| ADR-012 | Original Project ARPG material is governed by the custom Project ARPG Non-Commercial Attribution and Modification Notice Licence. Private/personal and other strictly non-commercial use, including compliant non-commercial forks, is permitted. Public forks/implementations must credit and link the original repository and explicitly disclose modifications. Commercial use requires prior express written permission; any fee and terms are separately negotiated. Third-party materials retain their own licences. | Protects commercial rights while allowing non-commercial study, personal use, and attributed community modifications. The licence is source-available and is not an OSI-approved open-source licence. Earlier versions of the Rust workspace carried an MIT/Apache-2.0 dual-licence notice; rights already granted under those earlier terms are not retroactively revoked. |

## Provisional decisions

| ID | Direction | Validation required |
|---|---|---|
| ADR-P001 | Rust edition 2024. | Confirm compatibility with selected stable toolchain and dependencies when workspace is created. |
| ADR-P002 | RON for authored structured content. | Validate editor ergonomics, schema evolution, and diagnostics. |
| ADR-P003 | **Superseded by ADR-P022:** JSON for save DTO serialization/debugging. | Superseded in Phase 4 to avoid adding `serde_json` while unifying structured persistence on `ron` `0.12`. |
| ADR-P004 | glTF/GLB as the initial 3D asset interchange format. | Validate Bevy asset pipeline and import requirements. |
| ADR-P005 | Initial GPU reference is GTX 970-class 4 GB VRAM; aim toward 1080p/60 FPS. | Profile representative scenes; establish measurable budgets. |
| ADR-P006 | Target Bevy `=0.20.1` and Rust toolchain `1.97.1` (`game/Cargo.toml`, `game/rust-toolchain.toml`). | Pending local `cargo generate-lockfile`, `cargo check`/`test`/`clippy`, and native Vulkan smoke test on a Rust host before promoting to Accepted. |
| ADR-P007 | Use 2D uniform grid A* (`0.50 m` cells, `agent_radius` obstacle inflation, no corner cutting, LOS string-pulling) in `arpg_domain` with no external navigation dependency. | Validate routing, obstacle avoidance, and feel in Phase 1; swap to multi-layer navmesh later only if vertical/multi-level zones require it. |
| ADR-P008 | Smooth fixed-angle camera follow (`CameraFollowConfig`: exponential damping `smoothing = 10.0 s⁻¹`, `camera_edge_margin = 8.0 m` zone-edge clamping, spawn snap; Phase 0 projection defaults retained, no free camera rotation). | Validate readability, framing near zone borders, and absence of stutter during Phase 1 native smoke testing. |
| ADR-P009 | Provisional PoE1-inspired responsive click-to-move: move-only LMB press/hold retargeting (`0.15 m` same-cell threshold), persistent destination on release, scalar speed along active segment (zero lateral momentum on direction changes), crisp arrival (`0.10 m` arrival / `0.15 m` waypoint tolerance, `18 rad/s` turn rate), and `effective_speed = base * movement_speed_multiplier * action_speed_multiplier` (finite `>= 0.0`). Initial base speed `3.7 m/s`; acceleration `80 m/s²`; deceleration `120 m/s²`. | These are Project ARPG tuning hypotheses, not PoE1 internal constants. Validate control feel, obstacle traversal, animation coupling, and overshoot in Phase 1 native tests; retain tunability. |
| ADR-P010 | Schedule ordered gameplay systems in an `Update` chain (`GameplaySet::{Input, Navigation, Movement, Combat, CameraFollow, VisualSync}`, extended in Phase 2 from the Phase 1 5-stage chain). | Eliminates 1-frame camera-raycast skew and input latency compared to `PostUpdate` input handling while keeping `Projection` sync isolated to `CameraConfig` changes and ordered before `follow_player_camera`; verify in ECS and native tests. |
| ADR-P011 | Phase 2 uses a deliberately small flat-damage melee loop: spherical upper-body enemy hit proxies (`radius = 0.72 m`, nearest-hit + `Entity::to_bits()` tie-break) with `LmbCaptureMode` separating enemy clicks from ground movement; target-aware player/enemy navigation via `NavGrid2d` (`0.75 m` retarget threshold); bounded action-speed timing (`0.0..=10.0`, flat damage unchanged); two courtyard melee enemies at `(-4.0, -5.5)` and `(2.5, -6.0)` (`move_speed = 2.8 m/s`) using `Idle -> Chasing -> Attacking -> Dead`; event-driven hit flash, strike cue, health bar, and enemy despawn after `0.60 s`. All initial health, damage, range, and timing values are provisional. | Proves targeting, approach, attack cadence, damage, enemy retaliation, and death feedback before introducing skills, defenses, damage types, or broader content. Validate in Phase 2 headless tests and native play test. |

| ADR-P012 | **Approved high-level direction:** combat is Path of Exile 2-inspired action combat in Project ARPG's own terms: explicit player-issued attacks/skills (enemy selection alone never attacks), spatially meaningful aiming/targeting, movement and actions with per-skill commitment rules, a responsive active evade, readable enemy telegraphs, and differentiated skill behaviours. The existing click-to-move baseline remains; combat inputs are separate. Phase 2's automatic repeat attack on selected target is a temporary foundation/test harness only, not the final combat interaction model. | Phase 3 must specify and implement the first playable action-combat slice, including explicit attack intent, per-skill action phases/cancellation, evade behaviour, spatial targeting, and testable enemy telegraphs. Validate native responsiveness, readability, and balance; do not copy proprietary values or assets. |
| ADR-P013 | **Phase 3 explicit action-combat input & spatial targeting contract (`ActionBindings`):** `LMB` selects enemies (inspection only, never attacks or moves) or drives click-and-hold ground navigation. Offensive and defensive actions require explicit inputs (`RMB` Basic Strike, `Q` Heavy Strike, `W` Area Burst, `Space` Evade, configurable in `ActionBindings`). Skills aim via per-frame cursor ground raycast (`CursorWorldAim`) and validate spatial shapes (`MeleeSector`, `MeleeCapsule`, `Circle`) rather than auto-hitting selected targets. | Replaces Phase 2's temporary selected-target auto-attack loop in runtime; validate cursor-aim ergonomics and input responsiveness during Phase 3 native testing. |
| ADR-P014 | **Phase 3 per-action lifecycle, movement, cancellation & no-i-frame Evade model:** Actions execute `Idle -> Windup -> Active -> Recovery -> Completed` (or `Interrupted`) with single-resolution strike guards, per-skill cooldowns (`SkillCooldowns`), explicit per-phase `MovementPolicy` (`FullyMobile`, `MovementReduced`, `StationaryCommitted`, `MovementProducing`), and explicit `PhaseCancellationPolicy`. `Evade` is a grid-stepped displacement (`4.2 m`) clamped against `NavGrid2d` with `grants_invulnerability: false`; avoidance is achieved by leaving enemy telegraph geometry before resolution. | Validate commitment timings, Evade obstacle sliding/stopping, and positional dodge feel natively before introducing stamina/charges or partial i-frame mechanics later. |
| ADR-P015 | **Phase 3 enemy telegraph lifecycle & encounter variation:** Enemy AI uses `Idle -> Chasing -> Telegraphing -> Attacking -> Recovery -> Returning -> Dead`. Enemies lock attack origin, yaw, and `AreaShape` on entering `Telegraphing` (no post-commit homing) and resolve once against player position on entering `Attacking`. Courtyard encounter pairs `enemy.ashen_stalker` (balanced sector cleave) and `enemy.ashen_mauler` (heavy telegraphed capsule smash). | Validate simultaneous telegraph readability and leash/return pacing in native testing. |
| ADR-P016 | **Data-driven RON skill & enemy archetype schemas:** Extend `arpg_content` (`CURRENT_CONTENT_VERSION = 1`) with `assets/data/skills/*.ron` (`SkillId`: `skill.<name>`) and `assets/data/enemies/*.ron` (`EnemyArchetypeId`: `enemy.<name>`), validating finite bounds, non-negative damage, positive shapes/ranges/timings, and unique IDs in `arpg_content_check`. | Validate schema ergonomics before adding Phase 4 items/loot RON definitions. |
| ADR-P017 | **Phase 4 item identity, categories, rarity & affix model:** Separate `ItemDefinitionId` (`item.<name>`), `ModId` (`mod.<name>`), and `LootTableId` (`loot.<name>`) from monotonic non-zero runtime `ItemInstanceId(u64)` tracked by `ItemInstanceIdGenerator`. Support `ItemCategory::{Weapon, Armor, Trinket, Supply}`, `ItemRarity::{Normal, Magic, Rare}` (0 / 1 / 2 distinct rolled affixes), and `StatId::{FlatStrikeDamage, PercentStrikeDamage, MaxHealthBonus, MovementSpeedPercent, ActionSpeedPercent}`. | Keeps item definitions data-driven while guaranteeing unique instance identity across drops, swaps, and saves. Validate balance and affix pool growth before Phase 5+. |
| ADR-P018 | **Phase 4 fixed-slot inventory & atomic equipment swaps:** Use a fixed `20`-slot `Inventory` (`INVENTORY_CAPACITY = 20`, 4x5 UI grid) and 3 `EquipmentSlot`s (`Weapon`, `Armor`, `Trinket`). `equip_from_inventory` swaps any already-equipped item atomically into the vacated inventory slot (succeeding even when inventory is full), while `unequip_to_inventory` requires a free slot and fails without mutating state. | Guarantees zero silent item loss, zero duplicate `ItemInstanceId`s, and clean failure semantics on full inventory. |
| ADR-P019 | **Phase 4 stat aggregation & non-healing max-health rule:** Compute `CharacterStatsBreakdown` as `Base + ProgressionIndependent + Equipment`. Equipment modifiers update max health, offensive strike damage (`(skill_damage + flat) * multiplier`, keeping 0-damage Evade at `0.0`), movement speed, and action speed. `Health::reconcile_max_health` preserves current HP up to `new_max` (clamping down if max shrinks) and never grants free heals on equip. | Connects gear directly to Phase 3 action combat without introducing level/attribute progression or silent healing exploits. |
| ADR-P020 | **Phase 4 deterministic loot & intentional world pickup interaction:** Use a pure-Rust `SplitMix64` `DeterministicRng` in `arpg_domain` (zero external RNG crate) seeded deterministically per enemy spawn rather than ECS `Entity` indices. Enemy death rolls loot strictly once (`EnemyLootDropped`), spawning non-blocking `WorldPickup` drops on walkable `NavGrid2d` ground. Collection requires explicit `LMB` pickup click or `[F]` key within `2.5 m` and leaves drops on the ground if inventory is full. | Ensures deterministic tests, zero accidental auto-vacuum, and safe full-inventory handling. |
| ADR-P021 | **Phase 4 minimal Bevy UI overlay & input capture:** Render a toggleable (`[I]`) `bevy::ui` Inventory/Equipment/Comparison/Save panel inside `arpg_app`. While pointer hovers interactive UI nodes or the panel is open, `GameplaySet::Input` blocks world click-to-move, enemy/pickup clicks, and world-aimed offensive skills. | Prevents stray movement or skill triggers during inventory management while keeping Phase 4 UI minimal and dependency-free. |
| ADR-P022 | **Phase 4 versioned save/load DTOs serialized in RON (supersedes ADR-P003):** Define `SaveFileV1` (`SAVE_SCHEMA_VERSION = 1`) in `arpg_domain::save` and serialize via workspace-existing `ron` (`0.12`) to `saves/player_save.ron` (`F5` / `F9` and UI buttons). Persists `next_item_instance_id`, inventory, equipment, bounded current health, and position; uncollected courtyard `WorldPickup`s are transient and cleared on reload. Runtime writes stage to a unique sibling temporary file, flush and sync it, then rename into place; platforms that cannot overwrite an existing destination use a backup/restore fallback. | Implements `ADR-010` with zero new Cargo dependencies and full catalog-backed load validation. Staged replacement protects against ordinary partial writes, but is not a universal power-loss transaction; see R-021. |

## Open decisions

- Final confirmation of exact Bevy version (`=0.20.1` provisional) and Rust toolchain pin (`1.97.1` provisional) via local Cargo verification and `Cargo.lock` generation.
- Full physics/collision beyond Phase 1 static-grid navigation (e.g., whether later phases require dynamic body physics or navmesh upgrades).
- Camera zoom range and wall/geometry occlusion fading (Phase 1 covers fixed-angle follow and zone-edge clamping only).
- Character archetypes, attributes, and resource model.
- Exact per-skill targeting/aiming rules, weapon attack sequences, action cancellation windows, evade collision/damage rules, combat resources, damage types, defenses, and statuses.
- Skill acquisition/customization and support/modifier mechanics.
- Item slots, rarity, affix model, crafting, and loot distribution.
- Passive progression design.
- Narrative setting, campaign structure, zone count, and endgame.
- UI framework and accessibility requirements.
- Audio pipeline, asset standards, and localization scope.
- Save migration policy details and backup behavior.

## New decision template

For a material decision, add:
- **ID and title**
- **Status and date**
- **Context/problem**
- **Decision**
- **Alternatives considered**
- **Consequences/trade-offs**
- **Affected documents, code, and migration steps**

Do not promote a provisional choice to accepted solely because a code generator selected it.
