# Project ARPG — Rust/Bevy Game Workspace

Authoritative game runtime workspace for Project ARPG, located under `/game`.

## Selected Toolchain & Dependencies

- **Rust toolchain:** `1.97.1` (pinned in `rust-toolchain.toml`, Rust edition `2024`)
- **Bevy:** `=0.20.1` (pinned in `Cargo.toml`)
- **Serialization / Content:** `serde` 1.0, `ron` 0.12

## Prerequisites (Linux)

Install Rust via [rustup](https://rustup.rs/) (`rust-toolchain.toml` will automatically select `1.97.1` with `rustfmt` and `clippy`).

Install Bevy Linux system libraries (Ubuntu/Debian example):

```bash
sudo apt-get update && sudo apt-get install -y \
  g++ pkg-config libx11-dev libasound2-dev libudev-dev \
  libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev vulkan-tools
```

Ensure a Vulkan-capable GPU driver is active (`vulkaninfo --summary`).

## Build, Run & Validate (from `/game`)

```bash
# Generate Cargo.lock on first checkout with a Rust toolchain
cargo generate-lockfile

# Launch the Bevy 3D window (Phase 5 courtyard + movement + action combat + loot/inventory/UI + progression + save)
cargo run -p arpg_app

# Validate RON zone, skill, enemy, modifier, item, loot-table, and passive content
cargo run -p arpg_content_check -- assets/data

# The validator requires assets/data/zones/ to exist and validate cleanly,
# and also validates skills/, enemies/, modifiers/, items/, loot_tables/, and passives/ when present.

# Workspace verification commands
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

## Crate Layout

- `crates/arpg_app` — Bevy executable client, 3D courtyard & static obstacles, placeholder player and enemy variants (`Ashen Stalker` / `Ashen Mauler`), LMB enemy/pickup selection & click-to-move, explicit skills & Evade, deterministic loot drops, `[F]`/click pickup, `[I]` dark-fantasy inventory/equipment/comparison UI, `[P]` character progression UI (XP/leveling/attributes/passive graph/respec), live unified stats, `[F5]`/`[F9]` RON save/load (`SaveFileV3` + `SaveFileV1`/`SaveFileV2` migrations and persistent enemy reward ledger), and smoothed fixed-angle camera follow.
- `crates/arpg_domain` — Pure Rust domain identifiers, 2D uniform-grid A* navigation, planar click-to-move kinematics, action lifecycles/cancellation policies, spatial targeting geometry, Evade planning, skill/enemy rules, items/modifiers, fixed 20-slot inventory, 3-slot equipment, character stat aggregation, SplitMix64 deterministic loot generation, bounded leveling/attributes/connected passive DAG progression, and versioned `SaveFileV3` / `SaveFileV1 -> SaveFileV2 -> SaveFileV3` and `SaveFileV2 -> SaveFileV3` restoration with persistent enemy reward IDs (no Bevy dependency).
- `crates/arpg_content` — RON content schemas (`zones`, `skills`, `enemies`, `modifiers`, `items`, `loot_tables`, `passives`), filesystem loader, and cross-bundle validation rules.
- `crates/arpg_content_check` — CLI validator for RON content directories.
