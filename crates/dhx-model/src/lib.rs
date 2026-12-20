//! dhx-model: strong-typed IDs, value types, domain commands/events and DTOs.
//!
//! This crate has no engine, ECS, clock or filesystem dependency so it can be
//! shared by the simulation, the save layer, the CLI and the Godot bridge.

pub mod character;
pub mod command;
pub mod cultivation;
pub mod element;
pub mod event;
pub mod geometry;
pub mod ids;
pub mod realm;
pub mod rng;
pub mod save;
pub mod view;
pub mod village;

pub use character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
pub use command::{Command, CommandEnvelope};
pub use cultivation::{Cultivation, SpiritVein};
pub use element::Element;
pub use event::{DomainEvent, EventKind};
pub use geometry::{Pos, TILE_UNITS, Vec2};
pub use ids::EntityId;
pub use realm::{Realm, Stage};
pub use rng::DetRng;
