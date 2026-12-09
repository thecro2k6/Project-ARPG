# Phase 1 Specification — Player, Camera, and Movement

**Status:** Implemented in `/game` source — awaiting Cargo & native PC validation (Phase 0 local validation also remains pending)  
**Scope:** Player representation, click-to-move navigation, static obstacle handling, and smooth fixed-angle camera follow  
**Last updated:** 2026-12-09  

 > **Validation notice:** [Phase 0](../phase-0/PHASE_0_SPEC.md) source implementation exists, but Cargo compilation, tests, Clippy, and native Bevy smoke testing remain pending on a Rust-enabled host. These checks remain required before Phase 0 can be marked **Accepted**, but their local-only availability does **not** block Phase 1 implementation. Any defects exposed later must be fixed and documented; do not claim unrun checks passed.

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
   - **Phase 1 change:** Split projection sync (`resource_changed::<CameraConfig>`) from transform sync so `CameraFollowSet` never rebuilds `Projection` every frame; add frame-rate-independent smoothed camera follow (`CameraFollowConfig`), snap on `AppState::InWorld` spawn, and clamp `CameraTarget.position` inside zone-edge margins.
2. **`InputPlugin` (`input.rs`):**
   - Currently places `ClickMarker` at any raw ground hit inside `[-32, +32]` without checking static obstacles or reachability, triggers only on `just_pressed`, and never hides `ClickMarker` after arrival.
   - **Phase 1 change:** Keep `ray_ground_intersection` and `is_within_ground_bounds` intact, support PoE1-style move-only press + hold-to-retarget + persistent-destination-on-release, resolve clicked points through the navigation grid (clamping obstacle clicks to nearest walkable reachable point, or ignoring truly unreachable clicks), and hide `ClickMarker` when the player stops at the destination.
3. **`WorldPlugin::setup_test_environment` (`world.rs`):**
   - Currently spawns the central origin plinth/spire at `(0.0, 0.0, 0.0)` and four `1.1m × 2.8m × 1.1m` pillars at `(±7.5, ±7.5)` as purely visual meshes with no obstacle footprints.
   - **Phase 1 change:** Register static obstacle footprints for the origin plinth (`radius 1.35 m`) and the four pillars (`1.1m × 1.1m`) in the zone navigation grid, and spawn the player at a clear walkable offset (for example `(0.0, 0.0, 3.5)`) rather than `(0.0, 0.0, 0.0)`.

### 2.3 Potential Bevy Schedule Conflicts

- **Camera-Raycast Frame Skew & One-Frame Input Latency (`input.rs` vs `camera.rs`):**
  - Phase 0 schedules `(handle_ground_click, update_click_marker, draw_click_gizmo).chain()` in `PostUpdate.after(TransformSystems::Propagate)`, while `CameraPlugin` runs in `Update`.
  - When the camera was stationary in Phase 0, `PostUpdate` was harmless. Once `CameraTarget` moves continuously in Phase 1, running camera follow in `Update` -> `TransformSystems::Propagate` -> `handle_ground_click` in `PostUpdate` causes two problems:
    1. The user clicked a pixel rendered with the **previous** frame's `GlobalTransform` (propagated at the end of frame `N - 1`), whereas `PostUpdate` in frame `N` would unproject using frame `N`'s **newly moved** camera `GlobalTransform`.
    2. Writing `GroundClickMessage` in `PostUpdate` means `Update`-stage navigation and movement systems would not read the click until frame `N + 1`.
  - **Phase 1 resolution:** Define explicit `SystemSet` ordering in `Update` (`GameplaySet`):
    `Input -> Navigation -> Movement -> CameraFollow -> VisualSync`
    1. `GameplaySet::Input` raycasts using `MainCamera`'s rendered-frame `GlobalTransform` (exact match for the frame currently displayed to the user).
    2. `GameplaySet::Navigation` resolves the destination and updates `PlanarMovementState` (throttled on cell/threshold change) in the same frame.
    3. `GameplaySet::Movement` advances `Player` `Transform` and sets `MovementPhase::Idle` on arrival.
    4. `GameplaySet::CameraFollow` damps `CameraTarget.position` and immediately updates `MainCamera`'s `Transform` (without mutating `Projection` unless `CameraConfig` changed).
    5. `GameplaySet::VisualSync` updates `ClickMarker` `Transform`/`Visibility` and `Gizmos::circle` before `PostUpdate` runs `TransformSystems::Propagate` for rendering.

### 2.4 Missing Abstractions Needed for Phase 1

- `arpg_domain::navigation`: `NavGrid2d`, `GridCoord`, `ObstacleFootprint` (`Circle` / `Aabb`), `NavPath`, `NavQueryResult`, connected-component IDs, and deterministic A* + supercover line-of-sight string-pulling.
- `arpg_domain::movement`: `MovementConfig`, `MovementModifiers`, `MovementPhase`, `PlanarKinematics`, and deterministic `step_planar_movement`.
- `arpg_app` headless test separation: decouple pure `NavigationPlugin` / `MovementPlugin` / `CameraFollow` logic from `StandardMaterial` and `Mesh3d` visual spawning so `build_headless_app()` can test click -> path -> movement -> camera-follow transitions under `MinimalPlugins`.

### 2.5 Phase 0 Inspection Notes (No Silent Rewrite)

- Preserve Phase 0 behavior and acceptance scope while implementing Phase 1; Phase 1 may refactor shared input/camera systems where required by the approved Phase 1 design.
- Record any regression or defect discovered in Phase 0 code and correct it as part of the relevant implementation rather than waiting for local validation. Keep Phase 0's acceptance status honest until its checks are run.

---

## 3. Technical Design

### 3.1 Player Representation

#### Entity & Component Ownership (`arpg_app`)

- **Player entity** spawned `OnEnter(AppState::InWorld)` at a validated walkable spawn coordinate (default `(0.0, 0.0, 3.5)` facing `-Z`):
  - `Player` (marker component)
  - `PlayerMovementConfig` (wraps `MovementConfig`), `PlayerMovementModifiers` (wraps `MovementModifiers`)
  - `PlayerMovementState` (wraps pure-domain `PlanarMovementState`: `MovementPhase`, scalar `current_speed`, normalized `active_direction`, `facing_yaw`, `VecDeque<PlanarPoint>` remaining waypoints, and `Option<PlanarPoint>` `final_destination`)
  - `Transform` (world-space ground-anchored `translation` with `y = 0.0`, Y-axis `rotation` from facing yaw) + `GlobalTransform` + `Visibility`
- **Placeholder visual representation:**
  - Child visual mesh entities (`ChildOf`) attached to the `Player` entity so the logical root `Transform` remains anchored at `Y = 0.0` on the ground plane:
    - Body: `Capsule3d::new(0.35, 0.90)` (total height `1.60 m`, offset `+0.80 m` on Y) in muted dark-iron `StandardMaterial`.
    - Facing indicator: small `Cuboid::new(0.24, 0.16, 0.30)` visor/crest at `(0.0, 1.25, -0.32)` in muted amber/brass so facing direction and turning behavior are unmistakable from the `48°` isometric angle.
  - No production skeletal meshes, glTF rigs, animation state machines, or physics rigidbodies are introduced in Phase 1.

#### Domain vs. Bevy ECS Separation

| Layer | Owns | Must Not Own |
|---|---|---|
| `arpg_domain` | `MovementConfig`, `MovementModifiers`, `MovementPhase`, `PlanarMovementState`, `NavGrid2d`, `ObstacleFootprint`, A* pathfinder, string-pulling, nearest-walkable projection, pure `f32` planar math | `bevy::*`, `Transform`, `Entity`, `Time`, `Assets`, `StandardMaterial` |
| `arpg_app` | `Player`, `PlayerMovementConfig`, `PlayerMovementModifiers`, `PlayerMovementState`, `NavWorld`, `GameplaySet`, input raycasting, mesh spawning, `Transform` sync, `CameraTarget` smoothing | Duplicate pathfinding or duplicated arrival/deceleration math |

---

### 3.2 Click-to-Move Contract

1. **Input capture — PoE1-style move-only cursor control:**
   - A left-button press begins a move command immediately. While the button remains held, sample the cursor's ground projection and continuously update the ground destination as the cursor moves. This is continuous cursor-directed retargeting, not WASD movement.
   - On button release, retain the most recently accepted valid destination and continue moving toward it. A short click therefore remains a complete point-to-point movement command.
   - A new press while moving immediately replaces the active destination. Ignore clicks over UI when UI exists; Phase 1 has no production UI.
   - Keep the move-only binding semantically separate from future attack/skill bindings. A movement command must never accidentally trigger a basic attack or skill.
2. **Ray, bounds, and held-cursor route throttling:**
   - Convert cursor position via `Camera::viewport_to_world`, intersect ground via `ray_ground_intersection`, and verify `is_within_ground_bounds` in `GroundPlane` local space.
   - While the move button is held, **do not run A\* every frame**:
     - If the sampled ground point is within `held_retarget_distance_threshold` (`0.15 m`) of the current active destination **and** resolves to the same grid cell, skip path recomputation for that frame.
     - If the target grid cell is unchanged and the penultimate path point (or player) has grid line-of-sight to the new sub-cell point, update `final_destination` directly **without running A\***.
     - Run A\* **only** when the resolved target grid cell changes (or direct LOS from the preceding waypoint fails).
3. **Destination resolution & invalid input:**
   - Non-finite rays, parallel/grazing rays, behind-origin hits, or cursor positions outside the `64m × 64m` ground bounds are ignored without discarding or corrupting the current valid destination/path (including during a held-button drag near window edges).
   - If the target lies inside an inflated obstacle footprint, deterministically select the nearest walkable cell within `max_click_clamp_radius = 4.0 m`. Rank by squared distance from the requested point, then stable row-major cell index as tie-breaker, requiring $O(1)$ connected-component reachability from the player's current cell.
   - If no walkable reachable cell exists, preserve the current destination and path; never route through blocked cells or silently choose an unrelated distant point.
   - A resolved target within `arrival_tolerance` (`0.10 m`) of the player transitions cleanly to `MovementPhase::Idle`, clears waypoints and speed, and hides `ClickMarker` (preventing jitter when holding LMB directly over the character).
4. **Speed composition, immediate retargeting, and zero lateral momentum:**
   - Keep **base speed**, **movement-speed multiplier**, and **action-speed multiplier** as three distinct domain inputs (`MovementConfig` + `MovementModifiers`):
     $$\text{effective\_speed} = \max(0, \text{base\_move\_speed}) \cdot \max(0, \text{movement\_speed\_multiplier}) \cdot \max(0, \text{action\_speed\_multiplier})$$
     Non-finite inputs sanitize safely to `0.0` (modifiers default to `1.0`). When `effective_speed == 0.0` (e.g., future freeze/zero-action-speed states), movement halts cleanly with zero `NaN`s and without corrupting the destination.
   - **Zero retained lateral momentum invariant:** Do **not** integrate an unconstrained 2D inertial velocity vector across direction changes. Instead, represent locomotion state as **scalar forward speed** `current_speed` strictly aligned along the current active segment direction $\hat{\mathbf{d}}_{\text{active}}$ ($\mathbf{v} = \hat{\mathbf{d}}_{\text{active}} \cdot \text{current\_speed}$). When $\hat{\mathbf{d}}_{\text{active}}$ changes on waypoint advance or destination retargeting:
     $$\text{current\_speed}_{\text{next}} = \max\bigl(0,\; (\hat{\mathbf{d}}_{\text{prev}} \cdot \hat{\mathbf{d}}_{\text{new}}) \cdot \text{current\_speed}\bigr)$$
     Small cursor adjustments preserve forward pace smoothly, whereas orthogonal or $180^\circ$ reversals immediately zero any opposing/lateral component (`dot <= 0 -> 0.0`), eliminating sideways drift, sliding, and wide steering arcs at any movement speed.
   - From `0`, `acceleration` (`80.0 m/s²` provisional) reaches `3.7 m/s` in ~`0.046 s` for visual/animation continuity while feeling near-immediate.
   - Face the actual planar travel direction ($\hat{\mathbf{d}}_{\text{active}}$) via shortest-arc yaw interpolation at `turn_rate_rad_per_sec` (`18.0 rad/s` provisional); orientation never causes sideways movement drift.
5. **Multi-waypoint traversal, stopping, and collision safety:**
   - Bound frame delta with `dt_clamped = dt.clamp(0.0, max_step_dt)` (`max_step_dt = 0.05 s`) and reject non-finite deltas.
   - Advance along waypoints using a step distance budget (`remaining_budget = step_speed * dt_clamped`):
     - For **intermediate waypoints**, if `remaining_budget >= dist_to_waypoint` (or remaining distance after step `<= waypoint_tolerance = 0.15 m`), advance/pop the waypoint, subtract the consumed distance from `remaining_budget`, and continue consuming `remaining_budget` along the next segment in the same frame so fast/laggy frames never overshoot corners or stall.
     - For the **final destination**, cap step distance to `dist_to_dest` (`move_dist = remaining_budget.min(dist_to_dest)`). Within the tiny final braking window $d_{\text{brake}} = \frac{v^2}{2 a_{\text{decel}}}$ (~`0.057 m` at `3.7 m/s` and `120 m/s²`), apply deceleration down to a small minimum completion floor (`0.5 * base_move_speed` or direct arrival clamp) so asymptotic deceleration never stalls outside `arrival_tolerance`. Once `dist_to_dest <= arrival_tolerance` (`0.10 m`) or `move_dist >= dist_to_dest`, snap cleanly to `final_destination` (verified walkable), zero `current_speed`, set `MovementPhase::Idle`, and hide `ClickMarker`.
   - Validate every candidate movement segment against the inflated navigation grid. If an unexpected block is encountered, halt safely at the last walkable point (with optional axis-aligned fallback only across verified walkable cells) and mark the route dirty for recomputation; never tunnel through obstacles.
6. **Marker feedback:** Move `ClickMarker` and amber `Gizmos::circle` to the **resolved walkable destination** (never inside a blocked pillar). Keep it visible while a destination is active (`MovementPhase::Moving`) and hide it immediately on arrival (`MovementPhase::Idle`).

### 3.2.1 PoE1 Movement Reference and Deliberate Adaptations

The target is **Path of Exile 1's classic mouse-driven movement feel**, not a literal recreation of its proprietary simulation:

- **Cursor-directed move-only input:** a press establishes movement and holding updates the ground destination as the cursor moves. Releasing leaves the latest destination active, supporting both continuous cursor tracking and single-click point-to-point traversal.
- **Immediate intent response:** the character redirects promptly along the new path vector without heavy inertia, lateral drift, or wide steering arcs.
- **Precise arrival:** movement stops cleanly at the requested reachable point without a conspicuous braking glide or overshoot.
- **Separate movement speed and action speed:** in PoE1, movement speed modifies travel speed while action speed independently scales all action rates (both locomotion speed and animation/skill execution speed). Project ARPG models them as separate multiplicative domain inputs (`effective_speed = base * movement_speed_multiplier * action_speed_multiplier`) so future buffs, chills, freezes, and animation playback rates compose cleanly without collapsing two distinct mechanics into one stat.
- **Pathing quality:** retain global pathfinding, obstacle clearance, narrow-passage reliability, and path smoothing. Grid A* + LOS string-pulling is our implementation choice; the player-facing result should feel smooth and reliable around corners and tight doorways.
- **Facing and animation:** face the actual travel direction responsively. Future locomotion animation will be driven by actual planar speed and `action_speed_multiplier`, never used to introduce sluggish movement inertia.
- **Move-only semantics:** movement input remains isolated from attacks and skills so a movement command can never accidentally trigger an attack.

Public references describe PoE1's movement-speed and action-speed distinction, the move-only binding convention, and GGG's 3.7 pathing/fluidity improvements. They do not disclose exact internal acceleration, braking, or steering constants. Therefore the numeric values in Section 3.5 are **Project ARPG provisional tuning hypotheses**, not claims about PoE1's internal values.

References:
- [PoE Wiki — Moving](https://www.poewiki.net/wiki/Moving)
- [PoE Wiki — Action speed](https://www.poewiki.net/wiki/Action_speed)
- [PoE Vault — Beginner guide (move-only binding)](https://www.poe-vault.com/guides/path-of-exile-beginner-guide-welcome-to-wraeclast-fresh-exiles-start-here)
- [Path of Exile 3.7.0 patch notes (pathing and animation fluidity)](https://poedb.tw/us/Version_3.7.0)

### 3.3 Navigation & Obstacle Handling Evaluation

Three navigation strategies were evaluated for Project ARPG's handcrafted connected zones and Phase 1 scope:

| Criterion | 1. 2D Uniform Grid A* + String-Pulling | 2. Navmesh (Recast / Polyanya / `vleue_navigator`) | 3. Direct Movement + Local Avoidance (Raycast / ORCA) |
|---|---|---|---|
| **Implementation complexity** | **Low.** ~250–350 lines of clean pure Rust (`NavGrid2d`, binary-heap A*, integer octile cost, supercover LOS smoothing). | **High.** Polygon triangulation/baking, mesh boundaries, funnel smoothing, or third-party Bevy `0.20.1` crate integration. | **Low–Medium**, but **incomplete**: gets trapped in concave U-shaped rooms/pillars without a global planner. |
| **Bevy `0.20.1` integration** | **Trivial.** Pure `arpg_domain` types wrapped in a Bevy `Resource`; zero crate compatibility lag. | Requires validating external crate support against Bevy `0.20.1` and asset/baking pipelines. | Simple runtime steering, but fragile against corner oscillation. |
| **Performance** | **Excellent for zone scale.** `64m × 64m` at `0.5m` cells = `128 × 128` (`16,384` cells, ~16 KB). The grid is small enough to be a reasonable initial choice; measure query cost in profiling rather than assuming a latency target. | Very fast at large open scales; higher build/bake cost when zone layouts iterate. | Fast per-step, poor worst-case when blocked or oscillating. |
| **Determinism** | Deterministic for identical grid/input state. Integer-scaled octile costs + explicit tie-breaking on `(f_cost, h_cost, cell_index)` avoid dependence on floating-point path-cost accumulation. | Floating-point polygon edge tolerances can vary across compilers/builds without care. | Sensitive to tick rate (`dt`) and obstacle normals. |
| **Testability** | **Ideal.** Runs in pure `cargo test -p arpg_domain` with zero ECS/render setup. | Requires geometry/navmesh fixture builders or engine harness. | Requires multi-step simulation loops; hard to assert shortest/valid path invariants. |
| **Handcrafted zone suitability** | **Strong for planar/2.5D zones.** Easy to mark walls, pillars, cliffs, and zone portals; supports future navmesh upgrade behind domain boundary. | Best if zones later add overlapping multi-story bridges or steep free-form 3D terrain. | Unsuitable as primary navigation in authored ruins/dungeons with choke points. |

#### Selected Approach (`ADR-P007`)

**Recommendation:** Adopt **2D Uniform Grid A\* with Agent-Radius Inflation and Supercover Line-of-Sight String-Pulling** inside `arpg_domain::navigation` (zero external navigation dependencies).

**Required Phase 1 invariants:**
- **Walkable & non-walkable cells:** `NavCell::{Walkable, Blocked}` stored in a deterministic row-major grid (`width × height`), accompanied by precomputed `component_id: Vec<u32>` from an initial flood-fill for $O(1)$ reachability queries.
- **Static obstacle inflation:** Obstacles (`Circle` for the central plinth, `Aabb` for the four pillars and perimeter wall bands) are expanded by `agent_radius` (`0.45 m`) using exact signed-distance checks (rounded-corner Minkowski expansion on `Aabb`s so narrow passages around corners are not over-blocked) during grid baking.
- **Deterministic tie-breaking:** A* uses integer-scaled costs (cardinal `= 1000`, diagonal `= 1414`) and orders open-set ties deterministically by `(f_cost, h_cost, cell_index)`.
- **No corner cutting:** Diagonal movement `(dx, dz)` is permitted only when both orthogonal neighbors `(x + dx, z)` and `(x, z + dz)` are walkable.
- **Safe string-pulling:** Post-process A* waypoints using **supercover grid line-of-sight** (visiting all touched cells including both orthogonal cells when crossing a grid corner) so path smoothing produces straight diagonals without ever clipping an inflated corner.
- **Reliable narrow passages:** Authored narrow passages must maintain clear geometric width $\ge 2 \cdot \text{agent\_radius} + \text{nav\_cell\_size}$ (`>= 1.40 m`, verified via a `1.50 m`–`2.00 m` narrow-passage test fixture) so at least one continuous walkable cell lane survives inflation; if floating-point drift puts a player position marginally on a blocked border cell, A* permits stepping out from an adjacent walkable neighbor within 1 cell before failing.
- **Unreachable destinations:** Connected-component check rejects disconnected destinations in $O(1)$ without flooding the full grid; bounded nearest-walkable projection (`4.0 m`) only considers cells sharing the player's `component_id`.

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
| `held_retarget_distance_threshold` | `0.15 m` | Minimum cursor ground delta within the same grid cell before updating `final_destination` while LMB is held (avoids redundant A* queries). |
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
- Networking, multiplayer, WASD movement, production UI, audio, or external physics/animation dependencies.

---

## 5. Implementation Sequence & Status

1. **Completed in source:** Carried forward Phase 0 source with unverified local checks accurately documented; fixed Phase 0 schedule readiness for Phase 1.
2. **Completed in source:** Added `arpg_domain::navigation` (`NavGrid2d`, rounded-corner obstacle inflation, connected components, deterministic integer-cost A*, supercover LOS smoothing) and `arpg_domain::movement` (`MovementConfig`, `MovementModifiers`, `PlanarMovementState`, throttled held-cursor retargeting, scalar-speed projection) with unit tests.
3. **Completed in source:** Updated `arpg_app::plugins::world` (`NavWorld`, courtyard plinth/pillar footprints, `PLAYER_SPAWN_POSITION`, and headless construction support).
4. **Completed in source:** Added `arpg_app::plugins::player` (`PlayerPlugin`) and refactored `camera.rs` + `input.rs` into the ordered `Update` pipeline (`GameplaySet::{Input, Navigation, Movement, CameraFollow, VisualSync}`).
5. **Completed in source:** Added headless Bevy integration tests (`build_headless_gameplay_app`) in `arpg_app` covering spawn, click/hold/release, $180^\circ$ retargeting, pillar navigation/clamping, and smoothed edge-clamped camera follow.
6. **Pending (requires Rust-enabled host):** Run the full workspace validation suite (`cargo fmt`, `check`, `test`, `clippy`, `arpg_content_check`) and native manual smoke test (`cargo run -p arpg_app`).

---

## 6. Phase 1 Acceptance Criteria

Phase 1 is accepted when its own implementation and acceptance criteria below are demonstrated. Pending Phase 0 PC-only validation must remain explicitly recorded and must not be represented as passed, but it does not block Phase 1 implementation or acceptance when the Phase 1 work is independently validated.

1. **Automated pure domain tests (`arpg_domain`):**
   - Grid baking inflates static obstacles by `agent_radius` (rounded-corner Minkowski footprint) and rejects out-of-bounds coordinates.
   - A* finds deterministic shortest walkable paths around obstacles with deterministic tie-breaking and zero diagonal corner cutting.
   - Narrow-passage fixture (`1.50 m–2.00 m` clear width between obstacles) produces valid continuous paths without false blocking.
   - Supercover string-pulling preserves walkability invariants across open cells without cutting corners.
   - Blocked interior clicks clamp deterministically to the nearest reachable walkable boundary; disconnected/unreachable targets fail safely in $O(1)$ without panics or invalid paths.
   - Movement kinematics tests cover:
     - Short-click point-to-point movement and exact stopping within `arrival_tolerance` (`0.10 m`) with zero overshoot.
     - Rapid $180^\circ$ destination changes with zero retained lateral momentum or wide steering arcs.
     - Remaining frame distance budget consumed cleanly across multiple waypoints without corner overshoot.
     - Large frame-time deltas (`dt > max_step_dt`) clamped safely without obstacle penetration or destination overshoot.
     - Independent `movement_speed_multiplier` and `action_speed_multiplier` composition (default `1.0`, multiplicative stacking, zero-speed halt, and non-finite clamping).
     - Held-cursor retarget throttling (`held_retarget_distance_threshold` + same-cell check) avoiding redundant A* recomputation.
2. **Automated headless ECS tests (`arpg_app`):**
   - Short left-click (`just_pressed` then release) moves `Player` along a valid route and sets `MovementPhase::Idle` upon arrival.
   - Holding left mouse button while moving continuously retargets toward the current cursor ground projection; releasing preserves the last valid destination and finishes arrival.
   - Subsequent clicks while moving immediately replace the destination without teleporting or penetrating blocked cells.
   - Rapid $180^\circ$ cursor retargeting reverses travel cleanly with zero prolonged lateral drift.
   - `CameraTarget` smoothly tracks the moving `Player` and clamps within `camera_edge_margin` at zone boundaries without rebuilding `Projection`.
3. **Workspace validation commands from `/game`:**
   - `cargo fmt --all --check` passes.
   - `cargo check --workspace` passes.
   - `cargo test --workspace` passes.
   - `cargo clippy --workspace --all-targets` passes with zero warnings.
   - `cargo run -p arpg_content_check -- assets/data` passes.
4. **Native manual smoke test (`cargo run -p arpg_app`):**
   - Player placeholder spawns cleanly in the courtyard (not overlapping the origin plinth).
   - A short click on open ground moves the player to the marker and stops precisely on arrival (marker hides).
   - Holding the move button while moving follows cursor retargets smoothly; releasing continues to the last accepted destination.
   - Rapidly retargeting behind the player ($180^\circ$) redirects promptly without visible sideways sliding; move-only input never triggers an attack.
   - Clicking behind a pillar or through a narrow gap routes cleanly without clipping.
   - Walking toward courtyard edges pans the camera smoothly and clamps framing at the margin.
5. **Root workbench integrity:** `npm run lint` and `npm run build` continue to pass from repository root.
