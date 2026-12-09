//! Core application lifecycle plugin.

use bevy::prelude::*;

use crate::startup::complete_boot;
use crate::states::AppState;

/// Registers core application states and boot transitions.
pub struct CorePlugin;

impl Plugin for CorePlugin {
    fn build(&self, app: &mut App) {
        app.init_state::<AppState>()
            .add_systems(Update, complete_boot.run_if(in_state(AppState::Boot)))
            .add_systems(OnEnter(AppState::InWorld), log_in_world_ready);
    }
}

fn log_in_world_ready() {
    info!("Project ARPG Phase 0 scene ready (left-click ground to place marker)");
}
