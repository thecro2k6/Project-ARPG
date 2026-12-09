//! Project ARPG Bevy client library.

pub mod app;
pub mod plugins;
pub mod startup;
pub mod states;

pub use app::{build_app, build_headless_app, build_headless_gameplay_app, run};
