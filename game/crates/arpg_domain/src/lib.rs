//! Pure Rust game-domain types and rules for Project ARPG.
//!
//! This crate has **no** dependency on Bevy or rendering systems so all
//! domain rules can be compiled and tested independently.

pub mod combat;
pub mod ids;
pub mod movement;
pub mod navigation;
