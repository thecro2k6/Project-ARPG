//! Bevy plugin modules and ordered gameplay schedule sets for Project ARPG.

use bevy::prelude::*;

pub mod camera;
pub mod campaign;
pub mod combat;
pub mod core;
pub mod enemy;
pub mod input;
pub mod inventory_ui;
pub mod items;
pub mod player;
pub mod progression;
pub mod world;

pub use camera::CameraPlugin;
pub use campaign::CampaignPlugin;
pub use combat::CombatPlugin;
pub use core::CorePlugin;
pub use enemy::EnemyPlugin;
pub use input::InputPlugin;
pub use inventory_ui::InventoryUiPlugin;
pub use items::ItemsPlugin;
pub use player::PlayerPlugin;
pub use progression::ProgressionPlugin;
pub use world::WorldPlugin;

/// Ordered runtime stages executed each frame during [`crate::states::AppState::InWorld`].
///
/// Running cursor raycasting inside [`GameplaySet::Input`] uses the camera
/// `GlobalTransform` propagated from the previously rendered frame (matching the
/// pixels visible on screen) and allows navigation, movement, combat resolution,
/// camera follow, and visual markers to resolve within the same frame without
/// one-frame latency.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GameplaySet {
    /// Refresh UI pointer capture before the world input system runs.
    UiCapture,
    /// Read mouse buttons and raycast cursor positions against enemy hit proxies or ground.
    Input,
    /// Resolve player and enemy navigation targets and throttle path replanning.
    Navigation,
    /// Advance player and enemy planar positions and facing along active waypoints.
    Movement,
    /// Resolve player-issued combat actions and damage.
    PlayerCombat,
    /// Advance active player evade after player attack resolution.
    PlayerAction,
    /// Resolve enemy AI attacks after player actions.
    EnemyCombat,
    /// Process enemy death rewards, loot, pickups, equipment, and crafting.
    CombatRewards,
    /// Apply player progression commands after XP awards.
    ProgressionCommands,
    /// Track campaign progress and process world interactions.
    Campaign,
    /// Process save/load requests and reconcile derived player state.
    SaveLoad,
    /// Execute a queued zone transition or checkpoint reload.
    ZoneSwap,
    /// Update camera projection settings before camera follow.
    CameraSetup,
    /// Smoothly damp camera target toward the player and update camera transform.
    CameraFollow,
    /// Synchronize click markers, health bars, hit flashes, attack cues, and death visuals.
    VisualSync,
}

/// Ordered world-entry spawn stages for dependencies between authored world entities.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SpawnSet {
    /// Build the current zone and navigation grid.
    World,
    /// Restore persisted enemy reward state before enemy entities are created.
    ProgressionRestore,
    /// Spawn the player after the navigation world is ready.
    Player,
    /// Spawn the camera after the player exists.
    Camera,
    /// Spawn enemies after reward idempotency has been restored.
    Enemies,
}
