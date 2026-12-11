# Project ARPG — Rust/Bevy Game Workspace

Authoritative game runtime workspace for Project ARPG, located under `/game`.

## Selected Toolchain & Dependencies

- **Rust toolchain:** `1.100.1` (pinned in `rust-toolchain.toml`; workspace MSRV `1.97.1`; Rust edition `2024`)
- **Bevy:** `=0.20.1` (pinned in `Cargo.toml`)
- **Serialization / Content:** `serde` 1.0, `ron` 0.12

## Prerequisites (Linux)

Install Rust via [rustup](https://rustup.rs/) (`rust-toolchain.toml` automatically selects `1.100.1` with `rustfmt` and `clippy`).

Install Bevy Linux system libraries (Ubuntu/Debian example):

```bash
sudo apt-get update && sudo apt-get install -y \
  g++ pkg-config libx11-dev libasound2-dev libudev-dev \
  libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev vulkan-tools
```

Ensure a Vulkan-capable GPU driver is active (`vulkaninfo --summary`).

## Build, Run & Validate (from `/game`)

```bash
# The committed Cargo.lock is authoritative. Do not hand-edit it.

# Launch the Bevy 3D window (Phase 1–6 campaign foundation + Phase 7 crafting station; boss/Echo runtime remains in progress)
cargo run -p arpg_app

# Validate RON zone, skill, enemy, modifier, item, loot-table, passive, campaign/objective, boss, and recipe content
cargo run -p arpg_content_check -- assets/data

# The validator requires authored zone/campaign content to validate cleanly,
# and validates skills/, enemies/, modifiers/, items/, loot_tables/, passives/,
# campaigns/, objectives/, bosses/, and recipes/ when present.

# Workspace verification commands
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

## Crate Layout

- `crates/arpg_app` — Bevy executable client, 3D courtyard & static obstacles, placeholder player and enemy variants (`Ashen Stalker` / `Ashen Mauler`), LMB enemy/pickup selection & click-to-move, explicit skills & Evade, deterministic loot drops, `[F]`/click pickup, `[I]` dark-fantasy inventory/equipment/comparison UI, `[P]` character progression UI (XP/leveling/attributes/passive graph/respec), live unified stats, `[F5]`/`[F9]` RON save/load (`SaveFileV5` + V1–V4 migrations, persistent enemy reward ledger, campaign state, crafting sequence, and replay state), station-gated Wayfarer's Anvil crafting UI, and smoothed fixed-angle camera follow. The Obsidian Warden and Echo replay Bevy runtime are not yet implemented.
- `crates/arpg_domain` — Pure Rust domain identifiers, 2D uniform-grid A* navigation, planar click-to-move kinematics, action lifecycles/cancellation policies, spatial targeting geometry, Evade planning, skill/enemy rules, items/modifiers, fixed 20-slot inventory, 3-slot equipment, character stat aggregation, SplitMix64 deterministic loot generation, bounded leveling/attributes/connected passive DAG progression, and versioned `SaveFileV5` / V1–V4 migration and validated restoration with persistent enemy reward IDs, campaign state, crafting sequence, and replay state (no Bevy dependency).
- `crates/arpg_content` — RON content schemas (`zones`, `skills`, `enemies`, `modifiers`, `items`, `loot_tables`, `passives`, `campaigns`, `objectives`, `bosses`, `recipes`), filesystem loader, and cross-bundle validation rules.
- `crates/arpg_content_check` — CLI validator for RON content directories.


## Current implementation and validation status

- `/game` contains Phase 1–6 gameplay foundations and Phase 7 domain/content/save foundations. The Wayfarer's Anvil crafting station and request authorization are present in source.
- Phase 6 has an open fail-closed startup issue (R-038): `PlayerPlugin::spawn_player` does not yet check `GameCampaignCatalog::is_valid()`. The source correction is pending a test-first regression cycle.
- Phase 7 boss runtime, first-clear campaign reward integration, Echo Altar/run runtime, replay reward integration, and active-run reconstruction remain incomplete.
- The last recorded checks are: formatting PASS; 108 domain/content/content-check tests PASS; production content validation PASS; Clippy exited successfully with warnings. The latest Bevy 0.20 API migration commit (`eee19ec`) has not yet been compiled or tested. Full app compilation was previously blocked by missing `wayland-client` development files. Native runtime verification remains NOT VERIFIED. See `../docs/PROJECT_STATUS.md`.
