//! Shared combat catalog, targeting selection, telegraph/skill visuals, and event-driven feedback sync.

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;
use std::path::Path;

use arpg_content::{load_content_directory, validate_bundle};
use arpg_domain::combat::{
    ATTACK_CUE_DURATION_SECS, DEATH_PRESENTATION_DURATION_SECS, EnemyCombatConfig,
    HIT_FLASH_DURATION_SECS, Health, sanitize_combat_dt,
};
use arpg_domain::ids::{EnemyArchetypeId, SkillId};
use arpg_domain::navigation::PlanarPoint;
use arpg_domain::skills::SkillCatalog;
use arpg_domain::targeting::AreaShape;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::plugins::GameplaySet;
use crate::states::AppState;

/// Fixed isometric camera yaw in radians used to orient floating world-space health bars.
const HEALTH_BAR_CAMERA_YAW_RAD: f32 = 45.0 * std::f32::consts::PI / 180.0;

/// Maximum width in metres of a full world-space combatant health bar fill.
const HEALTH_BAR_WIDTH: f32 = 0.96;

/// Provisional duration in seconds for the ground-targeted Area Burst ring cue.
const AREA_BURST_CUE_DURATION_SECS: f32 = 0.24;

/// Provisional duration in seconds for the Defensive Evade trail cue.
const EVADE_CUE_DURATION_SECS: f32 = 0.24;

/// Parses a compile-time static [`SkillId`] literal cleanly without `unwrap()`/`expect()`.
#[must_use]
pub fn static_skill_id(raw: &str) -> SkillId {
    match SkillId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in skill ID '{raw}': {err}"),
    }
}

/// Parses a compile-time static [`EnemyArchetypeId`] literal cleanly without `unwrap()`/`expect()`.
#[must_use]
pub fn static_enemy_id(raw: &str) -> EnemyArchetypeId {
    match EnemyArchetypeId::parse(raw) {
        Ok(id) => id,
        Err(err) => panic!("invalid built-in enemy ID '{raw}': {err}"),
    }
}

/// Stable skill ID for **Basic Strike** (`skill.basic_strike`).
#[must_use]
pub fn basic_strike_id() -> SkillId {
    static_skill_id("skill.basic_strike")
}

/// Stable skill ID for **Heavy Strike** (`skill.heavy_strike`).
#[must_use]
pub fn heavy_strike_id() -> SkillId {
    static_skill_id("skill.heavy_strike")
}

/// Stable skill ID for **Area Burst** (`skill.area_burst`).
#[must_use]
pub fn area_burst_id() -> SkillId {
    static_skill_id("skill.area_burst")
}

/// Stable skill ID for **Defensive Evade** (`skill.evade`).
#[must_use]
pub fn evade_id() -> SkillId {
    static_skill_id("skill.evade")
}

/// Stable archetype ID for **Ashen Stalker** (`enemy.ashen_stalker`).
#[must_use]
pub fn ashen_stalker_id() -> EnemyArchetypeId {
    static_enemy_id("enemy.ashen_stalker")
}

/// Stable archetype ID for **Ashen Mauler** (`enemy.ashen_mauler`).
#[must_use]
pub fn ashen_mauler_id() -> EnemyArchetypeId {
    static_enemy_id("enemy.ashen_mauler")
}

/// Authoritative runtime catalog of validated Phase 3 skills and enemy archetypes.
///
/// Loads and validates `assets/data` RON definitions when available, falling back
/// cleanly to validated domain defaults if launched from another working directory.
#[derive(Resource, Debug, Clone)]
pub struct GameCombatCatalog {
    /// Validated player skill and Evade definitions.
    pub skills: SkillCatalog,
    /// Validated enemy combat and telegraph archetype configurations.
    pub enemies: BTreeMap<EnemyArchetypeId, EnemyCombatConfig>,
}

impl Default for GameCombatCatalog {
    fn default() -> Self {
        Self::load_or_default()
    }
}

impl GameCombatCatalog {
    /// Constructs the validated pure-domain baseline catalog for Phase 3.
    #[must_use]
    pub fn phase3_default() -> Self {
        let mut enemies = BTreeMap::new();
        let stalker = EnemyCombatConfig::ashen_stalker();
        let mauler = EnemyCombatConfig::ashen_mauler();
        enemies.insert(stalker.archetype_id.clone(), stalker);
        enemies.insert(mauler.archetype_id.clone(), mauler);
        Self {
            skills: SkillCatalog::phase3_default(),
            enemies,
        }
    }

    /// Attempts to load and validate skill and enemy RON definitions from `root`.
    pub fn load_from_directory(root: &Path) -> Result<Self, String> {
        let bundle = load_content_directory(root).map_err(|err| err.to_string())?;
        let issues = validate_bundle(&bundle);
        if !issues.is_empty() {
            let summary = issues
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("content validation issues: {summary}"));
        }

        let skill_defs: Vec<_> = bundle.skills.iter().map(|r| r.data.to_domain()).collect();
        let skills = if skill_defs.is_empty() {
            SkillCatalog::phase3_default()
        } else {
            SkillCatalog::from_definitions(skill_defs).map_err(|err| err.to_string())?
        };

        let mut enemies = BTreeMap::new();
        for record in &bundle.enemies {
            let cfg = record.data.to_domain();
            cfg.validate().map_err(|err| err.to_string())?;
            enemies.insert(cfg.archetype_id.clone(), cfg);
        }
        if enemies.is_empty() {
            let stalker = EnemyCombatConfig::ashen_stalker();
            let mauler = EnemyCombatConfig::ashen_mauler();
            enemies.insert(stalker.archetype_id.clone(), stalker);
            enemies.insert(mauler.archetype_id.clone(), mauler);
        }

        Ok(Self { skills, enemies })
    }

    /// Loads validated RON definitions from `assets/data` (or manifest fallback), logging
    /// diagnostics and falling back to [`Self::phase3_default`] only if unavailable.
    #[must_use]
    pub fn load_or_default() -> Self {
        let candidates = [
            Path::new("assets/data"),
            Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/data")),
        ];
        for candidate in candidates {
            if candidate.is_dir() {
                match Self::load_from_directory(candidate) {
                    Ok(catalog) => return catalog,
                    Err(err) => {
                        error!(
                            "Failed loading combat catalog from '{}': {err}; falling back to built-in Phase 3 defaults",
                            candidate.display()
                        );
                        return Self::phase3_default();
                    }
                }
            }
        }
        Self::phase3_default()
    }
}

/// Marker component identifying hostile combatant entities.
#[derive(Component, Debug)]
pub struct Enemy;

/// Marker inserted on a combatant the moment its health reaches zero.
#[derive(Component, Debug)]
pub struct CombatantDead;

/// Validated combat health component backed by [`Health`].
#[derive(Component, Debug, Clone, Copy)]
pub struct CombatantHealth {
    /// Pure-domain bounded health state.
    pub health: Health,
}

/// Spherical world-space click proxy centered relative to a targetable enemy's root transform.
#[derive(Component, Debug, Clone, Copy)]
pub struct TargetableProxy {
    /// Local offset from entity ground origin to hit sphere center.
    pub local_offset: Vec3,
    /// Radius of the pickable upper-body sphere in metres.
    pub radius: f32,
}

/// Tracks navigation goal throttling across frames for target-aware approach.
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct ApproachTracker {
    /// Last planned planar position of the approached target.
    pub last_goal: Option<PlanarPoint>,
}

/// Resource storing the player's currently selected enemy target, if any.
///
/// In Phase 3, selecting an enemy only displays inspection/selection state;
/// it never triggers automatic movement or auto-attacks.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct CombatTargetSelection {
    /// Active selected living enemy entity, or `None`.
    pub selected_enemy: Option<Entity>,
}

/// Request message emitted when a left-click selects a living enemy proxy.
#[derive(Message, Debug, Clone, Copy)]
pub struct EnemySelectRequest {
    /// Selected enemy entity hit by the cursor ray.
    pub enemy: Entity,
}

/// One-shot message emitted when discrete skill or enemy damage is applied to a combatant.
#[derive(Message, Debug, Clone, Copy)]
pub struct CombatDamageMessage {
    /// Defending combatant that received damage.
    pub target: Entity,
    /// Attacking combatant that resolved the strike.
    pub attacker: Entity,
    /// Positive damage amount applied to health.
    pub amount: f32,
    /// `true` exclusively on the hit that caused alive-to-dead transition.
    pub became_dead: bool,
}

/// One-shot message emitted at the moment a melee strike window resolves.
#[derive(Message, Debug, Clone, Copy)]
pub struct AttackCueMessage {
    /// Combatant performing the melee strike cue.
    pub attacker: Entity,
}

/// One-shot message emitted when a Phase 3 skill or Evade enters its active window.
#[derive(Message, Debug, Clone)]
pub struct SkillEffectMessage {
    /// Entity executing the skill or Evade.
    pub actor: Entity,
    /// Skill identifier that activated.
    pub skill_id: SkillId,
    /// World-space planar origin of the effect.
    pub origin: PlanarPoint,
    /// World-space planar target/end point of the effect.
    pub target_point: PlanarPoint,
    /// Committed facing yaw in radians.
    pub facing_yaw: f32,
    /// Spatial shape associated with the skill.
    pub shape: AreaShape,
    /// `true` for movement-producing Evade activations.
    pub is_evade: bool,
}

/// One-shot message emitted when a combatant dies and enters death presentation.
#[derive(Message, Debug, Clone, Copy)]
pub struct CombatDeathMessage {
    /// Combatant entity that died.
    pub entity: Entity,
    /// Whether the entity should despawn when the death presentation completes.
    pub despawn_on_finish: bool,
}

/// Event-driven hit-flash timer state (usable in both headless and graphical apps).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct HitFlashState {
    /// `true` while hit-flash feedback is actively displayed.
    pub active: bool,
    /// Remaining flash duration in seconds.
    pub remaining: f32,
}

/// Event-driven melee strike-cue timer state (usable in both headless and graphical apps).
#[derive(Component, Debug, Clone, Copy)]
pub struct AttackCueState {
    /// `true` while the melee strike arc cue is visible.
    pub active: bool,
    /// Remaining cue duration in seconds.
    pub remaining: f32,
    /// Visual scale multiplier applied to the strike cue mesh (`Heavy Strike` scales larger).
    pub cue_scale: Vec3,
}

impl Default for AttackCueState {
    fn default() -> Self {
        Self {
            active: false,
            remaining: 0.0,
            cue_scale: Vec3::ONE,
        }
    }
}

/// Event-driven enemy telegraph display state synchronized from `EnemyCombatRuntime`.
#[derive(Component, Debug, Clone, Copy)]
pub struct EnemyTelegraphState {
    /// `true` exclusively while the enemy is in `EnemyAiState::Telegraphing`.
    pub active: bool,
    /// Remaining telegraph duration in seconds.
    pub remaining: f32,
    /// Total telegraph wind-up duration in seconds.
    pub total: f32,
    /// Locked non-homing origin where the telegraph was committed.
    pub origin: PlanarPoint,
    /// Locked non-homing yaw where the telegraph was committed.
    pub yaw: f32,
    /// Locked spatial geometry for the committed attack.
    pub shape: AreaShape,
}

impl Default for EnemyTelegraphState {
    fn default() -> Self {
        Self {
            active: false,
            remaining: 0.0,
            total: 0.55,
            origin: PlanarPoint::new(0.0, 0.0),
            yaw: 0.0,
            shape: AreaShape::Circle { radius: 1.0 },
        }
    }
}

/// Resource tracking the active world-space visual ring for `skill.area_burst`.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct AreaBurstCueState {
    /// `true` while the Area Burst ground circle visual is visible.
    pub active: bool,
    /// Remaining visual duration in seconds.
    pub remaining: f32,
    /// Ground-plane center coordinate of the resolved Area Burst.
    pub center: Vec3,
    /// Radius of the resolved AoE burst in metres.
    pub radius: f32,
}

/// Marker component for the world-space Area Burst visual cylinder entity.
#[derive(Component, Debug)]
pub struct AreaBurstCueMarker;

/// Resource tracking the active world-space dash/trail feedback cue for Defensive Evade.
#[derive(Resource, Debug, Default, Clone, Copy, PartialEq)]
pub struct EvadeCueState {
    /// `true` while the Evade dash trail visual is visible.
    pub active: bool,
    /// Remaining visual duration in seconds.
    pub remaining: f32,
    /// World-space planar start point of the Evade step.
    pub origin: Vec3,
    /// World-space planar end point of the Evade step.
    pub end: Vec3,
    /// Committed Evade facing yaw in radians.
    pub facing_yaw: f32,
}

/// Marker component for the world-space Defensive Evade dash trail entity.
#[derive(Component, Debug)]
pub struct EvadeTrailMarker;

/// Phase-driven player wind-up anticipation feedback state (usable in both headless and graphical apps).
#[derive(Component, Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ActionAnticipationState {
    /// `true` while the player is winding up an active non-Evade skill.
    pub active: bool,
    /// `true` when the active wind-up is the heavier committed strike (`skill.heavy_strike`).
    pub is_heavy: bool,
}

/// Marker on the player's child wind-up anticipation ring entity.
#[derive(Component, Debug)]
pub struct PlayerAnticipationVisual;

/// Event-driven death presentation timer state (usable in both headless and graphical apps).
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct DeathPresentationState {
    /// `true` while death presentation animation/tint is playing.
    pub active: bool,
    /// `true` once the death presentation has completed.
    pub completed: bool,
    /// Remaining death presentation duration in seconds.
    pub remaining: f32,
    /// `true` for enemies (despawn after presentation), `false` for player (stays fallen in scene).
    pub despawn_on_finish: bool,
}

/// Links a combatant root entity to its spawned visual child entities and materials.
#[derive(Component, Debug, Clone)]
pub struct CombatantVisualLinks {
    /// Main torso mesh entity swapped on hit flash and fallen on death.
    pub body_entity: Entity,
    /// Floating health bar anchor container entity.
    pub bar_anchor_entity: Entity,
    /// Scaling fill bar entity inside the health bar.
    pub bar_fill_entity: Entity,
    /// Melee strike cue mesh entity shown briefly when an attack resolves.
    pub attack_cue_entity: Entity,
    /// Optional ground selection ring shown under the currently targeted enemy.
    pub target_ring_entity: Option<Entity>,
    /// Optional ground telegraph footprint shown while an enemy is `Telegraphing`.
    pub telegraph_entity: Option<Entity>,
    /// Optional ground anticipation ring shown while the player is winding up a skill.
    pub anticipation_entity: Option<Entity>,
    /// Resting material handle for the combatant body.
    pub base_material: Handle<StandardMaterial>,
    /// Bright hit-flash material handle shown briefly after taking damage.
    pub flash_material: Handle<StandardMaterial>,
    /// Muted dead material handle shown during death presentation.
    pub dead_material: Handle<StandardMaterial>,
    /// Resting local Y height of the torso mesh center.
    pub body_rest_y: f32,
}

/// Marker on a combatant's child torso mesh entity.
#[derive(Component, Debug)]
pub struct CombatantBodyVisual;

/// Marker on a combatant's child health bar billboard anchor entity.
#[derive(Component, Debug)]
pub struct CombatantHealthBarAnchor;

/// Marker on a combatant's child health bar fill cuboid entity.
#[derive(Component, Debug)]
pub struct CombatantHealthBarFill;

/// Marker on a combatant's child melee strike cue cuboid entity.
#[derive(Component, Debug)]
pub struct CombatantAttackCueVisual;

/// Marker on an enemy's child target-selection ring entity.
#[derive(Component, Debug)]
pub struct EnemyTargetRingVisual;

/// Marker on an enemy's child committed-telegraph footprint entity.
#[derive(Component, Debug)]
pub struct EnemyTelegraphVisual;

/// Configuration for building a lightweight placeholder visual rig on a combatant.
#[derive(Debug, Clone, Copy)]
pub struct CombatantVisualSpec {
    /// Capsule cylinder radius in metres.
    pub body_radius: f32,
    /// Capsule cylinder length in metres.
    pub body_height: f32,
    /// Torso resting RGB base color.
    pub body_color: Color,
    /// Visor/crest accent RGB color indicating `-Z` forward direction.
    pub visor_color: Color,
    /// Health bar fill color.
    pub health_bar_color: Color,
    /// Strike cue emissive color.
    pub attack_cue_color: Color,
    /// Local Y height for floating health bar above ground origin.
    pub health_bar_y: f32,
    /// Whether to spawn a target-selection ring at ground level (for enemies).
    pub include_target_ring: bool,
    /// Whether to spawn a ground telegraph indicator child mesh (for enemies).
    pub include_telegraph_visual: bool,
    /// Whether to spawn a ground wind-up anticipation ring child mesh (for player).
    pub include_anticipation_visual: bool,
}

/// Spawns lightweight child meshes, floating health bar, attack cue, selection ring,
/// and enemy telegraph footprint attached to `owner` via `ChildOf`.
#[must_use]
pub fn spawn_combatant_visuals(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    owner: Entity,
    spec: CombatantVisualSpec,
) -> CombatantVisualLinks {
    let base_material = materials.add(StandardMaterial {
        base_color: spec.body_color,
        metallic: 0.35,
        perceptual_roughness: 0.55,
        ..default()
    });
    let flash_material = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.92, 0.80),
        emissive: LinearRgba::rgb(2.2, 1.4, 0.9),
        perceptual_roughness: 0.2,
        ..default()
    });
    let dead_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.16, 0.17),
        perceptual_roughness: 0.9,
        ..default()
    });
    let visor_material = materials.add(StandardMaterial {
        base_color: spec.visor_color,
        emissive: LinearRgba::from(spec.visor_color) * 0.65,
        perceptual_roughness: 0.3,
        ..default()
    });
    let bar_bg_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.10),
        unlit: true,
        ..default()
    });
    let bar_fill_material = materials.add(StandardMaterial {
        base_color: spec.health_bar_color,
        unlit: true,
        ..default()
    });
    let cue_material = materials.add(StandardMaterial {
        base_color: spec.attack_cue_color,
        emissive: LinearRgba::from(spec.attack_cue_color) * 1.6,
        unlit: true,
        ..default()
    });

    let body_rest_y = spec.body_radius + spec.body_height * 0.5;
    let body_entity = commands
        .spawn((
            CombatantBodyVisual,
            Mesh3d(meshes.add(Capsule3d::new(spec.body_radius, spec.body_height))),
            MeshMaterial3d(base_material.clone()),
            Transform::from_xyz(0.0, body_rest_y, 0.0),
            ChildOf(owner),
        ))
        .id();

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.24, 0.16, 0.30))),
        MeshMaterial3d(visor_material),
        Transform::from_xyz(
            0.0,
            body_rest_y + spec.body_height * 0.48,
            -spec.body_radius + 0.03,
        ),
        ChildOf(body_entity),
    ));

    let bar_anchor_entity = commands
        .spawn((
            CombatantHealthBarAnchor,
            Transform::from_xyz(0.0, spec.health_bar_y, 0.0)
                .with_rotation(Quat::from_rotation_y(HEALTH_BAR_CAMERA_YAW_RAD)),
            Visibility::Visible,
            ChildOf(owner),
        ))
        .id();

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(HEALTH_BAR_WIDTH + 0.06, 0.11, 0.06))),
        MeshMaterial3d(bar_bg_material),
        Transform::from_xyz(0.0, 0.0, -0.01),
        ChildOf(bar_anchor_entity),
    ));

    let bar_fill_entity = commands
        .spawn((
            CombatantHealthBarFill,
            Mesh3d(meshes.add(Cuboid::new(HEALTH_BAR_WIDTH, 0.07, 0.07))),
            MeshMaterial3d(bar_fill_material),
            Transform::from_xyz(0.0, 0.0, 0.01),
            Visibility::Visible,
            ChildOf(bar_anchor_entity),
        ))
        .id();

    let attack_cue_entity = commands
        .spawn((
            CombatantAttackCueVisual,
            Mesh3d(meshes.add(Cuboid::new(1.05, 0.12, 0.45))),
            MeshMaterial3d(cue_material),
            Transform::from_xyz(0.0, body_rest_y + 0.15, -(spec.body_radius + 0.55)),
            Visibility::Hidden,
            ChildOf(owner),
        ))
        .id();

    let target_ring_entity = if spec.include_target_ring {
        let ring_material = materials.add(StandardMaterial {
            base_color: Color::srgb(0.95, 0.25, 0.18),
            emissive: LinearRgba::rgb(1.4, 0.22, 0.12),
            unlit: true,
            ..default()
        });
        Some(
            commands
                .spawn((
                    EnemyTargetRingVisual,
                    Mesh3d(meshes.add(Cylinder::new(spec.body_radius + 0.35, 0.04))),
                    MeshMaterial3d(ring_material),
                    Transform::from_xyz(0.0, 0.025, 0.0),
                    Visibility::Hidden,
                    ChildOf(owner),
                ))
                .id(),
        )
    } else {
        None
    };

    let telegraph_entity = if spec.include_telegraph_visual {
        let telegraph_material = materials.add(StandardMaterial {
            base_color: Color::srgba(0.98, 0.28, 0.08, 0.72),
            emissive: LinearRgba::rgb(1.8, 0.35, 0.08),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        Some(
            commands
                .spawn((
                    EnemyTelegraphVisual,
                    Mesh3d(meshes.add(Cuboid::new(1.0, 0.03, 1.0))),
                    MeshMaterial3d(telegraph_material),
                    Transform::from_xyz(0.0, 0.03, -1.0),
                    Visibility::Hidden,
                    ChildOf(owner),
                ))
                .id(),
        )
    } else {
        None
    };

    let anticipation_entity = if spec.include_anticipation_visual {
        let anticipation_material = materials.add(StandardMaterial {
            base_color: Color::srgba(0.98, 0.74, 0.22, 0.72),
            emissive: LinearRgba::rgb(1.7, 1.05, 0.22),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        Some(
            commands
                .spawn((
                    PlayerAnticipationVisual,
                    Mesh3d(meshes.add(Cylinder::new(spec.body_radius + 0.42, 0.04))),
                    MeshMaterial3d(anticipation_material),
                    Transform::from_xyz(0.0, 0.035, 0.0),
                    Visibility::Hidden,
                    ChildOf(owner),
                ))
                .id(),
        )
    } else {
        None
    };

    CombatantVisualLinks {
        body_entity,
        bar_anchor_entity,
        bar_fill_entity,
        attack_cue_entity,
        target_ring_entity,
        telegraph_entity,
        anticipation_entity,
        base_material,
        flash_material,
        dead_material,
        body_rest_y,
    }
}

/// Registers shared combat catalog, selection state, messages, and VisualSync systems.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<GameCombatCatalog>()
            .init_resource::<CombatTargetSelection>()
            .init_resource::<AreaBurstCueState>()
            .init_resource::<EvadeCueState>()
            .add_message::<EnemySelectRequest>()
            .add_message::<CombatDamageMessage>()
            .add_message::<AttackCueMessage>()
            .add_message::<SkillEffectMessage>()
            .add_message::<CombatDeathMessage>()
            .add_systems(
                OnEnter(AppState::InWorld),
                (spawn_area_burst_cue_marker, spawn_evade_trail_marker),
            )
            .add_systems(
                Update,
                (
                    process_combat_feedback_events,
                    tick_combat_feedback_timers,
                    sync_combatant_body_visuals,
                    sync_health_bars_and_cues,
                    sync_player_anticipation,
                    sync_enemy_telegraphs_and_area_burst,
                )
                    .chain()
                    .in_set(GameplaySet::VisualSync),
            );
    }
}

fn spawn_area_burst_cue_marker(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.98, 0.56, 0.14, 0.72),
            emissive: LinearRgba::rgb(2.0, 0.85, 0.18),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        commands.spawn((
            AreaBurstCueMarker,
            Mesh3d(meshes.add(Cylinder::new(1.0, 0.06))),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, 0.04, 0.0),
            Visibility::Hidden,
        ));
    } else {
        commands.spawn((
            AreaBurstCueMarker,
            Transform::from_xyz(0.0, 0.04, 0.0),
            GlobalTransform::default(),
            Visibility::Hidden,
        ));
    }
}

fn spawn_evade_trail_marker(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    if let (Some(mut meshes), Some(mut materials)) = (meshes, materials) {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.32, 0.84, 0.98, 0.72),
            emissive: LinearRgba::rgb(0.45, 1.35, 1.9),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        });
        commands.spawn((
            EvadeTrailMarker,
            Mesh3d(meshes.add(Cuboid::new(1.0, 0.04, 1.0))),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, 0.035, 0.0),
            Visibility::Hidden,
        ));
    } else {
        commands.spawn((
            EvadeTrailMarker,
            Transform::from_xyz(0.0, 0.035, 0.0),
            GlobalTransform::default(),
            Visibility::Hidden,
        ));
    }
}

#[derive(SystemParam)]
struct CombatFeedbackEvents<'w, 's> {
    damage_events: MessageReader<'w, 's, CombatDamageMessage>,
    attack_cues: MessageReader<'w, 's, AttackCueMessage>,
    skill_effects: MessageReader<'w, 's, SkillEffectMessage>,
    death_events: MessageReader<'w, 's, CombatDeathMessage>,
}

fn process_combat_feedback_events(
    mut events: CombatFeedbackEvents,
    mut area_burst_cue: ResMut<AreaBurstCueState>,
    mut evade_cue: ResMut<EvadeCueState>,
    mut flash_query: Query<&mut HitFlashState>,
    mut cue_query: Query<&mut AttackCueState>,
    mut death_query: Query<&mut DeathPresentationState>,
) {
    for event in events.damage_events.read() {
        if let Ok(mut flash) = flash_query.get_mut(event.target) {
            flash.active = true;
            flash.remaining = HIT_FLASH_DURATION_SECS;
        }
    }

    let heavy_id = heavy_strike_id();
    let burst_id = area_burst_id();
    for event in events.skill_effects.read() {
        if event.is_evade {
            evade_cue.active = true;
            evade_cue.remaining = EVADE_CUE_DURATION_SECS;
            evade_cue.origin = Vec3::new(event.origin.x, 0.0, event.origin.z);
            evade_cue.end = Vec3::new(event.target_point.x, 0.0, event.target_point.z);
            evade_cue.facing_yaw = event.facing_yaw;
        } else if event.skill_id == burst_id
            && let AreaShape::Circle { radius } = event.shape
        {
            area_burst_cue.active = true;
            area_burst_cue.remaining = AREA_BURST_CUE_DURATION_SECS;
            area_burst_cue.center = Vec3::new(event.origin.x, 0.0, event.origin.z);
            area_burst_cue.radius = radius;
        } else if let Ok(mut cue) = cue_query.get_mut(event.actor) {
            cue.cue_scale = if event.skill_id == heavy_id {
                Vec3::new(1.45, 1.35, 1.55)
            } else {
                Vec3::ONE
            };
        }
    }

    for event in events.attack_cues.read() {
        if let Ok(mut cue) = cue_query.get_mut(event.attacker) {
            cue.active = true;
            cue.remaining = ATTACK_CUE_DURATION_SECS;
        }
    }

    for event in events.death_events.read() {
        if let Ok(mut death) = death_query.get_mut(event.entity)
            && !death.active
            && !death.completed
        {
            death.active = true;
            death.remaining = DEATH_PRESENTATION_DURATION_SECS;
            death.despawn_on_finish = event.despawn_on_finish;
        }
    }
}

fn tick_combat_feedback_timers(
    mut commands: Commands,
    time: Res<Time>,
    mut selection: ResMut<CombatTargetSelection>,
    mut area_burst_cue: ResMut<AreaBurstCueState>,
    mut evade_cue: ResMut<EvadeCueState>,
    mut combatant_query: Query<(
        Entity,
        &mut HitFlashState,
        &mut AttackCueState,
        &mut DeathPresentationState,
    )>,
) {
    let dt = sanitize_combat_dt(time.delta_secs());
    if dt <= 0.0 {
        return;
    }

    if area_burst_cue.active {
        area_burst_cue.remaining = (area_burst_cue.remaining - dt).max(0.0);
        if area_burst_cue.remaining <= 0.0 {
            area_burst_cue.active = false;
        }
    }

    if evade_cue.active {
        evade_cue.remaining = (evade_cue.remaining - dt).max(0.0);
        if evade_cue.remaining <= 0.0 {
            evade_cue.active = false;
        }
    }

    for (entity, mut flash, mut cue, mut death) in &mut combatant_query {
        if flash.active {
            flash.remaining = (flash.remaining - dt).max(0.0);
            if flash.remaining <= 0.0 {
                flash.active = false;
            }
        }

        if cue.active {
            cue.remaining = (cue.remaining - dt).max(0.0);
            if cue.remaining <= 0.0 {
                cue.active = false;
                cue.cue_scale = Vec3::ONE;
            }
        }

        if death.active && !death.completed {
            death.remaining = (death.remaining - dt).max(0.0);
            if death.remaining <= 0.0 {
                death.active = false;
                death.completed = true;
                if selection.selected_enemy == Some(entity) {
                    selection.selected_enemy = None;
                }
                if death.despawn_on_finish {
                    commands.entity(entity).despawn();
                }
            }
        }
    }
}

fn sync_combatant_body_visuals(
    combatants: Query<(
        &CombatantHealth,
        &HitFlashState,
        &DeathPresentationState,
        &CombatantVisualLinks,
    )>,
    mut body_query: Query<
        (&mut Transform, &mut MeshMaterial3d<StandardMaterial>),
        (With<CombatantBodyVisual>, Without<CombatantHealth>),
    >,
) {
    for (health, flash, death, visuals) in &combatants {
        let Ok((mut body_tf, mut body_mat)) = body_query.get_mut(visuals.body_entity) else {
            continue;
        };

        let next_material = if flash.active {
            &visuals.flash_material
        } else if health.health.is_dead() || death.active || death.completed {
            &visuals.dead_material
        } else {
            &visuals.base_material
        };
        if body_mat.0 != *next_material {
            body_mat.0 = next_material.clone();
        }

        if health.health.is_dead() || death.active || death.completed {
            body_tf.translation.y = 0.36;
            body_tf.rotation = Quat::from_rotation_x(FRAC_PI_2);
        } else {
            body_tf.translation.y = visuals.body_rest_y;
            body_tf.rotation = Quat::IDENTITY;
        }
    }
}

fn sync_health_bars_and_cues(
    selection: Res<CombatTargetSelection>,
    combatants: Query<(
        Entity,
        &Transform,
        &CombatantHealth,
        &AttackCueState,
        &DeathPresentationState,
        &CombatantVisualLinks,
    )>,
    mut bar_anchors: Query<
        (&mut Transform, &mut Visibility),
        (
            With<CombatantHealthBarAnchor>,
            Without<CombatantHealth>,
            Without<CombatantHealthBarFill>,
            Without<CombatantAttackCueVisual>,
            Without<EnemyTargetRingVisual>,
            Without<EnemyTelegraphVisual>,
        ),
    >,
    mut bar_fills: Query<
        (&mut Transform, &mut Visibility),
        (
            With<CombatantHealthBarFill>,
            Without<CombatantHealth>,
            Without<CombatantHealthBarAnchor>,
            Without<CombatantAttackCueVisual>,
            Without<EnemyTargetRingVisual>,
            Without<EnemyTelegraphVisual>,
        ),
    >,
    mut attack_cues: Query<
        (&mut Transform, &mut Visibility),
        (
            With<CombatantAttackCueVisual>,
            Without<CombatantHealth>,
            Without<CombatantHealthBarAnchor>,
            Without<CombatantHealthBarFill>,
            Without<EnemyTargetRingVisual>,
            Without<EnemyTelegraphVisual>,
        ),
    >,
    mut target_rings: Query<
        &mut Visibility,
        (
            With<EnemyTargetRingVisual>,
            Without<CombatantHealth>,
            Without<CombatantHealthBarAnchor>,
            Without<CombatantHealthBarFill>,
            Without<CombatantAttackCueVisual>,
            Without<EnemyTelegraphVisual>,
        ),
    >,
) {
    let fixed_cam_rot = Quat::from_rotation_y(HEALTH_BAR_CAMERA_YAW_RAD);

    for (entity, root_tf, health, cue, death, visuals) in &combatants {
        let alive = health.health.is_alive() && !death.active && !death.completed;

        if let Ok((mut anchor_tf, mut anchor_vis)) = bar_anchors.get_mut(visuals.bar_anchor_entity)
        {
            anchor_tf.rotation = root_tf.rotation.inverse() * fixed_cam_rot;
            *anchor_vis = if alive {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }

        if let Ok((mut fill_tf, mut fill_vis)) = bar_fills.get_mut(visuals.bar_fill_entity) {
            let frac = health.health.fraction();
            if alive && frac > 0.0 {
                fill_tf.scale.x = frac;
                fill_tf.translation.x = -0.5 * HEALTH_BAR_WIDTH * (1.0 - frac);
                *fill_vis = Visibility::Visible;
            } else {
                *fill_vis = Visibility::Hidden;
            }
        }

        if let Ok((mut cue_tf, mut cue_vis)) = attack_cues.get_mut(visuals.attack_cue_entity) {
            cue_tf.scale = cue.cue_scale;
            *cue_vis = if alive && cue.active {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }

        if let Some(ring_entity) = visuals.target_ring_entity
            && let Ok(mut ring_vis) = target_rings.get_mut(ring_entity)
        {
            *ring_vis = if alive && selection.selected_enemy == Some(entity) {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }
}

fn sync_player_anticipation(
    players: Query<(
        &CombatantHealth,
        &ActionAnticipationState,
        &DeathPresentationState,
        &CombatantVisualLinks,
    )>,
    mut anticipation_visuals: Query<
        (&mut Transform, &mut Visibility),
        (With<PlayerAnticipationVisual>, Without<CombatantHealth>),
    >,
) {
    for (health, anticipation, death, visuals) in &players {
        let Some(anticipation_entity) = visuals.anticipation_entity else {
            continue;
        };
        let Ok((mut tf, mut vis)) = anticipation_visuals.get_mut(anticipation_entity) else {
            continue;
        };
        let alive = health.health.is_alive() && !death.active && !death.completed;
        if alive && anticipation.active {
            let scale = if anticipation.is_heavy { 1.45 } else { 1.0 };
            tf.scale = Vec3::new(scale, 1.0, scale);
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn sync_enemy_telegraphs_and_area_burst(
    area_burst_cue: Res<AreaBurstCueState>,
    evade_cue: Res<EvadeCueState>,
    mut burst_marker_query: Query<
        (&mut Transform, &mut Visibility),
        (
            With<AreaBurstCueMarker>,
            Without<EvadeTrailMarker>,
            Without<EnemyTelegraphVisual>,
            Without<CombatantHealth>,
        ),
    >,
    mut evade_marker_query: Query<
        (&mut Transform, &mut Visibility),
        (
            With<EvadeTrailMarker>,
            Without<AreaBurstCueMarker>,
            Without<EnemyTelegraphVisual>,
            Without<CombatantHealth>,
        ),
    >,
    enemies: Query<(
        &CombatantHealth,
        &DeathPresentationState,
        &EnemyTelegraphState,
        &CombatantVisualLinks,
    )>,
    mut telegraph_visuals: Query<
        (&mut Transform, &mut Visibility),
        (
            With<EnemyTelegraphVisual>,
            Without<AreaBurstCueMarker>,
            Without<EvadeTrailMarker>,
            Without<CombatantHealth>,
        ),
    >,
) {
    if let Ok((mut burst_tf, mut burst_vis)) = burst_marker_query.single_mut() {
        if area_burst_cue.active && area_burst_cue.radius.is_finite() && area_burst_cue.radius > 0.0
        {
            burst_tf.translation =
                Vec3::new(area_burst_cue.center.x, 0.04, area_burst_cue.center.z);
            burst_tf.scale = Vec3::new(area_burst_cue.radius, 1.0, area_burst_cue.radius);
            *burst_vis = Visibility::Visible;
        } else {
            *burst_vis = Visibility::Hidden;
        }
    }

    if let Ok((mut evade_tf, mut evade_vis)) = evade_marker_query.single_mut() {
        if evade_cue.active {
            let mid = (evade_cue.origin + evade_cue.end) * 0.5;
            let delta_x = evade_cue.end.x - evade_cue.origin.x;
            let delta_z = evade_cue.end.z - evade_cue.origin.z;
            let length = (delta_x * delta_x + delta_z * delta_z).sqrt().max(0.45);
            evade_tf.translation = Vec3::new(mid.x, 0.035, mid.z);
            evade_tf.rotation = Quat::from_rotation_y(evade_cue.facing_yaw);
            evade_tf.scale = Vec3::new(0.55, 1.0, length);
            *evade_vis = Visibility::Visible;
        } else {
            *evade_vis = Visibility::Hidden;
        }
    }

    for (health, death, telegraph, visuals) in &enemies {
        let Some(telegraph_entity) = visuals.telegraph_entity else {
            continue;
        };
        let Ok((mut tf, mut vis)) = telegraph_visuals.get_mut(telegraph_entity) else {
            continue;
        };

        let alive = health.health.is_alive() && !death.active && !death.completed;
        if alive && telegraph.active {
            let (width, length, z_offset) = match telegraph.shape {
                AreaShape::MeleeSector {
                    range,
                    half_angle_radians,
                } => (
                    (2.0 * range * half_angle_radians.sin()).max(0.75),
                    range,
                    -range * 0.5,
                ),
                AreaShape::MeleeCapsule { range, half_width } => {
                    (half_width * 2.0, range + half_width, -range * 0.5)
                }
                AreaShape::Circle { radius } => (radius * 2.0, radius * 2.0, 0.0),
            };
            tf.translation = Vec3::new(0.0, 0.03, z_offset);
            tf.scale = Vec3::new(width, 1.0, length);
            *vis = Visibility::Visible;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_combat_catalog_loads_assets_data_and_exposes_phase3_ids() {
        let catalog = GameCombatCatalog::load_or_default();
        assert!(catalog.skills.get(&basic_strike_id()).is_some());
        assert!(catalog.skills.get(&heavy_strike_id()).is_some());
        assert!(catalog.skills.get(&area_burst_id()).is_some());
        assert!(catalog.skills.get(&evade_id()).is_some());
        assert!(catalog.enemies.contains_key(&ashen_stalker_id()));
        assert!(catalog.enemies.contains_key(&ashen_mauler_id()));
    }
}
