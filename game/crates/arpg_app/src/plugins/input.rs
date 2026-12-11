//! Mouse cursor raycasting for enemy selection, ground movement, cursor world aim, and action bindings.

use arpg_domain::combat::ray_sphere_intersection;
use arpg_domain::ids::SkillId;
use arpg_domain::navigation::PlanarPoint;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

use crate::plugins::GameplaySet;
use crate::plugins::camera::MainCamera;
use crate::plugins::campaign::{
    GameCampaignCatalog, RespawnAtCheckpointRequest, ZoneInteractRequest,
};
use crate::plugins::combat::{
    CombatantDead, CombatantHealth, Enemy, EnemySelectRequest, TargetableProxy, area_burst_id,
    basic_strike_id, evade_id, heavy_strike_id,
};
use crate::plugins::items::{
    InventoryPanelState, PickupInteractRequest, SaveLoadRequest, UiInputCapture, WorldPickup,
    WorldPickupProxy,
};
use crate::plugins::player::Player;
use crate::plugins::progression::ProgressionPanelState;
use crate::plugins::world::{GROUND_HALF_EXTENT, GroundPlane, NavWorld};
use crate::states::AppState;

/// Minimum absolute dot product between ray direction and plane normal to avoid
/// parallel or extreme near-horizon intersections.
const MIN_RAY_PLANE_DOT: f32 = 1e-4;

/// Configurable mouse and keyboard bindings for Phase 3–6 combat, pickups, UI, progression, zones, and saves.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionBindings {
    /// Mouse button binding for Basic Strike (default: `MouseButton::Right`).
    pub basic_strike_mouse: MouseButton,
    /// Keyboard fallback binding for Basic Strike (default: `KeyCode::Digit1`).
    pub basic_strike_key: KeyCode,
    /// Keyboard binding for Heavy Strike (default: `KeyCode::KeyQ`).
    pub heavy_strike_key: KeyCode,
    /// Keyboard binding for Area Burst (default: `KeyCode::KeyW`).
    pub area_burst_key: KeyCode,
    /// Keyboard binding for Defensive Evade (default: `KeyCode::Space`).
    pub evade_key: KeyCode,
    /// Keyboard binding to pick up the nearest nearby world drop (default: `KeyCode::KeyF`).
    pub pickup_key: KeyCode,
    /// Keyboard binding to interact with a nearby zone transition or checkpoint (default: `KeyCode::KeyE`).
    pub interact_key: KeyCode,
    /// Keyboard binding to recover at the active checkpoint while dead (default: `KeyCode::KeyR`).
    pub respawn_key: KeyCode,
    /// Keyboard binding to toggle the Inventory & Equipment panel (default: `KeyCode::KeyI`).
    pub toggle_inventory_key: KeyCode,
    /// Keyboard binding to toggle the Character Progression panel (default: `KeyCode::KeyP`).
    pub toggle_progression_key: KeyCode,
    /// Keyboard binding to save character inventory/equipment/progression/campaign/health state (default: `KeyCode::F5`).
    pub save_key: KeyCode,
    /// Keyboard binding to load saved state (default: `KeyCode::F9`).
    pub load_key: KeyCode,
}

impl Default for ActionBindings {
    fn default() -> Self {
        Self {
            basic_strike_mouse: MouseButton::Right,
            basic_strike_key: KeyCode::Digit1,
            heavy_strike_key: KeyCode::KeyQ,
            area_burst_key: KeyCode::KeyW,
            evade_key: KeyCode::Space,
            pickup_key: KeyCode::KeyF,
            interact_key: KeyCode::KeyE,
            respawn_key: KeyCode::KeyR,
            toggle_inventory_key: KeyCode::KeyI,
            toggle_progression_key: KeyCode::KeyP,
            save_key: KeyCode::F5,
            load_key: KeyCode::F9,
        }
    }
}

/// Continuously sampled bounded cursor ground coordinate (`Y = 0`) for skill aiming.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct CursorWorldAim {
    /// Latest valid ground intersection beneath the primary window cursor, if any.
    pub world_position: Option<Vec3>,
}

impl CursorWorldAim {
    /// Returns the planar `(x, z)` aim coordinate when finite and available.
    #[must_use]
    pub fn planar(&self) -> Option<PlanarPoint> {
        let pos = self.world_position?;
        if !pos.is_finite() {
            return None;
        }
        Some(PlanarPoint::new(pos.x, pos.z))
    }
}

/// Explicit player skill or Evade request emitted when an action binding is pressed.
#[derive(Message, Debug, Clone)]
pub struct PlayerActionRequest {
    /// Requested skill identifier (`skill.basic_strike`, `skill.heavy_strike`, `skill.area_burst`, `skill.evade`).
    pub skill_id: SkillId,
    /// Optional explicit planar ground aim point sampled at trigger time.
    pub cursor_world_aim: Option<PlanarPoint>,
}

/// Message emitted on an initial left mouse press intersecting the ground plane.
#[derive(Message, Debug, Clone, Copy)]
pub struct GroundClickMessage {
    /// World-space intersection point on the ground plane.
    pub world_position: Vec3,
}

/// Move-only cursor navigation sample emitted on press and while held.
#[derive(Message, Debug, Clone, Copy)]
pub struct GroundMoveRequest {
    /// World-space intersection point on the ground plane.
    pub world_position: Vec3,
    /// `false` on initial press (`just_pressed`), `true` while button remains held.
    pub is_held: bool,
}

/// Stores the currently active resolved world-space movement destination, if any.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct GroundSelection {
    /// Active resolved walkable destination in world space, or `None` when idle.
    pub last_world_position: Option<Vec3>,
}

/// Marker component for the visual ground-destination indicator entity.
#[derive(Component, Debug)]
pub struct ClickMarker;

/// Tracks whether the active left mouse button press captured an enemy, pickup, or ground movement.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum LmbCaptureMode {
    /// Left mouse button is idle or did not hit a valid target/ground on press.
    #[default]
    Idle,
    /// Left mouse press selected an enemy; holding must not emit ground movement commands.
    EnemyClick,
    /// Left mouse press clicked a world pickup; holding must not emit stray ground movement.
    WorldPickupClick,
    /// Left mouse press started ground movement; holding continuously samples ground coordinates.
    GroundMove,
}

/// Resource tracking current left-mouse capture mode across press/hold/release frames.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PointerActionState {
    /// Active LMB interaction mode.
    pub mode: LmbCaptureMode,
}

/// Registers cursor raycasting, enemy/ground picking, action bindings, and destination marker visuals.
#[derive(Debug, Clone, Copy)]
pub struct InputPlugin {
    /// Enables debug circle gizmo rendering (disable in headless tests without `GizmoPlugin`).
    pub enable_gizmos: bool,
}

impl Default for InputPlugin {
    fn default() -> Self {
        Self {
            enable_gizmos: true,
        }
    }
}

impl InputPlugin {
    /// Creates a headless-compatible [`InputPlugin`] without gizmo systems.
    #[must_use]
    pub const fn headless() -> Self {
        Self {
            enable_gizmos: false,
        }
    }
}

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<GroundClickMessage>()
            .add_message::<GroundMoveRequest>()
            .add_message::<PlayerActionRequest>()
            .init_resource::<GroundSelection>()
            .init_resource::<PointerActionState>()
            .init_resource::<ActionBindings>()
            .init_resource::<CursorWorldAim>()
            .add_systems(OnEnter(AppState::InWorld), spawn_click_marker)
            .add_systems(Update, handle_ground_click.in_set(GameplaySet::Input))
            .add_systems(Update, update_click_marker.in_set(GameplaySet::VisualSync));

        if self.enable_gizmos {
            app.add_systems(Update, draw_click_gizmo.in_set(GameplaySet::VisualSync));
        }
    }
}

/// Classifies the dedicated move-only left mouse button state:
/// - `Some(false)` on initial press (`just_pressed`)
/// - `Some(true)` while continuously held (`pressed` after initial frame)
/// - `None` when released / not held.
#[must_use]
pub fn classify_move_button(buttons: &ButtonInput<MouseButton>) -> Option<bool> {
    if buttons.just_pressed(MouseButton::Left) {
        Some(false)
    } else if buttons.pressed(MouseButton::Left) {
        Some(true)
    } else {
        None
    }
}

/// Returns whether a point lies within the finite square ground plane bounds.
///
/// The point must be expressed in the ground plane entity's local coordinate space.
#[must_use]
pub fn is_within_ground_bounds(local_position: Vec3, half_extent: f32) -> bool {
    local_position.is_finite()
        && half_extent.is_finite()
        && half_extent > 0.0
        && local_position.x.abs() <= half_extent
        && local_position.z.abs() <= half_extent
}

/// Safely intersects a world-space ray with a plane defined by `plane_origin` and
/// `plane_normal`.
///
/// Rejects non-finite inputs, zero/non-finite normals, parallel/near-parallel rays,
/// and intersections behind the ray origin so invalid inputs never yield `NaN` or
/// infinite coordinates.
#[must_use]
pub fn ray_ground_intersection(ray: Ray3d, plane_origin: Vec3, plane_normal: Vec3) -> Option<Vec3> {
    if !ray.origin.is_finite() || !ray.direction.is_finite() || !plane_origin.is_finite() {
        return None;
    }

    let normal_dir = Dir3::new(plane_normal).ok()?;
    let denom = ray.direction.dot(*normal_dir);
    if !denom.is_finite() || denom.abs() < MIN_RAY_PLANE_DOT {
        return None;
    }

    let t = (plane_origin - ray.origin).dot(*normal_dir) / denom;
    if !t.is_finite() || t < 0.0 {
        return None;
    }

    let point = ray.origin + *ray.direction * t;
    if !point.is_finite() {
        return None;
    }

    Some(point)
}

/// Chooses the nearest living enemy spherical hit proxy intersected by `ray`.
///
/// Uses a small distance tolerance with deterministic `Entity::to_bits()` tie-breaking
/// when two proxies intersect at nearly identical depths.
#[must_use]
pub fn pick_nearest_enemy_hit<I>(ray: Ray3d, candidates: I) -> Option<Entity>
where
    I: IntoIterator<Item = (Entity, Vec3, f32)>,
{
    pick_nearest_proxy_with_distance(ray, candidates).map(|(entity, _)| entity)
}

#[must_use]
fn pick_nearest_proxy_with_distance<I>(ray: Ray3d, candidates: I) -> Option<(Entity, f32)>
where
    I: IntoIterator<Item = (Entity, Vec3, f32)>,
{
    if !ray.origin.is_finite() || !ray.direction.is_finite() {
        return None;
    }

    let ray_origin = [ray.origin.x, ray.origin.y, ray.origin.z];
    let ray_dir = [ray.direction.x, ray.direction.y, ray.direction.z];
    let mut best: Option<(Entity, f32)> = None;

    for (entity, center, radius) in candidates {
        let Some(t) =
            ray_sphere_intersection(ray_origin, ray_dir, [center.x, center.y, center.z], radius)
        else {
            continue;
        };

        match best {
            None => best = Some((entity, t)),
            Some((best_entity, best_t)) => {
                if t + 1e-4 < best_t
                    || ((t - best_t).abs() <= 1e-4 && entity.to_bits() < best_entity.to_bits())
                {
                    best = Some((entity, t));
                }
            }
        }
    }

    best
}

#[derive(SystemParam)]
pub(crate) struct InputPickQueries<'w, 's> {
    window_query: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    camera_query: Query<
        'w,
        's,
        (&'static Camera, &'static GlobalTransform),
        (With<MainCamera>, Without<GroundPlane>, Without<Enemy>),
    >,
    ground_query: Query<
        'w,
        's,
        &'static GlobalTransform,
        (With<GroundPlane>, Without<MainCamera>, Without<Enemy>),
    >,
    player_query: Query<'w, 's, &'static CombatantHealth, (With<Player>, Without<Enemy>)>,
    enemy_query: Query<
        'w,
        's,
        (
            Entity,
            &'static GlobalTransform,
            &'static TargetableProxy,
            &'static CombatantHealth,
        ),
        (With<Enemy>, Without<CombatantDead>, Without<Player>),
    >,
    pickup_query: Query<
        'w,
        's,
        (Entity, &'static GlobalTransform, &'static WorldPickupProxy),
        (With<WorldPickup>, Without<Enemy>, Without<Player>),
    >,
}

#[derive(SystemParam)]
pub(crate) struct InputWriters<'w> {
    enemy_requests: MessageWriter<'w, EnemySelectRequest>,
    move_requests: MessageWriter<'w, GroundMoveRequest>,
    click_messages: MessageWriter<'w, GroundClickMessage>,
    action_requests: MessageWriter<'w, PlayerActionRequest>,
    pickup_requests: MessageWriter<'w, PickupInteractRequest>,
    save_requests: MessageWriter<'w, SaveLoadRequest>,
    zone_interact_requests: MessageWriter<'w, ZoneInteractRequest>,
    respawn_requests: MessageWriter<'w, RespawnAtCheckpointRequest>,
}

fn spawn_click_marker(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let marker_mat = materials.add(StandardMaterial {
            base_color: Color::srgb(0.96, 0.62, 0.04),
            emissive: LinearRgba::rgb(1.4, 0.75, 0.08),
            perceptual_roughness: 0.25,
            ..default()
        });

        commands.spawn((
            ClickMarker,
            Mesh3d(meshes.add(Sphere::new(0.22))),
            MeshMaterial3d(marker_mat),
            Transform::from_xyz(0.0, 0.22, 0.0),
            Visibility::Hidden,
        ));
    } else {
        commands.spawn((
            ClickMarker,
            Transform::from_xyz(0.0, 0.22, 0.0),
            GlobalTransform::default(),
            Visibility::Hidden,
        ));
    }
}

/// Resolution produced when evaluating a cursor ray against enemy hit proxies and the ground plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerRayOutcome {
    /// No command should be emitted (held after enemy click or invalid/off-bounds ray).
    Ignored,
    /// A living enemy proxy was selected on initial press.
    SelectedEnemy(Entity),
    /// A valid ground coordinate was hit on press or held drag.
    MoveGround {
        /// World-space intersection point on the ground plane.
        world_position: Vec3,
        /// `false` on initial press, `true` while button remains held.
        is_held: bool,
    },
}

/// Evaluates an unprojected world ray against living enemy proxies first (on initial press)
/// and falls back to bounded ground intersection, maintaining [`PointerActionState`].
pub fn evaluate_pointer_ray<I>(
    ray: Ray3d,
    is_held: bool,
    pointer_state: &mut PointerActionState,
    ground_transform: &GlobalTransform,
    enemy_candidates: I,
) -> PointerRayOutcome
where
    I: IntoIterator<Item = (Entity, Vec3, f32)>,
{
    evaluate_pointer_ray_bounded(
        ray,
        is_held,
        pointer_state,
        ground_transform,
        GROUND_HALF_EXTENT,
        enemy_candidates,
    )
}

/// Evaluates an unprojected world ray against living enemy proxies first and falls back
/// to square ground bounds defined by `ground_half_extent`.
pub fn evaluate_pointer_ray_bounded<I>(
    ray: Ray3d,
    is_held: bool,
    pointer_state: &mut PointerActionState,
    ground_transform: &GlobalTransform,
    ground_half_extent: f32,
    enemy_candidates: I,
) -> PointerRayOutcome
where
    I: IntoIterator<Item = (Entity, Vec3, f32)>,
{
    if is_held && pointer_state.mode == LmbCaptureMode::EnemyClick {
        return PointerRayOutcome::Ignored;
    }

    if !is_held && let Some(enemy) = pick_nearest_enemy_hit(ray, enemy_candidates) {
        pointer_state.mode = LmbCaptureMode::EnemyClick;
        return PointerRayOutcome::SelectedEnemy(enemy);
    }

    let ground_origin = ground_transform.translation();
    let ground_normal = ground_transform.up().as_vec3();

    if let Some(world_pos) = ray_ground_intersection(ray, ground_origin, ground_normal) {
        let local_pos = ground_transform
            .affine()
            .inverse()
            .transform_point3(world_pos);
        if !is_within_ground_bounds(local_pos, ground_half_extent) {
            debug!("Ignored ground cursor sample outside the finite ground plane");
            return PointerRayOutcome::Ignored;
        }

        if !is_held {
            pointer_state.mode = LmbCaptureMode::GroundMove;
        }
        return PointerRayOutcome::MoveGround {
            world_position: world_pos,
            is_held,
        };
    }

    debug!("Ignored invalid or off-plane ground click ray");
    PointerRayOutcome::Ignored
}

/// Samples cursor raycasts, UI input capture, global Phase 4–6 shortcuts, and world actions.
#[derive(SystemParam)]
pub(crate) struct InputStateParams<'w> {
    bindings: Res<'w, ActionBindings>,
    nav_world: Res<'w, NavWorld>,
    campaign_catalog: Res<'w, GameCampaignCatalog>,
    cursor_aim: ResMut<'w, CursorWorldAim>,
    pointer_state: ResMut<'w, PointerActionState>,
    panel_state: ResMut<'w, InventoryPanelState>,
    progression_panel: ResMut<'w, ProgressionPanelState>,
    ui_capture: Res<'w, UiInputCapture>,
}

pub(crate) fn handle_ground_click(
    buttons: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut state: InputStateParams,
    queries: InputPickQueries,
    mut writers: InputWriters,
) {
    // Allow UI toggle and Save/Load shortcuts regardless of whether panels are open.
    if keys.just_pressed(state.bindings.toggle_inventory_key) {
        state.panel_state.is_open = !state.panel_state.is_open;
        if state.panel_state.is_open {
            state.progression_panel.is_open = false;
            state.progression_panel.confirm_respec = false;
        }
    }
    if keys.just_pressed(state.bindings.toggle_progression_key) {
        state.progression_panel.is_open = !state.progression_panel.is_open;
        if state.progression_panel.is_open {
            state.panel_state.is_open = false;
        } else {
            state.progression_panel.confirm_respec = false;
        }
    }
    if keys.just_pressed(state.bindings.save_key) {
        writers.save_requests.write(SaveLoadRequest::Save);
    }
    if keys.just_pressed(state.bindings.load_key) {
        writers.save_requests.write(SaveLoadRequest::Load);
    }

    // UI panels remain available for diagnostics, but invalid authored campaign content
    // disables all world movement, targeting, skills, pickup, interaction, and respawn input.
    if !state.campaign_catalog.is_valid() {
        state.pointer_state.mode = LmbCaptureMode::Idle;
        state.cursor_aim.world_position = None;
        return;
    }

    if let Ok(player_health) = queries.player_query.single()
        && player_health.health.is_dead()
    {
        if keys.just_pressed(state.bindings.respawn_key) {
            writers.respawn_requests.write(RespawnAtCheckpointRequest);
        }
        state.pointer_state.mode = LmbCaptureMode::Idle;
        state.cursor_aim.world_position = None;
        return;
    }

    if state
        .ui_capture
        .blocks_world_input(state.panel_state.is_open || state.progression_panel.is_open)
    {
        if classify_move_button(&buttons).is_none() {
            state.pointer_state.mode = LmbCaptureMode::Idle;
        }
        return;
    }

    let ground_half_extent = state.nav_world.half_extent();
    let maybe_ray = if let (Ok(window), Ok((camera, camera_transform)), Ok(ground_transform)) = (
        queries.window_query.single(),
        queries.camera_query.single(),
        queries.ground_query.single(),
    ) && let Some(cursor_pos) = window.cursor_position()
        && let Ok(ray) = camera.viewport_to_world(camera_transform, cursor_pos)
    {
        let ground_origin = ground_transform.translation();
        let ground_normal = ground_transform.up().as_vec3();
        let bounded_hit =
            ray_ground_intersection(ray, ground_origin, ground_normal).filter(|hit| {
                let local_pos = ground_transform.affine().inverse().transform_point3(*hit);
                is_within_ground_bounds(local_pos, ground_half_extent)
            });
        state.cursor_aim.world_position = bounded_hit;
        Some((ray, ground_transform))
    } else {
        None
    };

    if let Some(is_held) = classify_move_button(&buttons) {
        if !matches!(
            (is_held, state.pointer_state.mode),
            (
                true,
                LmbCaptureMode::EnemyClick | LmbCaptureMode::WorldPickupClick
            )
        ) && let Some((ray, ground_transform)) = maybe_ray
        {
            let enemy_hit = if !is_held {
                let candidates = queries
                    .enemy_query
                    .iter()
                    .filter(|(_, _, _, health)| health.health.is_alive())
                    .map(|(entity, global_tf, proxy, _)| {
                        (
                            entity,
                            global_tf.translation() + proxy.local_offset,
                            proxy.radius,
                        )
                    });
                pick_nearest_proxy_with_distance(ray, candidates)
            } else {
                None
            };

            let pickup_hit = if !is_held {
                let pickup_candidates =
                    queries
                        .pickup_query
                        .iter()
                        .map(|(entity, global_tf, proxy)| {
                            (
                                entity,
                                global_tf.translation() + proxy.local_offset,
                                proxy.radius,
                            )
                        });
                pick_nearest_proxy_with_distance(ray, pickup_candidates)
            } else {
                None
            };

            match (enemy_hit, pickup_hit) {
                (Some((enemy, enemy_t)), Some((pickup, pickup_t))) if pickup_t + 1e-4 < enemy_t => {
                    let _ = enemy;
                    state.pointer_state.mode = LmbCaptureMode::WorldPickupClick;
                    writers.pickup_requests.write(PickupInteractRequest {
                        target: Some(pickup),
                        approach_if_far: true,
                    });
                }
                (None, Some((pickup, _))) => {
                    state.pointer_state.mode = LmbCaptureMode::WorldPickupClick;
                    writers.pickup_requests.write(PickupInteractRequest {
                        target: Some(pickup),
                        approach_if_far: true,
                    });
                }
                _ => {
                    let candidates = queries
                        .enemy_query
                        .iter()
                        .filter(|(_, _, _, health)| health.health.is_alive())
                        .map(|(entity, global_tf, proxy, _)| {
                            (
                                entity,
                                global_tf.translation() + proxy.local_offset,
                                proxy.radius,
                            )
                        });

                    match evaluate_pointer_ray_bounded(
                        ray,
                        is_held,
                        &mut state.pointer_state,
                        ground_transform,
                        ground_half_extent,
                        candidates,
                    ) {
                        PointerRayOutcome::SelectedEnemy(enemy) => {
                            writers.enemy_requests.write(EnemySelectRequest { enemy });
                        }
                        PointerRayOutcome::MoveGround {
                            world_position,
                            is_held,
                        } => {
                            if !is_held {
                                info!(
                                    "Ground clicked at ({:.2}, {:.2}, {:.2})",
                                    world_position.x, world_position.y, world_position.z
                                );
                                writers
                                    .click_messages
                                    .write(GroundClickMessage { world_position });
                            }
                            writers.move_requests.write(GroundMoveRequest {
                                world_position,
                                is_held,
                            });
                        }
                        PointerRayOutcome::Ignored => {}
                    }
                }
            }
        }
    } else {
        state.pointer_state.mode = LmbCaptureMode::Idle;
    }

    if keys.just_pressed(state.bindings.pickup_key) {
        writers.pickup_requests.write(PickupInteractRequest {
            target: None,
            approach_if_far: false,
        });
    }
    if keys.just_pressed(state.bindings.interact_key) {
        writers.zone_interact_requests.write(ZoneInteractRequest);
    }

    let aim_planar = state.cursor_aim.planar();
    if buttons.just_pressed(state.bindings.basic_strike_mouse)
        || keys.just_pressed(state.bindings.basic_strike_key)
    {
        writers.action_requests.write(PlayerActionRequest {
            skill_id: basic_strike_id(),
            cursor_world_aim: aim_planar,
        });
    }
    if keys.just_pressed(state.bindings.heavy_strike_key) {
        writers.action_requests.write(PlayerActionRequest {
            skill_id: heavy_strike_id(),
            cursor_world_aim: aim_planar,
        });
    }
    if keys.just_pressed(state.bindings.area_burst_key) {
        writers.action_requests.write(PlayerActionRequest {
            skill_id: area_burst_id(),
            cursor_world_aim: aim_planar,
        });
    }
    if keys.just_pressed(state.bindings.evade_key) {
        writers.action_requests.write(PlayerActionRequest {
            skill_id: evade_id(),
            cursor_world_aim: aim_planar,
        });
    }
}

fn update_click_marker(
    selection: Res<GroundSelection>,
    mut marker_query: Query<(&mut Transform, &mut Visibility), With<ClickMarker>>,
) {
    if !selection.is_changed() {
        return;
    }

    let Ok((mut transform, mut visibility)) = marker_query.single_mut() else {
        return;
    };

    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        transform.translation = Vec3::new(pos.x, pos.y + 0.22, pos.z);
        *visibility = Visibility::Visible;
    } else {
        *visibility = Visibility::Hidden;
    }
}

fn draw_click_gizmo(selection: Res<GroundSelection>, mut gizmos: Gizmos) {
    if let Some(pos) = selection.last_world_position
        && pos.is_finite()
    {
        let isometry = Isometry3d::new(
            pos + Vec3::Y * 0.04,
            Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
        );
        gizmos.circle(isometry, 0.75, Color::srgb(0.96, 0.62, 0.04));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn action_bindings_and_cursor_aim_preserve_expected_defaults() {
        let bindings = ActionBindings::default();
        assert_eq!(bindings.basic_strike_mouse, MouseButton::Right);
        assert_eq!(bindings.basic_strike_key, KeyCode::Digit1);
        assert_eq!(bindings.heavy_strike_key, KeyCode::KeyQ);
        assert_eq!(bindings.area_burst_key, KeyCode::KeyW);
        assert_eq!(bindings.evade_key, KeyCode::Space);
        assert_eq!(bindings.interact_key, KeyCode::KeyE);
        assert_eq!(bindings.respawn_key, KeyCode::KeyR);

        let empty_aim = CursorWorldAim::default();
        assert!(empty_aim.planar().is_none());

        let nan_aim = CursorWorldAim {
            world_position: Some(Vec3::NAN),
        };
        assert!(nan_aim.planar().is_none());

        let valid_aim = CursorWorldAim {
            world_position: Some(Vec3::new(2.5, 0.0, -4.0)),
        };
        assert_eq!(valid_aim.planar(), Some(PlanarPoint::new(2.5, -4.0)));
    }

    #[test]
    fn move_button_classification_tracks_press_hold_and_release() {
        let mut buttons = ButtonInput::<MouseButton>::default();
        assert_eq!(classify_move_button(&buttons), None);

        buttons.press(MouseButton::Left);
        assert_eq!(classify_move_button(&buttons), Some(false));

        buttons.clear_just_pressed(MouseButton::Left);
        assert_eq!(classify_move_button(&buttons), Some(true));

        buttons.release(MouseButton::Left);
        assert_eq!(classify_move_button(&buttons), None);
    }

    #[test]
    fn ground_bounds_accept_edges_and_reject_outside_or_invalid_points() {
        assert!(is_within_ground_bounds(Vec3::new(32.0, 0.0, -32.0), 32.0));
        assert!(is_within_ground_bounds(Vec3::ZERO, 32.0));
        assert!(!is_within_ground_bounds(Vec3::new(32.001, 0.0, 0.0), 32.0));
        assert!(!is_within_ground_bounds(Vec3::new(0.0, 0.0, -32.001), 32.0));
        assert!(!is_within_ground_bounds(Vec3::NAN, 32.0));
        assert!(!is_within_ground_bounds(Vec3::ZERO, f32::INFINITY));
    }

    #[test]
    fn ray_intersects_ground_plane_at_expected_coordinate() {
        let Ok(dir) = Dir3::from_xyz(0.5, -1.0, -0.25) else {
            panic!("expected valid ray direction");
        };
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), dir);
        let hit = ray_ground_intersection(ray, Vec3::ZERO, Vec3::Y);
        assert!(hit.is_some());
        if let Some(pt) = hit {
            assert!(pt.is_finite());
            assert!((pt.x - 5.0).abs() < 1e-4);
            assert!(pt.y.abs() < 1e-4);
            assert!((pt.z + 2.5).abs() < 1e-4);
        }
    }

    #[test]
    fn parallel_and_near_parallel_rays_return_none() {
        let parallel = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), Dir3::X);
        assert!(ray_ground_intersection(parallel, Vec3::ZERO, Vec3::Y).is_none());

        let Ok(grazing_dir) = Dir3::from_xyz(1.0, -1e-6, 0.0) else {
            panic!("expected valid grazing direction");
        };
        let grazing = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), grazing_dir);
        assert!(ray_ground_intersection(grazing, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn intersection_behind_ray_origin_returns_none() {
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), Dir3::Y);
        assert!(ray_ground_intersection(ray, Vec3::ZERO, Vec3::Y).is_none());
    }

    #[test]
    fn invalid_non_finite_and_zero_normal_inputs_return_none() {
        let nan_ray = Ray3d::new(Vec3::NAN, Dir3::NEG_Y);
        assert!(ray_ground_intersection(nan_ray, Vec3::ZERO, Vec3::Y).is_none());

        let valid_ray = Ray3d::new(Vec3::new(0.0, 5.0, 0.0), Dir3::NEG_Y);
        assert!(ray_ground_intersection(valid_ray, Vec3::ZERO, Vec3::ZERO).is_none());
        assert!(ray_ground_intersection(valid_ray, Vec3::INFINITY, Vec3::Y).is_none());
    }

    #[test]
    fn pick_nearest_enemy_hit_chooses_closest_and_breaks_ties_deterministically() {
        let e_far = Entity::from_bits(10);
        let e_near = Entity::from_bits(20);
        let e_tie_low = Entity::from_bits(3);
        let e_tie_high = Entity::from_bits(99);
        let ray = Ray3d::new(Vec3::new(0.0, 10.0, 0.0), Dir3::NEG_Y);

        let picked = pick_nearest_enemy_hit(
            ray,
            [
                (e_far, Vec3::new(0.0, 1.0, 0.0), 0.7),
                (e_near, Vec3::new(0.0, 4.0, 0.0), 0.7),
            ],
        );
        assert_eq!(picked, Some(e_near));

        let tied = pick_nearest_enemy_hit(
            ray,
            [
                (e_tie_high, Vec3::new(0.0, 2.0, 0.0), 0.7),
                (e_tie_low, Vec3::new(0.0, 2.0, 0.0), 0.7),
            ],
        );
        assert_eq!(tied, Some(e_tie_low));
    }
}
