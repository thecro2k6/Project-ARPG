//! Pure Rust game-domain types and rules for Project ARPG.
//!
//! This crate has **no** dependency on Bevy or rendering systems so all
//! domain rules can be compiled and tested independently.
pub mod action;
pub mod attributes;
pub mod boss;
pub mod campaign;
pub mod combat;
pub mod crafting;
pub mod equipment;
pub mod evade;
pub mod ids;
pub mod inventory;
pub mod item;
pub mod loot;
pub mod movement;
pub mod navigation;
pub mod passives;
pub mod progression;
pub mod replay;
pub mod save;
pub mod skills;
pub mod stats;
pub mod targeting;
