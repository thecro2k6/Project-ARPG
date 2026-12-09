//! Bevy plugin modules and ordered gameplay schedule sets for Project ARPG.

use bevy::prelude::*;

pub mod camera;
pub mod core;
pub mod input;
pub mod player;
pub mod world;

pub use camera::CameraPlugin;
pub use core::CorePlugin;
pub use input::InputPlugin;
pub use player::PlayerPlugin;
pub use world::WorldPlugin;

/// Ordered runtime stages executed each frame during [`crate::states::AppState::InWorld`].
///
/// Running cursor raycasting inside [`GameplaySet::Input`] uses the camera
/// `GlobalTransform` propagated from the previously rendered frame (matching the
/// pixels visible on screen) and allows navigation, movement, camera follow, and
/// debug markers to resolve within the same frame without one-frame latency.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplaySet {
    /// Read mouse buttons and raycast cursor positions onto the ground plane.
    Input,
    /// Resolve destinations against the navigation grid and update paths.
    Navigation,
    /// Advance player planar position and facing along active waypoints.
    Movement,
    /// Smoothly damp camera target toward the player and update camera transform.
    CameraFollow,
    /// Synchronize click markers and debug gizmos with resolved movement state.
    VisualSync,
}
