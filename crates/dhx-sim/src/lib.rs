//! dhx-sim: authoritative game rules and world simulation.
//!
//! The simulation is deterministic, engine-agnostic and fixed-tick (60 Hz).
//! Public entry point: [`Game`].

pub mod bot;
pub mod components;
pub mod cultivation;
pub mod error;
pub mod game;
pub mod rules;
mod sect;
mod society;
pub mod spawn;
pub mod systems;
pub mod util;
pub mod view;
mod village;

pub use error::SimError;
pub use game::Game;
