# Phase 4 Specification — Equipment, Inventory, and Loot

**Status:** In progress — specification and Phase 4 `/game` implementation authored; Cargo compilation, Clippy, tests, content validation, and native PC smoke tests remain unexecuted pending a Rust-enabled host.  
**Last updated:** 2026-12-10  
**Target:** Authoritative Rust/Bevy runtime under `/game`  
**Prerequisite source:** Phase 1 navigation/movement/camera; Phase 2 health/damage/feedback; Phase 3 action combat, skills, Evade, and readable enemy telegraphs.  
**Validation note:** Phase 0–3 Cargo/native validation remains outstanding (`NOT RUN` / `NOT VERIFIED`). Phase 4 adds its own automated and manual validation debt until executed on a Rust-enabled host. Do not mark any phase **Accepted** without executed verification evidence.

---

## 1. Boundaries and Authority

- **Authoritative game runtime:** `/game` (`arpg_domain`, `arpg_content`, `arpg_content_check`, `arpg_app`).
- **Root workbench:** The React/TypeScript/Vite/Three.js application at repository root remains a prototype/tooling workbench only and is unchanged by Phase 4 gameplay.
- **No CI workflows:** Do not add GitHub Actions workflows or depend on CI checks.
- **Domain/ECS separation:** Item identity, rarity/affix validation, fixed-slot inventory rules, equipment slot/swap invariants, character stat aggregation, deterministic loot generation, and versioned save DTO schema/migration live in `arpg_domain` with zero Bevy dependencies. `arpg_app` owns world pickup entities, intentional pickup interaction, Bevy UI overlay/input capture, runtime stat synchronization, and save file I/O.

---

## 2. End-to-End Item Lifecycle

Phase 4 implements one complete vertical slice:

```text
Item & Affix Definition (RON)
  -> Deterministic Loot Table Roll on Enemy Death (once per death)
  -> World Pickup Entity Spawned on Walkable NavGrid2d Ground
  -> Intentional Player Pickup Interaction (LMB pickup click or [F] nearby pickup)
  -> Fixed-Capacity Inventory Storage (capacity = 20 slots)
  -> Evaluation & Stat Comparison in Minimal Inventory/Equipment Panel ([I])
  -> Atomic Equip / Replacement / Unequip Across 3 Equipment Slots
  -> Stat Aggregation Updating Max Health, Strike Damage, Move Speed, Action Speed
  -> Explicit Versioned Save / Load Persistence (RON SaveFileV1)
```

---

## 3. Item Identity, Categories, Rarity & Affixes (ADR-P017)

### 3.1 Identifiers
- **Definition ID (`ItemDefinitionId`):** Namespaced `item.<snake_case>` (e.g., `item.iron_cleaver`).
- **Modifier ID (`ModId`):** Namespaced `mod.<snake_case>` (e.g., `mod.of_brutality`).
- **Loot Table ID (`LootTableId`):** Namespaced `loot.<snake_case>` (e.g., `loot.ashen_stalker`).
- **Runtime Instance ID (`ItemInstanceId`):** Non-zero monotonic `u64` issued by `ItemInstanceIdGenerator` (`next_id >= 1`), persisted in `SaveFileV1` and advanced past the highest loaded instance ID on restore. Distinct from `ItemDefinitionId` and Bevy `Entity` handles.

### 3.2 Categories & Equipment Slots
| ItemCategory | Compatible EquipmentSlot | Stackable | Purpose in Phase 4 Slice |
|---|---|---|---|
| `Weapon` | `EquipmentSlot::Weapon` | No (`max_stack = 1`) | Flat & percentage strike damage, action speed |
| `Armor` | `EquipmentSlot::Armor` | No (`max_stack = 1`) | Bonus max health, defensive durability |
| `Trinket` | `EquipmentSlot::Trinket` | No (`max_stack = 1`) | Utility move speed, action speed, damage |
| `Supply` | None (not equippable) | Yes (`max_stack >= 1`) | Stackable shard/supply drops testing stack merge/split and equip rejection |

### 3.3 Rarity & Affix Model
- **`ItemRarity`:** `Normal` (0 rolled modifiers), `Magic` (1 rolled modifier), `Rare` (2 distinct rolled modifiers).
- **Modifier (`StatModifier`):** `{ stat: StatId, value: f32 }` where `StatId` is one of:
  - `FlatStrikeDamage` (finite, non-negative, added to positive-damage offensive skills)
  - `PercentStrikeDamage` (finite, e.g. `0.20` = `+20%` increased offensive skill damage)
  - `MaxHealthBonus` (finite, added to `PLAYER_MAX_HEALTH`)
  - `MovementSpeedPercent` (finite, additive multiplier on planar movement speed)
  - `ActionSpeedPercent` (finite, additive multiplier on `scales_with_action_speed` action phases)
- **Invariant:** Rolled modifiers on a single item instance must have unique `ModId` values, match the item's `ItemCategory`, and exactly match the rarity count (`Normal = 0`, `Magic = 1`, `Rare = 2`). Content validation rejects any loot entry that enables a rarity without enough distinct eligible affixes for that category. Stackable items (`max_stack > 1`) must remain Normal, cannot carry rolled instance modifiers, and merge only when `definition_id` and `rarity` match and `modifiers` are empty.

---

## 4. Inventory, Equipment & Stat Aggregation Rules (ADR-P018, ADR-P019)

### 4.1 Fixed-Slot Inventory (`Inventory`)
- **Capacity:** `INVENTORY_CAPACITY = 20` indexed slots (`0..20`, rendered as a 4x5 grid in UI).
- **Operations:**
  - `add_item`: merges onto existing matching stackable slots up to `max_stack`, then places remaining stacks or non-stackables into the first empty slot. Fails atomically with `InventoryError::Full` if the full quantity cannot fit; mutates nothing on failure.
  - `remove_at`, `move_or_merge`, `split_stack`: atomic slot transfers preserving item identity and rejecting zero/oversized splits or duplicate `ItemInstanceId`s.

**Catalog integrity:** Every item entering inventory or equipment must pass `ItemCatalog::validate_instance`. In addition to base definition, stack, rarity, and duplicate-ID checks, every rolled modifier must resolve to an authored `ModId`, be eligible for the item's category, and match the catalog display name, stat identity, and fixed magnitude. Inventory add/accept/insert/replace, equipment direct insertion/equip, and save restoration all use this validation boundary.

### 4.2 Equipment & Atomic Replacement (`EquipmentState`)
- **Slots:** `Weapon`, `Armor`, `Trinket`.
- **Equip (`equip_from_inventory`):**
  - Rejects empty slots, non-equippable categories (`Supply`), stackable quantities `!= 1`, or missing definitions without mutating state.
  - If target slot is empty: removes item from inventory slot and equips it.
  - If target slot is occupied: atomically swaps the previously equipped item into the vacated inventory slot (succeeds even when all 20 inventory slots are full).
- **Unequip (`unequip_to_inventory`):**
  - Requires at least one free inventory slot before mutating `EquipmentState`. Fails with `EquipmentError::InventoryFull` if full without dropping or deleting the equipped item.
- **Duplicate ID Prevention:** `Inventory` and `EquipmentState` verify that no `ItemInstanceId` exists twice across owned containers.

### 4.3 Stat Aggregation & Health Reconciliation
- **Aggregation:** `aggregate_character_stats(base, external, &equipment, &catalog)` sums `base + progression_independent + equipment_implicits + equipment_rolled_modifiers`:
  - `max_health = (base.max_health + total_max_health_bonus).max(1.0)`
  - `flat_strike_damage = (base.flat_strike_damage + total_flat_damage).max(0.0)`
  - `damage_multiplier = (1.0 + base.percent_strike_damage + total_percent_damage).clamp(0.1, 10.0)`
  - `movement_speed_multiplier = (base.movement_speed_multiplier + total_move_pct).clamp(0.1, 5.0)`
  - `action_speed_multiplier = (base.action_speed_multiplier + total_action_pct).clamp(0.1, 10.0)`
- **Skill Damage Integration:** Offensive skills (`base_skill_damage > 0.0`) compute `(base_skill_damage + flat_strike_damage) * damage_multiplier`. Zero-damage utility skills (`skill.evade`, `base_skill_damage == 0.0`) remain `0.0`. With empty gear, Phase 3 values are unchanged (`Basic Strike = 12.0`, `Heavy Strike = 28.0`, `Area Burst = 22.0`).
- **Non-Healing Health Reconciliation:** When `max_health` changes on equip/unequip/load:
  - Dead health remains `0.0` while `maximum` updates to `new_max`.
  - Living health preserves `current` up to `new_max` (`current = current.min(new_max)`). Equipping `+MaxHealthBonus` increases headroom without granting free healing; unequipping clamps `current` cleanly to `<= new_max`.

---

## 5. Deterministic Loot & World Pickups (ADR-P020)

- **Seeded PRNG (`DeterministicRng`):** Pure-Rust SplitMix64 generator in `arpg_domain` (no external RNG crate). World enemy drops derive seeds deterministically from `(encounter_seed ^ enemy_spawn_index)` so results are reproducible and independent of ECS `Entity` allocation order.
- **Loot Tables (`LootTable`):** Explicit `no_drop_weight: u32`, `min_rolls`..=`max_rolls`, and weighted `LootEntry` items with explicit `rarity_weights { normal, magic, rare }`. Supports empty drops (`no_drop_weight`) cleanly.
- **Enemy Death Trigger:** Rolled **strictly once** per enemy death when `CombatantDead` transitions alive -> dead (guarded by `EnemyLootDropped` component).
- **World Drop Placement & Interaction:**
  - Drops spawn on walkable `NavGrid2d` floor near the defeated enemy (`WorldPickup` + visual mesh + click proxy) and never mark `NavGrid2d` cells blocked.
  - **Intentional Collection:** Left-clicking a world pickup selects/approaches it and collects when within `PICKUP_INTERACT_RANGE = 2.5 m`; pressing `F` (`ActionBindings.pickup`) collects the nearest drop within `2.5 m`.
  - **Full Inventory Safety:** Attempting pickup when inventory is full leaves the `WorldPickup` entity untouched on the ground and displays a clear status message.

---

## 6. Minimal Bevy UI & Input Blocking (ADR-P021)

- **Toggle:** `I` (`KeyCode::KeyI`) toggles the Inventory & Equipment overlay (`InventoryPanelState.is_open`).
- **Displayed Information:**
  - Player summary: `HP current / max`, effective strike damage multiplier / flat bonus, move speed %, action speed %.
  - Equipped slots: `Weapon`, `Armor`, `Trinket` (clickable to select/inspect and unequip).
  - 20-slot inventory grid (`4x5`), colored subtly by `ItemRarity` (`Normal`, `Magic`, `Rare`), showing selected slot, item name, and stack count.
  - Inspector & comparison panel: shows selected item category, rarity, implicit + rolled modifiers, and stat deltas (`+`/`-`) against the currently equipped item in the compatible slot.
  - Action buttons: `Equip` / `Unequip`, `Save` (`F5`), `Load` (`F9`), `Close` (`I`).
  - Status/feedback line for equip errors, full inventory pickup refusal, and save/load outcomes.
- **Input Blocking:** While the pointer hovers an interactive UI element or `InventoryPanelState.is_open` is `true`, `GameplaySet::Input` suppresses world click-to-move ground requests, enemy/pickup raycast selection, and cursor-aimed offensive skill triggers (`RMB`/`Q`/`W`).

---

## 7. Explicit Versioned Save & Load Contract (ADR-P022)

- **Format & Path:** `SaveFileV1` (`SAVE_SCHEMA_VERSION = 1`) defined in `arpg_domain::save` using `serde`, serialized via workspace-existing `ron` (`0.12`) to `saves/player_save.ron` (`F5` Save, `F9` Load, plus UI buttons and headless round-trip helpers). Runtime writes use a unique same-directory temporary file, `write_all`, `flush`, and `sync_all` before rename. If the platform cannot replace an existing destination, the old file is moved to a sibling backup and restored if promotion fails. This is staged replacement, not a universal power-loss transaction; directory metadata is not explicitly synced and a crash during fallback may leave the prior save under its backup filename.
- **Persisted State:**
  - `schema_version: u32` (`1`)
  - `next_item_instance_id: u64`
  - `inventory_slots: Vec<SavedInventorySlot>`
  - `player_equipment: SavedEquipment`
  - `player_current_health: f32`
  - `player_position: [f32; 2]`
- **World Drop Scope Policy:** Uncollected `WorldPickup` ground drops are transient courtyard state and are **not** persisted in `SaveFileV1`; loading a save restores owned inventory, equipment, instance ID generator floor, health, and position cleanly and clears stale runtime world pickups.
- **Load Validation & Atomicity:** Deserialization validates schema version, item/modifier existence in `ContentBundle`, category/slot compatibility, stack limits, non-zero unique `ItemInstanceId`s, finite non-negative health, and walkable/bounded position before mutating any live ECS resource or entity. Corrupted or incompatible saves fail cleanly without corrupting active play.

---

## 8. Content Schemas & Catalog (`assets/data/`)

- `assets/data/modifiers/*.ron` (`ModId`: `mod.<name>`) — 5 initial affixes (`mod.of_brutality`, `mod.of_precision`, `mod.of_vitality`, `mod.of_haste`, `mod.of_swiftness`).
- `assets/data/items/*.ron` (`ItemDefinitionId`: `item.<name>`) — 6 initial definitions covering `Weapon` (`item.iron_cleaver`, `item.oak_maul`), `Armor` (`item.tattered_brigandine`, `item.warden_hauberk`), `Trinket` (`item.ashen_band`), and stackable `Supply` (`item.ashen_shard`).
- `assets/data/loot_tables/*.ron` (`LootTableId`: `loot.<name>`) — 2 enemy loot tables (`loot.ashen_stalker`, `loot.ashen_mauler`) referenced optionally via `loot_table_id` on `EnemyArchetypeDefinition` (`ashen_stalker.ron`, `ashen_mauler.ron`).
- Cross-bundle validation in `arpg_content` and `arpg_content_check` checks unique IDs across all 6 content categories, valid modifier/slot/stack rules, finite bounds, valid loot weights, and dangling `ModId` / `ItemDefinitionId` / `LootTableId` references.

---

## 9. Explicit Phase 4 Exclusions

Do **not** implement in Phase 4:
- Character levels, XP, attributes, or passive skill trees (Phase 5)
- Skill/support gem socket systems or crafting/rerolling orbs
- Vendors, NPC dialogue, trading, shared stash tabs, or economy/gold sinks
- Massive procedural item/affix catalogs, tooltips polish, audio, or final 3D equipment meshes
- Multiplayer, WASD movement, or controller support

---

## 10. Phase 4 Acceptance Criteria

Phase 4 is **Accepted** only when all of the following are verified with executed evidence on a Rust-enabled host:
1. `cargo fmt --all --check`, `cargo check --workspace`, `cargo test --workspace`, and `cargo clippy --workspace --all-targets` pass cleanly.
2. `cargo run -p arpg_content_check -- assets/data` succeeds across zones, skills, enemies, modifiers, items, and loot tables.
3. All Phase 4 pure-domain, content/fixture, and headless Bevy integration tests pass without regression to Phase 1–3 tests.
4. Native `cargo run -p arpg_app` manual smoke test verifies enemy death drops, pickup interaction, full-inventory pickup rejection, inventory/equipment UI without unintended movement/attacks, stat updates, save (`F5`) / load (`F9`) restoration, and Phase 3 combat.
5. `docs/PROJECT_STATUS.md`, `docs/AUDIT_FINDINGS.md`, and `docs/DECISIONS.md` record actual executed test evidence.
