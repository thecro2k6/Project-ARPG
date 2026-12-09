//! Combat components, targeting selection, event-driven feedback state, and visual sync.

use std::f32::consts::FRAC_PI_2;

use arpg_domain::combat::{
    ATTACK_CUE_DURATION_SECS, AttackProfile, AttackState, DEATH_PRESENTATION_DURATION_SECS,
    HIT_FLASH_DURATION_SECS, Health, sanitize_combat_dt,
};
use arpg_domain::navigation::PlanarPoint;
use bevy::prelude::*;

use crate::plugins::GameplaySet;

/// Fixed isometric camera yaw in radians used to orient floating world-space health bars.
const HEALTH_BAR_CAMERA_YAW_RAD: f32 = 45.0 * std::f32::consts::PI / 180.0;

/// Maximum width in metres of a full world-space combatant health bar fill.
const HEALTH_BAR_WIDTH: f32 = 0.96;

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

/// Basic melee attack configuration and mutable wind-up/cooldown state for a combatant.
#[derive(Component, Debug, Clone, Copy)]
pub struct CombatAttack {
    /// Immutable validated damage/range/timing configuration.
    pub profile: AttackProfile,
    /// Mutable runtime attack phase, wind-up, and cooldown timers.
    pub state: AttackState,
    /// Entity currently locked for an in-flight wind-up, if any.
    pub pending_target: Option<Entity>,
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

/// One-shot message emitted when discrete melee damage is applied to a combatant.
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

/// One-shot message emitted at the moment an attack wind-up completes a strike.
#[derive(Message, Debug, Clone, Copy)]
pub struct AttackCueMessage {
    /// Combatant performing the melee strike cue.
    pub attacker: Entity,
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
#[derive(Component, Debug, Default, Clone, Copy)]
pub struct AttackCueState {
    /// `true` while the melee strike arc cue is visible.
    pub active: bool,
    /// Remaining cue duration in seconds.
    pub remaining: f32,
}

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
}

/// Spawns lightweight child meshes, floating health bar, attack cue, and optional selection ring
/// attached to `owner` via `ChildOf`.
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
        Transform::from_xyz(0.0, body_rest_y + spec.body_height * 0.48, -spec.body_radius + 0.03),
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

    CombatantVisualLinks {
        body_entity,
        bar_anchor_entity,
        bar_fill_entity,
        attack_cue_entity,
        target_ring_entity,
        base_material,
        flash_material,
        dead_material,
        body_rest_y,
    }
}

/// Registers shared combat resources, messages, and event-driven feedback sync systems.
pub struct CombatPlugin;

impl Plugin for CombatPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<CombatTargetSelection>()
            .add_message::<EnemySelectRequest>()
            .add_message::<CombatDamageMessage>()
            .add_message::<AttackCueMessage>()
            .add_message::<CombatDeathMessage>()
            .add_systems(
                Update,
                (
                    process_combat_feedback_events,
                    tick_combat_feedback_timers,
                    sync_combatant_body_visuals,
                    sync_health_bars_and_cues,
                )
                    .chain()
                    .in_set(GameplaySet::VisualSync),
            );
    }
}

fn process_combat_feedback_events(
    mut damage_events: MessageReader<CombatDamageMessage>,
    mut attack_cues: MessageReader<AttackCueMessage>,
    mut death_events: MessageReader<CombatDeathMessage>,
    mut flash_query: Query<&mut HitFlashState>,
    mut cue_query: Query<&mut AttackCueState>,
    mut death_query: Query<&mut DeathPresentationState>,
) {
    for event in damage_events.read() {
        if let Ok(mut flash) = flash_query.get_mut(event.target) {
            flash.active = true;
            flash.remaining = HIT_FLASH_DURATION_SECS;
        }
    }

    for event in attack_cues.read() {
        if let Ok(mut cue) = cue_query.get_mut(event.attacker) {
            cue.active = true;
            cue.remaining = ATTACK_CUE_DURATION_SECS;
        }
    }

    for event in death_events.read() {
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
        ),
    >,
    mut attack_cues: Query<
        &mut Visibility,
        (
            With<CombatantAttackCueVisual>,
            Without<CombatantHealth>,
            Without<CombatantHealthBarAnchor>,
            Without<CombatantHealthBarFill>,
            Without<EnemyTargetRingVisual>,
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
        ),
    >,
) {
    let fixed_cam_rot = Quat::from_rotation_y(HEALTH_BAR_CAMERA_YAW_RAD);

    for (entity, root_tf, health, cue, death, visuals) in &combatants {
        let alive = health.health.is_alive() && !death.active && !death.completed;

        if let Ok((mut anchor_tf, mut anchor_vis)) = bar_anchors.get_mut(visuals.bar_anchor_entity) {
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

        if let Ok(mut cue_vis) = attack_cues.get_mut(visuals.attack_cue_entity) {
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
