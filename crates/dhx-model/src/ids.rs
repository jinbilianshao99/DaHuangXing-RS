//! Stable domain identifiers. ECS `Entity` handles are temporary and never persisted;
//! these newtypes are the identifiers that survive save/load.

use serde::{Deserialize, Serialize};

/// Stable domain entity id (player, enemy, drop, projectile).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(transparent)]
pub struct EntityId(pub u64);

impl EntityId {
    /// The player always owns this stable id so saves and quests can refer to it.
    pub const PLAYER: EntityId = EntityId(1);

    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Instance id of an item stack inside the player's inventory (unique per save).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(transparent)]
pub struct ItemInstanceId(pub u64);

impl ItemInstanceId {
    pub const fn raw(self) -> u64 {
        self.0
    }
}

/// Monotonic id for a submitted command (idempotency key).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(transparent)]
pub struct CommandId(pub u64);

/// Monotonic id for an emitted domain event.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Default,
)]
#[serde(transparent)]
pub struct EventId(pub u64);
