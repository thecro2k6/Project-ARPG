//! Central Bevy application builder.

use bevy::app::AppExit;
use bevy::log::{Level, LogPlugin};
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::window::WindowResolution;

use crate::plugins::{CameraPlugin, CorePlugin, InputPlugin, WorldPlugin};

/// Builds the full graphical Bevy application for Project ARPG.
#[must_use]
pub fn build_app() -> App {
    let mut app = App::new();

    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Project ARPG — Phase 0".to_owned(),
                    resolution: WindowResolution::new(1920, 1080),
                    ..default()
                }),
                ..default()
            })
            .set(LogPlugin {
                level: Level::INFO,
                filter: "wgpu=error,naga=warn,arpg_app=info".to_owned(),
                ..default()
            }),
    )
    .add_plugins((CorePlugin, CameraPlugin, WorldPlugin, InputPlugin));

    app
}

/// Builds a headless Bevy application for state and domain integration tests.
#[must_use]
pub fn build_headless_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, CorePlugin));
    app
}

/// Launches the Bevy application loop.
pub fn run() -> AppExit {
    build_app().run()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::states::AppState;

    #[test]
    fn headless_app_transitions_from_boot_to_in_world() {
        let mut app = build_headless_app();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Boot);

        // State transitions are applied before Update; the transition requested
        // by the first Update is therefore observed on the following frame.
        app.update();
        assert_eq!(*app.world().resource::<State<AppState>>().get(), AppState::Boot);

        app.update();
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::InWorld
        );
    }
}
