//! Pure Rust game-domain types and rules for Project ARPG.
//!
//! This crate has **no** dependency on Bevy or rendering systems so all
//! domain rules can be compiled and tested independently.

pub mod action;
pub mod combat;
pub mod evade;
pub mod ids;
pub mod movement;
pub mod navigation;
pub mod skills;
pub mod targeting;
