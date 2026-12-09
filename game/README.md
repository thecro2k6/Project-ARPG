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

# Launch the Phase 0 Bevy 3D window
cargo run -p arpg_app

# Validate RON zone content
cargo run -p arpg_content_check -- assets/data

# The validator requires assets/data/zones/ to exist and contain at least one .ron file.

# Phase 0 verification commands
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

## Crate Layout

- `crates/arpg_app` — Bevy executable client, 3D scene, fixed-angle camera, and left-click ground raycasting.
- `crates/arpg_domain` — Pure Rust domain identifiers and rules (no Bevy dependency).
- `crates/arpg_content` — RON content schemas, filesystem loader, and validation rules.
- `crates/arpg_content_check` — CLI validator for RON content directories.
