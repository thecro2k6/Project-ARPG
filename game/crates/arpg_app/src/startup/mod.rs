//! Startup systems executed during initial boot.

use bevy::prelude::*;

use crate::states::AppState;

/// Transitions the application from [`AppState::Boot`] into [`AppState::InWorld`].
pub fn complete_boot(mut next_state: ResMut<NextState<AppState>>) {
    info!("Phase 0 bootstrap finished; entering InWorld state");
    next_state.set(AppState::InWorld);
}
