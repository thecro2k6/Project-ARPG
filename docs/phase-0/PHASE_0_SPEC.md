# Phase 0 Specification — Project Foundation

**Status:** Ready for implementation after workspace/toolchain selection  
**Scope:** Foundation only  
**Last updated:** 2026-12-09

## 1. Objective

Create a reproducible Rust/Bevy foundation under `/game` and demonstrate the minimum 3D scene and mouse-to-ground interaction. This phase proves that the game runtime builds, opens, renders, and converts a screen-space mouse click into a world-space ground position.

## 2. Preconditions

- Preserve the existing Google AI Studio workbench at repository root.
- Inspect current files before generating or replacing anything.
- Select a stable Rust toolchain and a specific Bevy release compatible with that toolchain. Verify APIs against that exact release; record the pins in `game/rust-toolchain.toml`, `game/Cargo.toml`, and `game/Cargo.lock`.
- Create the Rust workspace under `/game`, never at repository root.
- The workspace may begin with the crate boundaries in [Architecture](../ARCHITECTURE.md). Do not add empty crates unless they have a real role in this phase.

## 3. Required deliverables

### 3.1 Workspace

- A valid Cargo workspace at `game/Cargo.toml`.
- A lockfile committed for reproducibility.
- A pinned or explicitly documented stable toolchain.
- Minimal buildable crate structure.
- A root `.gitignore` that retains existing workbench exclusions and also excludes Rust build artifacts such as `/game/target/`.

### 3.2 Bevy application

- Launches a native 3D application window on the development platform.
- Renders a ground plane.
- Has basic scene lighting.
- Uses a fixed-angle isometric-style camera with a clear view of the test ground.
- Uses the selected Bevy release's supported APIs; no guessed or stale API calls.

### 3.3 Mouse-to-world interaction

- Detects mouse clicks in the game viewport.
- Casts a camera ray into the scene/world.
- Intersects the ray with the ground plane using a mathematically defined plane intersection or a suitable supported engine facility.
- Ignores invalid intersections (for example, parallel rays or intersections behind the ray origin).
- Makes the resulting world-space position observable for debugging.
- Displays a simple marker at the selected ground position.

### 3.4 Documentation

- Document how to build and run the game from `/game`.
- Document the selected Rust and Bevy versions.
- Record any platform-specific prerequisites.
- Keep the root README and architecture docs consistent with the actual created workspace.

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

1. The Rust workspace exists under `/game` and does not disrupt the root workbench.
2. The game compiles with the documented toolchain and pinned dependencies.
3. Running the application opens a 3D window with a ground plane, lighting, and fixed-angle camera.
4. Clicking a visible point on the ground computes a valid world-space position.
5. A marker appears at that position and updates on subsequent valid clicks.
6. Invalid ray/plane intersections do not produce NaN/infinite transforms or move the marker unpredictably.
7. The game crates have focused tests for any extracted ray/plane intersection math or other pure logic.
8. The following commands pass from `/game`:

```bash
cargo fmt --all --check
cargo check --workspace
cargo test --workspace
cargo clippy --workspace --all-targets
```

9. The workbench checks pass from repository root:

```bash
npm run lint
npm run build
```

If the environment cannot run the native application or one of these checks, record that as an unverified acceptance item. Do not mark Phase 0 complete.

## 6. Implementation sequence

1. Inspect repository structure and preserve existing files.
2. Select and pin compatible Rust/Bevy versions.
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
