# Phase 1 Specification — Player, Camera, and Movement

**Status:** Draft specification — design complete; implementation gated on Phase 0 acceptance  
**Scope:** Player representation, click-to-move navigation, static obstacle handling, and smooth fixed-angle camera follow  
**Last updated:** 2026-12-09  

> **Phase gate notice:** [Phase 0](../phase-0/PHASE_0_SPEC.md) is **In progress** and has **not** yet been accepted because Cargo compilation, tests, Clippy, and native Bevy smoke testing are pending on a Rust-enabled host. Per [Roadmap](../ROADMAP.md), Phase 1 runtime implementation must not bypass Phase 0 verification.

---

## 1. Objective

Establish a controllable placeholder player character in the 3D scene with deterministic click-to-move navigation around static obstacles and smooth fixed-angle isometric-style camera follow, while keeping pure navigation and movement math independent of Bevy inside `arpg_domain`.

---

## 2. Phase 0 Compatibility Audit

Inspection of the current `/game` Phase 0 codebase identified the following reusable foundations, required modifications, schedule hazards, and missing abstractions.

### 2.1 Reusable Phase 0 Components and Resources

| Symbol | Location | Reuse Role in Phase 1 |
|---|---|---|
| `AppState::{Boot, InWorld}` | `arpg_app::states` | Gates player spawn (`OnEnter(AppState::InWorld)`) and movement/camera-follow systems (`in_state(AppState::InWorld)`). |
| `GroundPlane`, `GROUND_HALF_EXTENT` | `arpg_app::plugins::world` | Defines the `64m × 64m` (`[-32.0, +32.0]`) walkable zone extent until multi-zone bounds are loaded from content. |
| `MainCamera`, `CameraConfig`, `CameraTarget`, `CameraProjectionMode`, `compute_camera_transform` | `arpg_app::plugins::camera` | Provides the fixed-angle `48°` pitch / `45°` yaw camera rig, finite projection guards, and decoupled `CameraTarget` focal point. |
| `GroundClickMessage`, `GroundSelection`, `ClickMarker`, `ray_ground_intersection`, `is_within_ground_bounds` | `arpg_app::plugins::input` | Provides safe viewport-to-world raycasting, finite bounds checking, click messages, and the visual marker entity. |
| `ZoneId`, `ContentId` | `arpg_domain::ids` | Provides Bevy-free domain identity types; `arpg_domain` is already structured to host pure navigation and movement contracts. |

### 2.2 Existing Systems Requiring Modification in Phase 1

1. **`CameraPlugin::sync_camera_to_target` (`camera.rs`):**
   - Currently jumps `Transform` instantaneously whenever `CameraTarget` changes and also reassigns `*projection = build_projection(&config)` even when only `CameraTarget` changed.
   - **Phase 1 change:** Split projection sync (`resource_changed::<CameraConfig>`) from transform sync, add frame-rate-independent smoothed camera follow (`CameraFollowConfig`), snap on `AppState::InWorld` spawn, and clamp `CameraTarget.position` inside zone-edge margins.
2. **`InputPlugin` (`input.rs`):**
   - Currently places `ClickMarker` at any raw ground hit inside `[-32, +32]` without checking static obstacles or reachability, and never hides `ClickMarker` after arrival.
   - **Phase 1 change:** Keep `ray_ground_intersection` and `is_within_ground_bounds` intact, resolve clicked points through the navigation grid (clamping obstacle clicks to nearest walkable point if reachable, or ignoring truly unreachable clicks), and hide `ClickMarker` when the player stops at the destination.
3. **`WorldPlugin::setup_test_environment` (`world.rs`):**
   - Currently spawns the central origin plinth/spire at `(0.0, 0.0, 0.0)` and four `1.1m × 2.8m × 1.1m` pillars at `(±7.5, ±7.5)` as purely visual meshes with no obstacle footprints.
   - **Phase 1 change:** Register static obstacle footprints for the origin plinth (`radius 1.35 m` or conservative bounding footprint) and the four pillars in the zone navigation grid, and spawn the player at a clear walkable offset (for example `(0.0, 0.0, 3.5)`) rather than `(0.0, 0.0, 0.0)`.

### 2.3 Potential Bevy Schedule Conflicts

- **Camera-Raycast Frame Skew & One-Frame Input Latency (`input.rs` vs `camera.rs`):**
  - Phase 0 schedules `(handle_ground_click, update_click_marker, draw_click_gizmo).chain()` in `PostUpdate.after(TransformSystems::Propagate)`, while `CameraPlugin` runs in `Update`.
  - When the camera was stationary in Phase 0, `PostUpdate` was harmless. Once `CameraTarget` moves continuously in Phase 1, running camera follow in `Update` -> `TransformSystems::Propagate` -> `handle_ground_click` in `PostUpdate` causes two problems:
    1. The user clicked a pixel rendered with the **previous** frame's `GlobalTransform`, whereas `PostUpdate` would unproject using the **newly moved** camera `GlobalTransform`.
    2. Writing `GroundClickMessage` in `PostUpdate` means `Update`-stage navigation and movement systems would not read the click until frame `N + 1`.
  - **Phase 1 resolution:** Define explicit `SystemSet` ordering in `Update` (`InputSet` -> `NavigationSet` -> `MovementSet` -> `CameraFollowSet`). `InputSet` raycasts using `MainCamera`'s rendered-frame `GlobalTransform`, `NavigationSet` computes the path in the same frame, `MovementSet` advances player `Transform`, and `CameraFollowSet` updates `CameraTarget` and `MainCamera` `Transform` before `PostUpdate` runs `TransformSystems::Propagate` for rendering.

### 2.4 Missing Abstractions Needed for Phase 1

- `arpg_domain::navigation`: `NavGrid2d`, `GridCoord`, `ObstacleRect` / `ObstacleCircle`, `NavPath`, `NavQueryResult`, and deterministic A* + line-of-sight string-pulling.
- `arpg_domain::movement`: `MovementConfig`, `MovementPhase`, `PlanarKinematics`, and deterministic `step_planar_movement`.
- `arpg_app` headless test separation: decouple pure `NavigationPlugin` / `MovementPlugin` / `CameraFollow` logic from `StandardMaterial` and `Mesh3d` visual spawning so `build_headless_app()` can test click -> path -> movement -> camera-follow transitions under `MinimalPlugins`.

### 2.5 Phase 0 Inspection Notes (No Silent Rewrite)

- Do **not** alter Phase 0 behavior before Phase 0 acceptance tests run.
- Minor cleanup items observed during inspection (splitting projection sync from target transform sync in `camera.rs`, decoupling visual spawns for headless movement tests, moving player spawn off the `(0, 0, 0)` origin plinth) will be applied cleanly when Phase 1 implementation begins.

---

## 3. Technical Design

### 3.1 Player Representation

#### Entity & Component Ownership (`arpg_app`)

- **Player entity** spawned `OnEnter(AppState::InWorld)` at a validated walkable spawn coordinate (default `(0.0, 0.0, 3.5)` facing `-Z`):
  - `Player` (marker component)
  - `PlayerMovementConfig(MovementConfig)` (configurable movement tuning wrapper)
  - `PlayerMovementState` (owns `MovementPhase`, planar velocity `[f32; 2]`, yaw `f32`, `VecDeque<[f32; 2]>` remaining waypoints, and `Option<[f32; 2]>` final destination)
  - `Transform` (world-space ground-anchored `translation` with `y = 0.0`, Y-axis `rotation` from facing yaw) + `GlobalTransform` + `Visibility`
- **Placeholder visual representation:**
  - Child visual mesh entities attached to the `Player` entity so the logical root `Transform` remains anchored at `Y = 0.0` on the ground plane:
    - Body: `Capsule3d::new(0.35, 0.90)` (total height `1.60 m`, offset `+0.80 m` on Y) in muted dark-iron `StandardMaterial`.
    - Facing indicator: small `Cuboid::new(0.24, 0.16, 0.30)` visor/crest at `(0.0, 1.25, -0.32)` in muted amber/brass so facing direction and turning behavior are unmistakable from the `48°` isometric angle.
  - No production skeletal meshes, glTF rigs, animation state machines, or physics rigidbodies are introduced in Phase 1.

#### Domain vs. Bevy ECS Separation

| Layer | Owns | Must Not Own |
|---|---|---|
| `arpg_domain` | `MovementConfig`, `MovementPhase`, `PlanarKinematics`, `NavGrid2d`, A* pathfinder, string-pulling, nearest-walkable projection, pure `f32` planar math | `bevy::*`, `Transform`, `Entity`, `Time`, `Assets`, `StandardMaterial` |
| `arpg_app` | `Player`, `PlayerMovementConfig`, `PlayerMovementState`, `NavWorldResource`, input raycasting, mesh spawning, `Transform` sync, `CameraTarget` smoothing | Duplicate pathfinding or duplicated arrival/deceleration math |

---

### 3.2 Click-to-Move Contract

1. **Input capture — PoE1-style move-only cursor control:**
   - A left-button press begins a move command immediately. While the button remains held, sample the cursor's ground projection and update the destination as the cursor moves. This is continuous destination retargeting, not direct WASD steering.
   - On release, retain the most recently accepted destination and continue toward it. A short click therefore remains a complete point-to-point command.
   - A new press while moving immediately retargets. Ignore clicks over UI when UI exists; Phase 1 has no production UI.
   - Keep movement input semantically separate from future attack/skill bindings. The move-only action must never trigger a basic attack.
2. **Ray & bounds:** Convert cursor position via `Camera::viewport_to_world`, intersect ground via `ray_ground_intersection`, and verify `is_within_ground_bounds` in `GroundPlane` local space. While held, only recompute the route when the resolved target cell changes or the retarget threshold is exceeded; do not run A* redundantly every frame.
3. **Destination resolution & invalid input:**
   - Non-finite rays, parallel/grazing rays, behind-origin hits, or cursor positions outside the `64m × 64m` ground bounds are ignored without corrupting the current valid destination or path.
   - If the target lies inside an inflated obstacle footprint, deterministically select the nearest walkable cell within `max_click_clamp_radius = 4.0 m`. Rank by squared distance from the requested point, then stable row-major cell index as tie-breaker. Require reachability from the player's current cell.
   - If no walkable reachable cell exists, preserve the current destination and path; never route through blocked cells or silently choose a distant unrelated location.
   - A target within `arrival_tolerance` of the player resolves to Idle, clears the path and velocity, and hides `ClickMarker`.
4. **Responsive movement and retargeting:**
   - Use a base movement speed plus a multiplicative movement-speed modifier: `effective_speed = base_move_speed * movement_speed_multiplier * action_speed_multiplier`. Keep these modifiers as separate domain inputs; do not conflate movement speed and action speed. Phase 1 defaults both multipliers to `1.0`; later equipment, buffs, debuffs, and action animations can modify them.
   - Do not preserve lateral momentum when the desired direction changes. Reorient planar velocity toward the new path direction promptly; no drifting sideways, wide turning arcs, or inertia-based steering.
   - Use only a very short acceleration ramp for visual/animation continuity. Movement must respond almost immediately to a valid command, and stop/arrival must be crisp with no visible long braking glide.
   - Face the actual planar velocity/path direction. Rotation should be responsive and shortest-arc; avoid a visibly slow turn-in-place that lets the character slide sideways.
5. **Movement integration and collision:**
   - Advance along waypoints using bounded frame delta (`dt.min(max_step_dt)`) and a distance budget (`effective_speed * dt`) so the character cannot overshoot a waypoint when a frame crosses it.
   - Pop intermediate waypoints when within `waypoint_tolerance`; consume any remaining frame distance across subsequent segments rather than discarding it.
   - Do not apply a long braking-distance model on ordinary point-to-point movement. Reduce speed only for the final small arrival window, then stop exactly at the validated destination. Never snap through blocked geometry.
   - Validate every candidate movement segment against the inflated navigation grid. If a segment is blocked, stop safely and request a fresh path; axis sliding is a fallback, not permission to cross a blocked cell.
6. **Marker feedback:** Move `ClickMarker` and amber `Gizmos::circle` to the **resolved walkable destination** (not inside a blocked pillar). Keep it visible while a destination is active and hide it on arrival or when movement is explicitly cancelled by a future gameplay state.

### 3.2.1 PoE1 Movement Reference and Deliberate Adaptations

The target is **Path of Exile 1's classic mouse-driven movement feel**, not a literal recreation of its proprietary simulation:

- **Cursor-directed move-only input:** a press establishes movement and holding updates the ground destination as the cursor moves. Releasing leaves the latest destination active. This avoids requiring repeated clicks for continuous traversal.
- **Immediate intent response:** the character should begin redirecting promptly. Do not simulate a heavy body with retained lateral momentum or wide steering arcs.
- **Precise arrival:** movement should stop at the requested reachable point without a conspicuous braking glide or overshoot.
- **Movement speed as a stat:** base speed is modified multiplicatively by a distinct movement-speed multiplier. Keep action speed as a separate modifier affecting animated actions and locomotion presentation; do not collapse the two into one stat.
- **Pathing quality:** retain global pathfinding, obstacle clearance, and path smoothing. A* is our implementation choice; the player-facing result should be smooth and reliable around corners and narrow passages.
- **Facing and animation:** face the actual travel direction responsively. Future locomotion animation should be driven by actual planar velocity and action speed, not used to create artificial movement inertia.
- **Move-only semantics:** movement input must remain separate from attacks and skills so a movement command can never accidentally trigger an attack.

Public references describe PoE1's movement-speed and action-speed distinction, the move-only binding convention, and GGG's 3.7 pathing/fluidity improvements. They do not disclose exact internal acceleration, braking, or steering constants. Therefore the numeric values below are **Project ARPG tuning hypotheses**, not claims about PoE1's internal values.

References:
- [PoE Wiki — Moving](https://www.poewiki.net/wiki/Moving)
- [PoE Wiki — Action speed](https://www.poewiki.net/wiki/Action_speed)
- [PoE Vault — Beginner guide (move-only binding)](https://www.poe-vault.com/guides/path-of-exile-beginner-guide-welcome-to-wraeclast-fresh-exiles-start-here)
- [Path of Exile 3.7.0 patch notes (pathing and animation fluidity)](https://poedb.tw/us/Version_3.7.0)

### 3.3 Navigation & Obstacle Handling Evaluation

Three navigation strategies were evaluated for Project ARPG's handcrafted connected zones and Phase 1 scope:

| Criterion | 1. 2D Uniform Grid A* + String-Pulling | 2. Navmesh (Recast / Polyanya / `vleue_navigator`) | 3. Direct Movement + Local Avoidance (Raycast / ORCA) |
|---|---|---|---|
| **Implementation complexity** | **Low.** ~250–350 lines of clean pure Rust (`NavGrid2d`, binary-heap A*, octile heuristic, Bresenham/supercover LOS smoothing). | **High.** Polygon triangulation/baking, mesh boundaries, funnel smoothing, or third-party Bevy `0.20.1` crate integration. | **Low–Medium**, but **incomplete**: gets trapped in concave U-shaped rooms/pillars without a global planner. |
| **Bevy `0.20.1` integration** | **Trivial.** Pure `arpg_domain` types wrapped in a Bevy `Resource`; zero crate compatibility lag. | Requires validating external crate support against Bevy `0.20.1` and asset/baking pipelines. | Simple runtime steering, but fragile against corner oscillation. |
| **Performance** | **Excellent for zone scale.** `64m × 64m` at `0.5m` cells = `128 × 128` (`16,384` cells, ~16 KB). Single A* query runs in sub-millisecond time. | Very fast at large open scales; higher build/bake cost when zone layouts iterate. | Fast per-step, poor worst-case when blocked or oscillating. |
| **Determinism** | **100% deterministic.** Fixed tie-breaking on `(f_cost, h_cost, cell_index)` guarantees identical routes across runs. | Floating-point polygon edge tolerances can vary across compilers/builds without care. | Sensitive to tick rate (`dt`) and obstacle normals. |
| **Testability** | **Ideal.** Runs in pure `cargo test -p arpg_domain` with zero ECS/render setup. | Requires geometry/navmesh fixture builders or engine harness. | Requires multi-step simulation loops; hard to assert shortest/valid path invariants. |
| **Handcrafted zone suitability** | **Strong for planar/2.5D zones.** Easy to mark walls, pillars, cliffs, and zone portals; supports future navmesh upgrade behind domain boundary. | Best if zones later add overlapping multi-story bridges or steep free-form 3D terrain. | Unsuitable as primary navigation in authored ruins/dungeons with choke points. |

#### Selected Approach (`ADR-P007`)

**Recommendation:** Adopt **2D Uniform Grid A\* with Agent-Radius Inflation and Line-of-Sight String-Pulling** inside `arpg_domain::navigation` (zero external navigation dependencies).

**Required Phase 1 invariants:**
- **Walkable & non-walkable cells:** `NavCell::{Walkable, Blocked}` stored in a deterministic row-major `Vec<u8>` / `Vec<NavCell>` grid (`width × height`).
- **Static obstacle inflation:** Obstacles (`Circle` for the central plinth, `Aabb` for the four pillars and perimeter wall bands) are expanded by `agent_radius` (`0.45 m`) during grid baking so path centerlines never clip obstacle geometry.
- **No corner cutting:** Diagonal movement `(dx, dz)` is permitted only when both orthogonal neighbors `(x + dx, z)` and `(x, z + dz)` are walkable.
- **String-pulling:** Post-process A* grid waypoints via supercover grid line-of-sight checks so movement follows natural straight diagonals across open ground instead of 45°/90° zig-zags.
- **Unreachable destinations:** Flood-fill / connected-component ID or bounded BFS nearest-walkable fallback ensures unreachable clicks never route through obstacles or leave the player stuck against walls.
- **Penetration guard:** Every movement integration step checks walkability of the candidate world position (with X/Z axis-slide fallback) before updating `Transform.translation`, guaranteeing zero penetration even on frame-time spikes.

---

### 3.4 Camera Follow Design (`ADR-P008`)

- **Fixed-angle isometric-style preservation:** Keep Phase 0's `CameraConfig` defaults (`Perspective`, `fov_degrees: 38.0`, `pitch_degrees: 48.0`, `yaw_degrees: 45.0`, `distance: 18.0`; `Orthographic` mode remains supported). Unrestricted camera rotation is explicitly excluded.
- **Tracked focal point:** Track the player's ground-plane world position (`Vec3::new(player.x, focus_y_offset, player.z)` with `focus_y_offset = 0.0` default so `CameraTarget` remains on `Y = 0.0`, preserving clean visual consistency with Phase 0's ground plane).
- **Smoothing & damping:** Exponentially damp `CameraTarget.position` toward the clamped desired target each frame:
  $$\alpha = 1 - e^{-k \cdot \Delta t_{\text{clamped}}}$$
  $$\mathbf{p}_{\text{cam\_target}} \leftarrow \mathbf{p}_{\text{cam\_target}} + (\mathbf{p}_{\text{desired}} - \mathbf{p}_{\text{cam\_target}}) \cdot \alpha$$
  where $\Delta t_{\text{clamped}} = \min(\Delta t, \text{max\_step\_dt})$ and $k$ is `camera_follow_smoothing`.
- **Preventing abrupt camera motion:**
  - Snap `CameraTarget.position` to the clamped player spawn point immediately inside `OnEnter(AppState::InWorld)` so the camera starts already framed on the player.
  - Reject/guard non-finite deltas or player translations.
  - Track the player's actual position rather than jumping toward clicked destinations.
- **Zone-edge framing behavior:**
  - Clamp the desired `CameraTarget.position` X and Z components to `[zone_min + camera_edge_margin, zone_max - camera_edge_margin]`.
  - On the `64m × 64m` Phase 0/1 courtyard (`[-32.0, +32.0]`) with provisional `camera_edge_margin = 8.0 m`, `CameraTarget` stays inside `[-24.0, +24.0]` so the camera stops panning smoothly before empty void dominates the screen while the player can still walk right up to the `±32.0 m` zone boundary.

---

### 3.5 Provisional Movement & Camera Feel Parameters (`ADR-P009`)

All values below are **provisional tuning parameters** stored in configurable structs (`MovementConfig`, `CameraFollowConfig`) and are not permanently locked design numbers:

| Parameter | Provisional Value | Purpose / Rationale |
|---|---|---|
| `base_move_speed` | `3.7 m/s` (provisional world-scale baseline) | Starting point inspired by commonly documented PoE1 base movement speed; calibrate against actual player capsule and scene scale. |
| `movement_speed_multiplier` | `1.0` | Separate multiplicative stat for boots, passives, buffs and debuffs. |
| `action_speed_multiplier` | `1.0` | Separate multiplier for animation/action rate; distinct from movement speed. |
| `acceleration` | `80.0 m/s²` | Very short ramp for continuity only; movement should feel almost immediate, not momentum-driven. |
| `deceleration` | `120.0 m/s²` | Crisp stopping with minimal glide; tune to avoid visible overshoot. |
| `arrival_tolerance` | `0.10 m` | Small destination completion threshold. |
| `waypoint_tolerance` | `0.15 m` | Tight waypoint transition radius; carry remaining frame distance across segments. |
| `turn_rate_rad_per_sec` | `18.0 rad/s` | Responsive shortest-arc facing; tune against animation quality, not as a source of lateral momentum. |
| `agent_radius` | `0.45 m` | Obstacle inflation radius (`0.35 m` capsule + `0.10 m` clearance). |
| `nav_cell_size` | `0.50 m` | Grid resolution (`128 × 128` cells for `64m × 64m`). |
| `max_click_clamp_radius` | `4.0 m` | Maximum search radius to snap an obstacle interior click to a walkable edge. |
| `camera_follow_smoothing` | `10.0 s⁻¹` | Exponential damping rate (~95% settled in `0.30 s`). |
| `camera_edge_margin` | `8.0 m` | Keeps `CameraTarget` inside `[-24.0, +24.0]` on the `±32.0 m` courtyard. |
| `max_step_dt` | `0.05 s` | Caps integration step at 20 FPS equivalent to prevent tunneling or overshoot. |

---

## 4. Explicit Exclusions

Phase 1 must **not** introduce:
- Combat, targeting, hitboxes, damage, or enemy health.
- Enemies, monsters, or AI behaviors.
- Skills, support gems, cooldowns, or character resources.
- Inventory, items, affixes, loot drops, or equipment.
- Character progression, attributes, or passive trees.
- Quests, campaign progression, zone transitions, or boss encounters.
- Save/load persistence or ECS serialization.
- Networking, multiplayer, production UI, audio, or external physics/animation dependencies.

---

## 5. Planned Implementation Sequence (After Phase 0 Acceptance)

1. Verify all Phase 0 acceptance commands (`cargo fmt`, `cargo check`, `cargo test`, `cargo clippy`, `arpg_content_check`, and native `arpg_app` smoke test) pass locally first.
2. Add `arpg_domain::navigation` and `arpg_domain::movement` with comprehensive pure unit tests.
3. Update `arpg_app::plugins::world` to register static obstacle footprints for the origin plinth and courtyard pillars and define a clear walkable player spawn coordinate.
4. Add `arpg_app::plugins::player` (or `movement` + `navigation` runtime modules) and refactor `camera.rs` + `input.rs` into the ordered `Update` pipeline (`InputSet` -> `NavigationSet` -> `MovementSet` -> `CameraFollowSet`).
5. Add headless Bevy integration tests in `arpg_app` covering click -> route -> arrival -> camera follow clamp.
6. Run the full workspace validation suite and native manual smoke test.

---

## 6. Phase 1 Acceptance Criteria

Phase 1 is accepted only when **Phase 0 is accepted** and all of the following pass:

1. **Automated pure domain tests (`arpg_domain`):**
   - Grid baking inflates static obstacles by `agent_radius` and rejects out-of-bounds coordinates.
   - A* finds deterministic shortest walkable paths around obstacles without diagonal corner cutting.
   - String-pulling preserves walkability invariants across open cells.
   - Blocked interior clicks clamp to nearest reachable walkable boundary; truly unreachable targets fail safely without panics or invalid paths.
   - Movement kinematics tests verify near-immediate start, crisp arrival, no retained lateral momentum on retarget, distance-budget traversal across multiple waypoints, `arrival_tolerance` stopping, and `max_step_dt` stability.
   - Movement-speed and action-speed multipliers are independent inputs with explicit composition tests; both default to `1.0`.
   - Cursor-held retargeting updates only when the target cell/threshold changes; releasing preserves the last valid destination.
2. **Automated headless ECS tests (`arpg_app`):**
   - `GroundClickMessage` moves `Player` along a valid route and sets `MovementPhase::Idle` upon arrival.
   - Subsequent clicks immediately retarget movement without teleporting or penetrating blocked cells.
   - Holding the move button while moving retargets toward the current cursor ground point; releasing retains the last valid destination.
   - Rapid 180-degree retargeting produces no prolonged lateral drift or wide inertial arc.
   - `CameraTarget` smoothly tracks the player and clamps within `camera_edge_margin` at zone boundaries.
3. **Workspace validation commands from `/game`:**
   - `cargo fmt --all --check` passes.
   - `cargo check --workspace` passes.
   - `cargo test --workspace` passes.
   - `cargo clippy --workspace --all-targets` passes with zero warnings.
   - `cargo run -p arpg_content_check -- assets/data` passes.
4. **Native manual smoke test (`cargo run -p arpg_app`):**
   - Player placeholder spawns cleanly in the courtyard (not overlapping the origin plinth).
   - A short click on open ground moves the player to the marker and stops precisely on arrival.
   - Holding the move button while moving follows cursor retargets; releasing continues toward the last accepted destination.
   - Rapidly retargeting behind the player redirects promptly without visible sideways sliding; movement never triggers an attack.
   - Clicking behind a pillar routes cleanly around the pillar without clipping.
   - Clicking rapidly while moving smoothly redirects the player.
   - Walking toward courtyard edges pans the camera smoothly and clamps framing at the margin.
5. **Root workbench integrity:** `npm run lint` and `npm run build` continue to pass from repository root.
