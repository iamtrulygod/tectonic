//! Coupled geodynamic / surface / climate simulation of an Earth-like planet.
//! See docs/MODEL.md for the equations and their sources.
pub mod atlas;
pub mod biome;
pub mod grid;
pub mod history;
pub mod layers;
pub mod math;
mod memory;
pub mod params;
pub mod planet;
pub mod saved;
pub mod store;
pub mod playback;
pub mod symbols;
pub mod worker;
pub mod render;
pub mod sky;

#[global_allocator]
static MEMORY: memory::Keeper = memory::Keeper;
