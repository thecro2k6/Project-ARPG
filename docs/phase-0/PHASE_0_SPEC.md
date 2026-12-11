# Phase 0 Specification — Project Foundation

**Status:** In progress — workspace implemented under `/game`; latest app build and native smoke test remain unverified
**Scope:** Foundation only  
**Last updated:** 2026-12-11

## 1. Objective

Create a reproducible Rust/Bevy foundation under `/game` and demonstrate the minimum 3D scene and mouse-to-ground interaction. This phase proves that the game runtime builds, opens, renders, and converts a screen-space mouse click into a world-space ground position.

## 2. Preconditions

- Preserve the existing Google AI Studio workbench at repository root.
- Inspect current files before generating or replacing anything.
- Select a stable Rust toolchain and a specific Bevy release compatible with that toolchain. Verify APIs against that exact release; record the pins in `game/rust-toolchain.toml`, `game/Cargo.toml`, and `game/Cargo.lock`.
  - **Selected Rust toolchain:** `1.100.1` (workspace MSRV `1.97.1`) (`game/rust-toolchain.toml`, Rust edition `2024`, `rust-version = "1.97.1"`).
  - **Selected Bevy version:** `=0.20.1` (`game/Cargo.toml`, documented MSRV `1.97.1`).
- Create the Rust workspace under `/game`, never at repository root.
- The workspace may begin with the crate boundaries in [Architecture](../ARCHITECTURE.md). Do not add empty crates unless they have a real role in this phase.

## 3. Required deliverables

### 3.1 Workspace

- A valid Cargo workspace at `game/Cargo.toml`.
- A lockfile committed for reproducibility (`game/Cargo.lock` committed for reproducible dependency resolution).
- A pinned or explicitly documented stable toolchain (`game/rust-toolchain.toml` pinning `1.100.1`).
- Minimal buildable crate structure (`arpg_app`, `arpg_domain`, `arpg_content`, `arpg_content_check`).
- A root `.gitignore` that retains existing workbench exclusions and also excludes Rust build artifacts such as `/game/target/`.

### 3.2 Bevy application

- Launches a native 3D application window on the development platform (`1920x1080`).
- Renders a ground plane (`64m x 64m` at `Y = 0`).
- Has basic scene lighting (`GlobalAmbientLight` + shadow-mapped `DirectionalLight`).
- Uses a fixed-angle isometric-style camera (`CameraConfig`, `CameraTarget`, `48°` pitch, `45°` yaw) with a clear view of the test ground.
- Uses Bevy `0.20.1` supported APIs verified against `docs.rs/bevy/0.20.1`.

### 3.3 Mouse-to-world interaction

- Detects left mouse clicks in the game viewport.
- Casts a camera ray into the scene/world (`Camera::viewport_to_world` ordered `.after(TransformSystems::Propagate)`).
- Intersects the ray with the ground plane using `ray_ground_intersection` with explicit finite, normal, parallel-ray (`|dot| < 1e-4`), and behind-origin (`t < 0`) guards.
- Rejects intersections outside the finite 64m x 64m ground mesh by transforming the hit point into ground-local space and checking X/Z bounds (`[-32m, +32m]`).
- Camera perspective FOV and orthographic distance configuration must use finite fallbacks and bounded values before constructing projection components.
- Content validation must fail when the required `zones/` directory is missing or contains no `.ron` files; an empty scan must never be reported as successful validation.
- Makes the resulting world-space position observable for debugging (`info!` log + `GroundSelection` resource + `GroundClickMessage`).
- Displays a simple marker at the selected ground position (`ClickMarker` sphere + amber `Gizmos::circle`).

### 3.4 Documentation & Linux Prerequisites

- Build/run commands are documented in `game/README.md` and root `README.md`.
- Linux development prerequisites: Rust `1.100.1` via `rustup` (workspace MSRV: `1.97.1`), system libraries (`g++`, `pkg-config`, `libx11-dev`, `libasound2-dev`, `libudev-dev`, `libxkbcommon-x11-0`, `libwayland-dev`, `libxkbcommon-dev`), and Vulkan drivers.

## 4. Explicit exclusions

Do not implement:
- Player character movement or a player controller.
- Pathfinding or navigation meshes.
- Combat, damage, targeting, or hit detection.
- Enemies, monsters, or AI.
- Skills, support gems, cooldowns, or resources.
- Inventory, items, affixes, loot, or equipment.
- Character progression or passive trees.
- Campaign zones, quests, bosses, or crafting.
- Production UI, audio, save/load, networking, or multiplayer.
- A replacement or rewrite of the root React/Three.js workbench.

## 5. Acceptance criteria

Phase 0 is accepted only when all of the following are true:

1. The Rust workspace exists under `/game` and does not disrupt the root workbench. *(Implemented)*
2. The game compiles with the documented toolchain and pinned dependencies. *(NOT VERIFIED — latest Bevy app changes have not yet been compiled; full app build previously encountered a missing `wayland-client` system dependency)*
3. Running the application opens a 3D window with a ground plane, lighting, and fixed-angle camera. *(NOT VERIFIED)*
4. Clicking a visible point on the ground computes a valid world-space position. *(NOT VERIFIED natively; covered by pure unit tests)*
5. A marker appears at that position and updates on subsequent valid clicks. *(NOT VERIFIED)*
6. Invalid ray/plane intersections and clicks outside the finite ground bounds do not produce NaN/infinite transforms or move the marker unpredictably. *(Source guards and unit tests added; compile/test run pending)*
7. The game crates have focused tests for any extracted ray/plane intersection math or other pure logic. *(Implemented; execution pending)*
8. The following commands pass from `/game`:

```bash
cargo fmt --all --check          # NOT RUN (no cargo in container)
cargo check --workspace          # NOT RUN (no cargo in container)
cargo test --workspace           # NOT RUN (no cargo in container)
cargo clippy --workspace --all-targets  # NOT RUN (no cargo in container)
```

9. The workbench checks pass from repository root:

```bash
npm run lint   # PASSED
npm run build  # PASSED
```

Because the current container lacks `rustc`/`cargo` and a native Vulkan window environment, Phase 0 remains **In progress** and is **not marked accepted** until items 2–8 are executed and verified locally.

## 6. Implementation sequence

1. Inspect repository structure and preserve existing files.
2. Select and pin compatible Rust/Bevy versions (`1.100.1` / `=0.20.1` (MSRV `1.97.1`)).
3. Create the smallest valid Cargo workspace and app entry point.
4. Add the 3D scene, camera, ground, and lighting.
5. Implement click detection and ray-to-ground intersection.
6. Add a visible marker and useful debug output.
7. Add focused tests for pure calculations and edge cases.
8. Run all acceptance commands and manually smoke-test the native app.
9. Update README, architecture, roadmap status, and this specification with actual results.

## 7. Completion report

Report:
- Exact Rust toolchain and Bevy versions.
- Workspace/crate layout.
- How to run the application.
- What appears in the window and how to test clicking.
- Exact validation commands and results.
- Any platform limitations or outstanding acceptance items.

Do not claim completion based only on generated source files. A successful compile and the manual interaction test are required.
