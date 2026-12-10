# Project Status

**As of:** 2026-12-10  
**Current milestone:** Phase 4 — Equipment, Inventory & Loot implemented in `/game` source (**In progress**, awaiting Cargo and native PC validation; Phase 0, Phase 1, Phase 2, and Phase 3 validation also remain pending).

## Confirmed

- Root workbench checks (`npm run lint` / `tsc --noEmit` and `npm run build`) were verified passing earlier on 2026-12-10; root `/src` and `package.json` were untouched during Phase 4 work.
- Rust workspace under `/game` contains four crates (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`), RON zone/skill/enemy/modifier/item/loot-table assets, and test fixtures. `/game` is canonical; embedded repository-explorer/export templates under `src/data/` are a separate bootstrap snapshot and must not be treated as automatically synchronized with later `/game` edits.
- Toolchain and engine pins recorded: `rust-toolchain.toml` pins `1.97.1` (Bevy `0.20.1` documented MSRV, Rust edition `2024`), and `game/Cargo.toml` pins `bevy = "=0.20.1"`, `ron = "0.12"`, `serde = "1.0"`.
- Bevy `0.20.1` UI and ECS APIs used (`Button`, `Node`, `Interaction`, `Text::new`, `TextFont`, `TextColor`, `BackgroundColor`, `BorderColor::all`, `Display::Flex`/`None`, `WindowResolution::new`, `GlobalAmbientLight`, `DirectionalLight::shadow_maps_enabled`, `MessageWriter`/`add_message`, `Camera::viewport_to_world`, `ScalingMode::FixedVertical`, `TransformSystems::Propagate`, `StatesPlugin`, `Single::into_inner`, `SystemSet`/`configure_sets`, `ButtonInput`, `Capsule3d`, `ChildOf`, `TransformPlugin`, `TimeUpdateStrategy::ManualDuration`, `EntityCommands::despawn`, `SystemParam`) were cross-checked against Bevy `0.20.1` sources/docs.
- Phase 0–3 source foundations remain intact under `/game` (with Phase 2 selected-target auto-repeat retired in Phase 3 per ADR-P012, and Phase 3 Evade/telegraph/zero-windup fixes preserved).
- Phase 4 Equipment, Inventory & Loot vertical slice (`docs/phase-4/PHASE_4_SPEC.md`, ADR-P017 through ADR-P022) implemented in `/game` source (source-level, unexecuted):
  - Expanded `arpg_domain` (zero Bevy dependencies) with Phase 4 modules:
    - `ids`: `ItemDefinitionId` (`item.*`), `ModId` (`mod.*`), `LootTableId` (`loot.*`), `ItemInstanceId(u64)` (non-zero validated), `ItemInstanceIdGenerator`, `InstanceIdError`.
    - `item`: `EquipmentSlot` (`Weapon`, `Armor`, `Trinket`), `ItemCategory` (`Weapon`, `Armor`, `Trinket`, `Supply`), `ItemRarity` (`Normal`=0, `Magic`=1, `Rare`=2), `StatId` (`FlatStrikeDamage`, `PercentStrikeDamage`, `MaxHealthBonus`, `MovementSpeedPercent`, `ActionSpeedPercent`), `StatModifier`, `AffixDefinition`, `ItemDefinition`, `ItemInstance`, `ItemCatalog`.
    - `inventory`: fixed `20`-slot `Inventory` (`INVENTORY_CAPACITY = 20`), duplicate `ItemInstanceId` guard, atomic slot insertion/removal/swap/stacking.
    - `equipment`: `EquipmentState`, atomic `equip_from_inventory` (swaps displaced item into vacated slot even when bag is 20/20 full), `unequip_to_inventory`, `compare_item_with_equipped`.
    - `stats`: `BaseCharacterStats`, `ExternalStatModifiers`, `CharacterStatsBreakdown`, `aggregate_character_stats`, `compute_effective_skill_damage` (keeps 0-damage Evade at `0.0`).
    - `combat`: `Health::from_parts`, `Health::reconcile_max_health` (preserves current HP without silent healing, clamps down if max drops), and `EnemyCombatConfig.loot_table_id`.
    - `loot`: pure-Rust SplitMix64 `DeterministicRng`, `LootTable`, `LootTableCatalog`, `roll_loot_table` (distinct rolled modifiers per item, pure `no_drop_weight` support).
    - `save`: versioned `SAVE_SCHEMA_VERSION = 1` `SaveFileV1`, `to_save_file_v1`, `migrate_save_to_current`, `restore_from_save_file` (validates schema, IDs, duplicate instance IDs, catalog defs/affixes, bounded health, and `NavGrid2d` walkability before applying state).
  - Extended `arpg_content` (`ModifierContentDefinition`, `ItemContentDefinition`, `LootTableContentDefinition`, `EnemyContentDefinition.loot_table_id`, directory loading & cross-reference validation) and `arpg_content_check` (reports `zones`, `skills`, `enemies`, `modifiers`, `items`, `loot_tables` counts and rejects invalid item/loot fixtures).
  - Authored Phase 4 RON assets under `game/assets/data/{modifiers,items,loot_tables}` (`5` modifiers, `6` items, `2` loot tables, updated `2` enemies) plus valid and invalid (`invalid_item`, `invalid_loot`) test fixtures.
  - Extended `arpg_app` (`ItemsPlugin`, `InventoryUiPlugin`, `input.rs`, `player.rs`, `enemy.rs`, `app.rs`) with `GameItemCatalog`, `EncounterLootSeed`, `ItemIdCounter`, `SaveFileConfig`, `InventoryPanelState`, `UiInputCapture`, `WorldPickup`/`WorldPickupProxy`, `PickupInteractRequest` (LMB click-approach or `[F]` nearest drop), `EquipmentCommandRequest`, `SaveLoadRequest` (`[F5]` Save / `[F9]` Load RON `SaveFileV1`), dark-fantasy HUD + `[I]` 20-slot inventory/3-slot equipment/comparison/stats UI blocking world actions while hovered/open, and effective gear stat application to combat & locomotion.
  - Total source-level tests across `/game`: **119** (`63` in `arpg_domain`, `8` in `arpg_content`, `2` in `arpg_content_check`, `46` in `arpg_app` including `30` in `app.rs` (`9` Phase 4 headless integration tests), `15` module tests, and `1` save-writer test). All Rust tests are **source-level only and unexecuted**.

- Phase 4 rarity/affix integrity hardening (R-019): item instances now require exact rarity modifier counts; supply items remain Normal; loot validation rejects Magic/Rare outcomes without enough eligible affixes; cross-bundle validation now includes the authored affix catalog. Two regression tests added.
- Phase 4 catalog-backed item integrity (R-020): `ItemCatalog::validate_instance` now validates every rolled modifier's catalog identity, category eligibility, display name, stat, and fixed magnitude. Inventory/equipment ingress and save restoration use the same validation boundary. One domain regression test added.
- Phase 4 save durability (R-021): runtime save writes use a synced sibling temporary file before replacement; platforms that cannot replace an existing destination use a backup/restore fallback. One app regression test added. This is not a universal power-loss transaction; see `docs/AUDIT_FINDINGS.md`.

## Decisions & persistence direction

- `ADR-P017`–`ADR-P021` define Phase 4 equipment/inventory/stat/loot/UI contracts (`Weapon`/`Armor`/`Trinket`, 20-slot bag, `5` bounded combat stats, deterministic SplitMix64 loot tables, intentional click/`[F]` pickup, and HUD/`[I]` pointer capture).
- `ADR-P022` supersedes `ADR-P003`'s provisional JSON save format in favor of explicit versioned RON `SaveFileV1` DTO serialization (`ron = "0.12"`) with zero new workspace dependencies.

## Not yet verified (Environment blocked — no `cargo`/`rustc` in container)

- `game/Cargo.lock` has **not** been generated yet (`cargo generate-lockfile` not run).
- `cargo fmt --all --check` — **NOT RUN**
- `cargo check --workspace` — **NOT RUN**
- `cargo test --workspace` — **NOT RUN**
- `cargo clippy --workspace --all-targets` — **NOT RUN**
- `cargo run -p arpg_content_check -- assets/data` — **NOT RUN**
- Native Bevy application launch and Phase 0 / Phase 1 / Phase 2 / Phase 3 / Phase 4 manual smoke tests (`cargo run -p arpg_app`) — **NOT VERIFIED**

## Audit findings carried forward

- Static hygiene audit executed across all 35 Rust source files and 38 RON files on 2026-12-10 (`unsafe` = 0, `.unwrap()` = 0, `.expect()` = 0, `arpg_domain` Bevy refs = 0, RON delimiter/cross-ref audit clean, missing `pub` item/field docs = 0). Static checks do not substitute for `rustc`/`cargo` compilation, tests, Clippy, or native gameplay testing.
- Residual limitations (`R-001`–`R-008`, `R-010`) and Phase 4 provisional loot/item balance & UI ergonomics (`R-018`) remain documented in [AUDIT_FINDINGS.md](AUDIT_FINDINGS.md).

## Current next milestone

When a Rust-enabled PC is available, run `cargo generate-lockfile`, formatting, workspace check/tests/Clippy, content validation (`assets/data` + test fixtures), and the native smoke test against `/game`; fix any compiler, lint, or runtime feel issues exposed, then update Phase 0 through Phase 4 acceptance statuses with executed evidence.

## Status update rule

Update this file when a milestone starts, changes state, or is accepted. A milestone may be marked complete only when its acceptance criteria have been demonstrated and the completion evidence is recorded. Use these states consistently: **Not started**, **In progress**, **Blocked**, **Accepted**.
