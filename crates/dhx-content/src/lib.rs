//! dhx-content: strict TOML content definitions, cross-reference validation and
//! an immutable registry shared by the simulation, CLI and bridge.

pub mod registry;
pub mod types;

pub use registry::{ContentError, ContentRegistry, LoadReport};
pub use types::*;
