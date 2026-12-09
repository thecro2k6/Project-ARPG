//! Application-level states.

use bevy::prelude::*;

/// Top-level lifecycle state for the client application.
#[derive(States, Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AppState {
    /// Initial bootstrap state before entering the 3D test world.
    #[default]
    Boot,
    /// Active 3D world state.
    InWorld,
}
