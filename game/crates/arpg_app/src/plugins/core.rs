//! Core application lifecycle plugin and ordered Update schedule configuration.

use bevy::prelude::*;

use crate::plugins::{GameplaySet, SpawnSet};
use crate::startup::complete_boot;
use crate::states::AppState;

/// Registers core application states, boot transitions, and [`GameplaySet`] ordering.
pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .configure_sets(
                Update,
                (
                    GameplaySet::UiCapture,
                    GameplaySet::Input,
                    GameplaySet::Navigation,
                    GameplaySet::Movement,
                    GameplaySet::PlayerCombat,
                    GameplaySet::PlayerAction,
                    GameplaySet::EnemyCombat,
                    GameplaySet::CombatRewards,
                    GameplaySet::ProgressionCommands,
                    GameplaySet::Campaign,
                    GameplaySet::SaveLoad,
                    GameplaySet::ZoneSwap,
                    GameplaySet::CameraSetup,
                    GameplaySet::CameraFollow,
                    GameplaySet::VisualSync,
                )
                    .chain()
                    .run_if(in_state(AppState::InWorld)),
            )
            .configure_sets(
                OnEnter(AppState::InWorld),
                (
                    SpawnSet::World,
                    SpawnSet::ProgressionRestore,
                    SpawnSet::Player,
                    SpawnSet::Camera,
                    SpawnSet::Enemies,
                )
                    .chain(),
            )
            .add_systems(Update, complete_boot.run_if(in_state(AppState::Boot)))
            .add_systems(OnEnter(AppState::InWorld), log_in_world_ready);
    }
}

fn log_in_world_ready() {
    info!(
        "Project ARPG Phase 4 scene ready (LMB move/select/pickup, RMB/1 Basic, Q Heavy, W Burst, Space Evade, F Pickup, I Bag, F5 Save, F9 Load)"
    );
}
