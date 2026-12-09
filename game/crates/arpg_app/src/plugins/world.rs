//! Minimal 3D Phase 0 test environment and lighting rig.

use bevy::prelude::*;

use crate::states::AppState;

/// Half-extent of the square ground plane in local X/Z metres.
///
/// The rendered plane is 64m x 64m, centred on its local origin.
pub const GROUND_HALF_EXTENT: f32 = 32.0;

/// Marker component for the clickable ground plane entity (`Y = 0`).
#[derive(Component, Debug)]
pub struct GroundPlane;

/// Spawns the Phase 0 ground plane, lighting, scene origin marker, and reference landmarks.
pub struct WorldPlugin;

impl Plugin for WorldPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.55, 0.62, 0.74),
            brightness: 260.0,
            ..default()
        })
        .add_systems(OnEnter(AppState::InWorld), setup_test_environment)
        .add_systems(Update, draw_origin_axes.run_if(in_state(AppState::InWorld)));
    }
}

fn setup_test_environment(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Ground plane (64m x 64m dark basalt courtyard at Y = 0)
    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.11, 0.13, 0.16),
        perceptual_roughness: 0.88,
        metallic: 0.05,
        ..default()
    });
    commands.spawn((
        GroundPlane,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(64.0, 64.0))),
        MeshMaterial3d(ground_material),
    ));

    // Directional key light with controlled shadow settings (GTX 970 budget conscious)
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.90, 0.78),
            illuminance: 10_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(12.0, 20.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    // Origin plinth & amber marker spire at (0, 0, 0)
    let plinth_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.22, 0.25, 0.30),
        perceptual_roughness: 0.75,
        ..default()
    });
    let origin_spire_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.48, 0.12),
        emissive: LinearRgba::rgb(0.95, 0.42, 0.05),
        perceptual_roughness: 0.25,
        metallic: 0.4,
        ..default()
    });

    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(1.35, 0.22))),
        MeshMaterial3d(plinth_mat.clone()),
        Transform::from_xyz(0.0, 0.11, 0.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.36, 0.90, 0.36))),
        MeshMaterial3d(origin_spire_mat),
        Transform::from_xyz(0.0, 0.67, 0.0),
    ));

    // Minimal courtyard reference pillars for spatial framing
    let pillar_mesh = meshes.add(Cuboid::new(1.1, 2.8, 1.1));
    for (x, z) in [(-7.5, -7.5), (7.5, -7.5), (-7.5, 7.5), (7.5, 7.5)] {
        commands.spawn((
            Mesh3d(pillar_mesh.clone()),
            MeshMaterial3d(plinth_mat.clone()),
            Transform::from_xyz(x, 1.4, z),
        ));
    }
}

fn draw_origin_axes(mut gizmos: Gizmos) {
    let origin = Vec3::new(0.0, 0.03, 0.0);
    gizmos.line(origin, origin + Vec3::X * 2.5, Color::srgb(0.9, 0.25, 0.25));
    gizmos.line(origin, origin + Vec3::Y * 2.5, Color::srgb(0.25, 0.9, 0.35));
    gizmos.line(origin, origin + Vec3::Z * 2.5, Color::srgb(0.25, 0.55, 0.95));
}
