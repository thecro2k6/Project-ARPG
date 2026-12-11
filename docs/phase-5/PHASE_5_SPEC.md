# Phase 5 Specification — Character Progression

**Status:** Source implementation includes persistent enemy reward ledger (R-030 corrected); compilation, runtime, and native validation not yet completed; the latest app changes remain uncompiled
**Last updated:** 2026-12-11
**Related decisions:** `ADR-009`, `ADR-010`, `ADR-P016`, `ADR-P019`, `ADR-P022`, `ADR-P023`, `ADR-P024`, `ADR-P025`, `ADR-P026`, `ADR-P027`, `ADR-P028`

## 1. Purpose

Phase 5 delivers a bounded, deterministic, data-driven character progression slice integrated end-to-end with Phase 1–4 movement, action combat, equipment, UI, and persistence under `/game`:

1. Combat kills award enemy XP strictly once per stable authored enemy spawn identity; paid enemy spawns remain cleared across restart/load.
2. XP accumulates cleanly across single and multiple level thresholds up to a bounded cap (`Level 10`).
3. Leveling up awards attribute points (`+2/level`) and passive skill points (`+1/level`) without granting free HP heals.
4. Players allocate and refund `Might`, `Vitality`, and `Agility` and traverse a connected data-driven passive DAG (`assets/data/passives/*.ron`).
5. Progression modifiers combine cleanly with Base stats, External modifiers, and Equipment through one unified stat aggregation path affecting live combat damage, maximum HP, movement speed, and action speed.
6. Players inspect and modify progression via an interactive `[P]` Character Progression overlay with explicit `UiInputCapture` world-input protection.
7. `SaveFileV3` persists and restores full progression state and the paid-enemy reward ledger atomically alongside inventory, equipment, health, and position, while explicitly migrating existing `SaveFileV1` and `SaveFileV2` saves.

---

## 2. Explicit Scope & Exclusions

### In Scope
- Deterministic `arpg_domain` progression modules (`attributes`, `passives`, `progression`, `PassiveNodeId`) with zero Bevy dependencies.
- Data-driven `xp_reward: u32` on enemy definitions (`assets/data/enemies/*.ron`) and validation in `arpg_content` / `arpg_content_check`.
- Data-driven passive node definitions (`assets/data/passives/*.ron`) with duplicate, prerequisite, cycle, and reachability validation.
- Single-fire `EnemyXpAwarded` XP grant in `GameplaySet::Combat` + `PlayerLevelUpMessage`, guarded by a persistent `BTreeSet<EnemySpawnId>` ledger.
- Stable authored spawn IDs on encounter slots; duplicate IDs are rejected and previously paid spawns are not respawned after ledger restoration.
- Startup restores only the reward ledger before `spawn_enemies`; full player state remains explicitly restored through `[F9]`.
- `SaveFileV3` migration from V1/V2 defaults historical reward identities to an empty set because older schemas did not record them.
- Unified stat aggregation (`Base + Progression (Attributes + Passives) + External + Equipment`) via `aggregate_character_stats_with_progression`.
- Functional `[P]` Progression UI panel (XP/level readout, derived stat preview, attribute `+`/`-`, passive node Allocate/Refund, 2-step Respec confirmation, and world input lock).
- `SaveFileV2` (`SAVE_SCHEMA_VERSION = 2`) RON persistence + explicit `SaveFileV1 -> SaveFileV2` migration + full invariant validation on load.

### Explicit Exclusions
- A very large passive-skill constellation with hundreds of nodes and specialized sub-graphs.
- Character classes, ascendancies, or starting class selection.
- Skill gems, support gems, skill levels, or active skill acquisition.
- Crafting, orb/currency systems, vendor economy, or gold-priced respecs.
- New equipment slots beyond `Weapon`, `Armor`, and `Trinket`.
- Expanded combat matrices (armour, evasion rating, elemental resistances, ailments, mana/flasks).
- Campaign zones, transitions, multiplayer, WASD/controller movement.

---

## 3. Domain Rules & Formulas (`arpg_domain`)

### 3.1 Identifiers
- `PassiveNodeId` (`arpg_domain::ids`): validated lowercase `passive.<snake_case>` identifier (max 64 chars, no whitespace or trailing underscores).

### 3.2 XP & Leveling (`arpg_domain::progression`)
- Starting state: `level = 1`, `xp = 0`, `available_attribute_points = 0`, `available_passive_points = 0`.
- `MAX_CHARACTER_LEVEL = 10`.
- `ATTRIBUTE_POINTS_PER_LEVEL = 2`.
- `PASSIVE_POINTS_PER_LEVEL = 1`.
- Level threshold function `xp_required_for_next_level(level: u32) -> Option<u64>`:
  - For `1 <= level < 10`: `Some(100 * u64::from(level))` (`100, 200, 300, ..., 900`; cumulative total to Level 10 = `4500`).
  - For `level >= 10` or `level == 0`: `None`.
- `award_xp(amount: u64)`:
  - Rejects `0` XP (`ProgressionError::InvalidXpAward`).
  - Uses overflow-safe `u64` addition and iterates thresholds monotonically.
  - Multi-level carryover: excess XP above `xp_required_for_next_level(L)` applies cleanly to `L + 1`.
  - Cap clamp: upon reaching `MAX_CHARACTER_LEVEL`, `xp` clamps to `0` (`clamped_at_max = true`) and subsequent XP awards preserve `level == 10, xp == 0` without overflow.
  - Each level gained grants `+2` attribute points and `+1` passive point.
  - Returns `XpAwardOutcome { awarded_xp, previous_level, new_level, levels_gained, current_xp, next_level_xp, clamped_at_max }`.

### 3.3 Bounded Attributes (`arpg_domain::attributes`)
- Three non-overlapping attributes (`AttributeId`):
  - `Might`: base `5`, max `50`. Grants **`+1.5 FlatStrikeDamage`** and **`+0.03 (+3%) PercentStrikeDamage`** per allocated point above base `5`.
  - `Vitality`: base `5`, max `50`. Grants **`+8.0 MaxHealthBonus`** per allocated point above base `5`.
  - `Agility`: base `5`, max `50`. Grants **`+0.02 (+2%) ActionSpeedPercent`** and **`+0.015 (+1.5%) MovementSpeedPercent`** per allocated point above base `5`.
- Starting Level-1 `5/5/5` values contribute `0.0` modifiers, preserving exact Phase 1–4 baselines (`100.0` HP, `0.0` flat damage, `1.0x` multipliers).
- Operations:
  - `allocate_attribute(attr)`: requires `available_attribute_points >= 1` and `current < MAX_ATTRIBUTE_VALUE (50)`.
  - `refund_attribute(attr)`: requires `current > BASE_ATTRIBUTE_VALUE (5)`; decrements attribute by `1` and refunds `+1` available attribute point.

### 3.4 Passive Graph (`arpg_domain::passives`)
- Each `PassiveNodeDefinition` has `id: PassiveNodeId`, `display_name: String`, `description: String`, `point_cost: u32 (>= 1)`, `prerequisites: Vec<PassiveNodeId>`, `modifiers: Vec<StatModifier>`.
- `PassiveCatalog::new(nodes)` rejects:
  - Empty node lists or duplicate `PassiveNodeId`s.
  - Empty `display_name` or `description`, `point_cost == 0`, empty `modifiers`, or invalid/non-finite `StatModifier` values.
  - Self-prerequisites or missing prerequisite `PassiveNodeId`s.
  - Any cycle anywhere in the directed prerequisite graph.
  - Any node outside the single weakly connected component containing the first root (connectivity traverses prerequisite and dependent edges). Multiple root nodes are permitted only when they belong to that same connected component.
- Allocation & refund rules:
  - `allocate_passive(id, catalog)`: rejects unknown node, already allocated node, unallocated prerequisites, or insufficient `available_passive_points`. Deducts `node.point_cost` and inserts `id`.
  - `refund_passive(id, catalog)`: rejects unknown or unallocated node, and **rejects if any currently allocated node lists `id` as a prerequisite** (graph prerequisite invariants cannot be broken). Restores `node.point_cost`.
  - `respec_all(catalog)`: resets attributes to `5/5/5`, clears all allocated passives, and restores exact earned attribute points (`(level - 1) * 2`) and passive points (`level - 1`) atomically at `0` cost (reserved for future currency cost when economy/vendors exist).

The runtime `CharacterProgression` aggregate is intentionally not directly Serde-deserializable. Save restoration must use `SavedProgression::to_domain` / `CharacterProgression::from_parts_validated` against the active `PassiveCatalog`, preventing deserialization from bypassing progression invariants.

### 3.5 Authored Passive Graph Layout (`assets/data/passives/*.ron`)
1. `passive.battle_origin` (root, cost `1`): `+10.0 MaxHealthBonus`, `+1.0 FlatStrikeDamage`
2. `passive.heavy_impact` (prereq: `passive.battle_origin`, cost `1`): `+2.5 FlatStrikeDamage`, `+0.10 PercentStrikeDamage`
3. `passive.keen_edge` (prereq: `passive.heavy_impact`, cost `1`): `+0.15 PercentStrikeDamage`, `+0.05 ActionSpeedPercent`
4. `passive.iron_constitution` (prereq: `passive.battle_origin`, cost `1`): `+24.0 MaxHealthBonus`
5. `passive.unyielding_frame` (prereq: `passive.iron_constitution`, cost `1`): `+36.0 MaxHealthBonus`, `+0.08 PercentStrikeDamage`
6. `passive.fleet_footwork` (prereq: `passive.battle_origin`, cost `1`): `+0.10 MovementSpeedPercent`, `+0.04 ActionSpeedPercent`
7. `passive.combat_tempo` (prereqs: `passive.fleet_footwork`, `passive.heavy_impact`, cost `1`): `+0.10 ActionSpeedPercent`, `+2.0 FlatStrikeDamage`

### 3.6 Enemy XP Configuration
- `EnemyCombatConfig.xp_reward: u32` (`> 0` and `<= 100_000`, validated in `EnemyCombatConfig::validate()`).
- Baseline courtyard values:
  - `enemy.ashen_stalker`: `xp_reward = 60`
  - `enemy.ashen_mauler`: `xp_reward = 110`
  - Defeating both courtyard enemies yields `170 XP` → Level `2` with `70 / 200` XP, `+2` attribute points, `+1` passive point.

### 3.7 Unified Stat Aggregation (`arpg_domain::stats`)
- `aggregate_character_stats_with_progression(base, progression_mods, external, equipment, catalog)` combines:
  - `max_health = (base.max_health + progression + external + equipment).clamp(1.0, 100_000.0)`
  - `flat_strike_damage = (base + progression + external + equipment).max(0.0)`
  - `damage_multiplier = (1.0 + base_pct + progression_pct + external_pct + equipment_pct).clamp(0.1, 10.0)`
  - `movement_speed_multiplier = (base + progression_pct + external_pct + equipment_pct).clamp(0.1, 5.0)`
  - `action_speed_multiplier = (base + progression_pct + external_pct + equipment_pct).clamp(0.1, MAX_ACTION_SPEED_MULTIPLIER)`
- `compute_effective_skill_damage(0.0, &breakdown) == 0.0` guarantees utility `skill.evade` never deals damage regardless of progression bonuses.
- `Health::reconcile_max_health` preserves `current_hp` up to `new_max` without healing on level-up, `Vitality`, or passive HP increases.

---

## 4. Content Loading & Strict Failure Policy (`arpg_content`, `arpg_content_check`, `arpg_app`)

- `EnemyContentDefinition` includes `xp_reward: u32`; `validate_bundle` rejects `xp_reward == 0 || xp_reward > 100_000`.
- `PassiveNodeContentDefinition` loaded from `assets/data/passives/*.ron`. When `passives/` directory exists, at least one valid passive RON file must be present and pass cross-node validation (duplicate IDs, missing prerequisites, self-links, cycles, unreachability, invalid modifiers).
- **Strict invalid-content rule:** In `arpg_app`, `GamePassiveCatalog` attempts to load `assets/data/passives`. If `assets/data` exists and fails RON parsing or validation, `GamePassiveCatalog` records the error and exposes an empty/error state instead of silently replacing broken authored progression data with built-in defaults.

---

## 5. Runtime Integration & UI (`arpg_app`)

- `PlayerProgression` component on `Player` stores `CharacterProgression` alongside `PlayerInventory`, `PlayerEquipment`, `PlayerBaseStats`, and `PlayerEffectiveStats`.
- `award_xp_on_enemy_death` runs in `GameplaySet::Combat` on `Query<(Entity, &EnemyCombatConfigComponent), (With<Enemy>, Added<CombatantDead>, Without<EnemyXpAwarded>)>` and immediately inserts `EnemyXpAwarded` so each enemy death awards XP **strictly once**, emits `PlayerLevelUpMessage` once per level-up trigger (`levels_gained >= 1`), and preserves current HP.
- `sync_player_effective_stats` runs reactively on `Changed<PlayerProgression> | Changed<PlayerEquipment> | Changed<PlayerBaseStats> | Added<PlayerEffectiveStats>` (never recalculating unconditionally every frame).
- `ProgressionCommandRequest` processes `AllocateAttribute`, `RefundAttribute`, `AllocatePassive`, `RefundPassive`, and `RespecProgression` atomically and records structured status feedback.
- **`[P]` Progression UI Overlay (`ProgressionPanelState`):**
  - Toggle via `P` (`ActionBindings.toggle_progression_key`) or top HUD `Char [P]` button. Opening Progression closes Inventory (and vice-versa) for uncluttered framing.
  - `UiInputCapture::blocks_world_input(inventory_open || progression_open)` prevents LMB movement/enemy selection and world-aimed attacks while open or hovered.
  - Displays: Level / `XP / Next` / unspent Attribute & Passive points, derived effective stats (`Max HP`, `Flat + Mult Dmg`, `Move`, `Action`), `Might`/`Vitality`/`Agility` with `+` Allocate / `-` Refund buttons and per-point bonus preview, all 7 passive nodes with prerequisite labels, modifier summary, live state (`ALLOCATED` / `AVAILABLE` / `NEED PTS` / `LOCKED`), functional `Allocate` / `Refund` buttons, and a 2-step `Respec All` -> `Confirm Respec` confirmation flow.

---

## 6. Versioned Persistence & Save Migration (`SaveFileV3`)

- `SAVE_SCHEMA_VERSION = 3`.
- `SaveFileV3` persists:
  - All `SaveFileV2` player state (inventory, equipment, progression, health, position, item ID counter).
  - `paid_enemy_xp: BTreeSet<EnemySpawnId>`, containing stable authored enemy spawn IDs whose XP reward has already been consumed.
- Encounter slots use stable IDs such as `spawn.courtyard_ashen_stalker` and `spawn.courtyard_ashen_mauler`. These IDs are not derived from Bevy `Entity` values or vector positions; changing an ID intentionally creates a new reward identity. Duplicate IDs in one encounter configuration are skipped with an error.
- Before enemy spawning on `OnEnter(InWorld)`, the runtime reads the configured save envelope and restores its paid-enemy ledger. Enemy spawns already present in that ledger are omitted from the encounter. Full player state remains explicitly loaded through `[F9]`.
- `parse_and_migrate_save_ron(&str)` supports:
  - `schema_version == 3`: parse `SaveFileV3`.
  - `schema_version == 2`: parse `SaveFileV2`, migrate to V3, and initialize the ledger to empty.
  - `schema_version == 1`: parse `SaveFileV1`, migrate through V2 to V3, initialize baseline progression, and initialize the ledger to empty.
  - Unsupported/future versions are rejected.
- Older V1/V2 saves cannot reveal which enemies were previously killed because they never stored reward identities. Their migration therefore starts with an empty ledger; the anti-repeat guarantee applies to kills recorded in V3 and subsequent saves.
- Load restoration validates all inventory/equipment item invariants, progression invariants, health against recomputed effective max HP, finite/walkable position, and restores the reward ledger as part of the same validated snapshot. F9 also despawns any already-present enemy whose stable spawn ID is in the restored ledger. Failed loads leave the live ledger and player state untouched.
- Save writes continue using R-021 `write_save_atomically`. The save branch captures the ledger and reconciles effective stats/health before serialization.

## 7. Acceptance Criteria & Verification

1. Defeating `Ashen Stalker` (`60 XP`) awards `60 XP` strictly once (`0 -> 60`), and its stable encounter identity remains marked as already rewarded after saving and closing the application; startup restores the ledger before spawning and omits that enemy from the encounter. defeating `Ashen Mauler` (`110 XP`) advances to `Level 2` (`70/200 XP`) with `+2` attribute points and `+1` passive point without refilling lost HP.
2. Multi-threshold XP awards advance across consecutive levels with exact carryover and cap cleanly at `Level 10` (`xp = 0`).
3. Allocating/refunding `Might`, `Vitality`, and `Agility` and passive nodes immediately updates live `PlayerEffectiveStats`, attack damage, max HP, movement speed, and action speed while preserving equipped gear bonuses and keeping `Evade` damage at `0.0`.
4. Prerequisite-violating passive allocations and dependent-breaking refunds fail cleanly without mutating progression; 2-click Respec restores full earned points cleanly.
5. `[P]` Progression UI blocks world movement/attacks cleanly via `UiInputCapture` while open or hovered.
6. Saving (`SaveFileV3`) and loading preserves XP, level, attributes, allocated passives, unspent points, paid enemy identities, inventory, equipment, health, and position identically; V1/V2 RON files migrate cleanly; malformed or inconsistent saves fail cleanly without corrupting live state.
7. `cargo test --workspace`, `cargo clippy --workspace --all-targets`, `cargo run -p arpg_content_check -- assets/data`, and native `cargo run -p arpg_app` smoke test verify the build in a Rust-enabled PC environment (marked `NOT RUN` until executed locally).
