//! Persistent save DTOs. `SaveData` is the payload written into a slot generation.

use serde::{Deserialize, Serialize};

use crate::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use crate::cultivation::Cultivation;
use crate::geometry::{Pos, Vec2};
use crate::realm::Realm;

/// Current save payload schema. Bumped only with an explicit migration.
pub const SAVE_SCHEMA_VERSION: u32 = 2;

/// Calendar derived from world minutes: 12 months × 30 days, 24 hours, 60 minutes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Calendar {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

pub const MINUTES_PER_DAY: u64 = 24 * 60;
pub const DAYS_PER_MONTH: u32 = 30;
pub const MONTHS_PER_YEAR: u32 = 12;
pub const DAYS_PER_YEAR: u32 = DAYS_PER_MONTH * MONTHS_PER_YEAR;
pub const MINUTES_PER_YEAR: u64 = DAYS_PER_YEAR as u64 * MINUTES_PER_DAY;

impl Calendar {
    /// Convert total world minutes since Year 1 Month 1 Day 1 00:00 into a calendar date.
    pub fn from_world_minute(world_minute: u64) -> Calendar {
        let year = (world_minute / MINUTES_PER_YEAR) as u32 + 1;
        let rem_year = world_minute % MINUTES_PER_YEAR;
        let day_of_year = (rem_year / MINUTES_PER_DAY) as u32;
        let month = day_of_year / DAYS_PER_MONTH + 1;
        let day = day_of_year % DAYS_PER_MONTH + 1;
        let rem_day = rem_year % MINUTES_PER_DAY;
        let hour = (rem_day / 60) as u32;
        let minute = (rem_day % 60) as u32;
        Calendar {
            year,
            month,
            day,
            hour,
            minute,
        }
    }

    pub fn world_minute(self) -> u64 {
        let days = u64::from(self.year.saturating_sub(1)) * u64::from(DAYS_PER_YEAR)
            + u64::from(self.month.saturating_sub(1)) * u64::from(DAYS_PER_MONTH)
            + u64::from(self.day.saturating_sub(1));
        days * MINUTES_PER_DAY + u64::from(self.hour) * 60 + u64::from(self.minute)
    }

    pub fn text_zh(&self) -> String {
        format!(
            "大荒历 {}年{}月{}日 {:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub id: u64,
    pub def_id: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Equipment {
    pub main_weapon: Option<u64>,
    pub offhand: Option<u64>,
    pub head: Option<u64>,
    pub body: Option<u64>,
    pub feet: Option<u64>,
    pub accessory1: Option<u64>,
    pub accessory2: Option<u64>,
}

impl Equipment {
    pub fn get(&self, slot: crate::command::EquipSlot) -> Option<u64> {
        use crate::command::EquipSlot;
        match slot {
            EquipSlot::MainWeapon => self.main_weapon,
            EquipSlot::Offhand => self.offhand,
            EquipSlot::Head => self.head,
            EquipSlot::Body => self.body,
            EquipSlot::Feet => self.feet,
            EquipSlot::Accessory1 => self.accessory1,
            EquipSlot::Accessory2 => self.accessory2,
        }
    }

    pub fn set(&mut self, slot: crate::command::EquipSlot, value: Option<u64>) {
        use crate::command::EquipSlot;
        match slot {
            EquipSlot::MainWeapon => self.main_weapon = value,
            EquipSlot::Offhand => self.offhand = value,
            EquipSlot::Head => self.head = value,
            EquipSlot::Body => self.body = value,
            EquipSlot::Feet => self.feet = value,
            EquipSlot::Accessory1 => self.accessory1 = value,
            EquipSlot::Accessory2 => self.accessory2 = value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerSave {
    pub name: String,
    pub origin: Origin,
    pub age: u32,
    pub spiritual_root: SpiritualRoot,
    pub attributes: Attributes,
    pub realm: Realm,
    /// Cultivation state (realm+stage+points+lifespan+age). Absent in schema 1 saves.
    #[serde(default)]
    pub cultivation: Option<Cultivation>,
    pub copper: u32,
    pub karma: i32,
    pub sin: i32,
    pub hp: i32,
    pub mp: i32,
    pub shield: i32,
    pub map: String,
    pub pos: Pos,
    pub facing: Vec2,
    pub inventory: Vec<ItemInstance>,
    pub equipment: Equipment,
    pub next_item_id: u64,
    /// Spirit stones: 下品/中品/上品/极品灵石 counts (added in schema 2).
    #[serde(default)]
    pub spirit_stones: [u32; 4],
}

impl PlayerSave {
    pub fn profile(&self) -> CharacterProfile {
        CharacterProfile {
            name: self.name.clone(),
            origin: self.origin,
            age: self.age,
            spiritual_root: self.spiritual_root.clone(),
            attributes: self.attributes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum QuestState {
    #[default]
    Available,
    Active,
    Completed,
    Claimed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestSave {
    pub id: String,
    pub state: QuestState,
    pub progress: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropSave {
    pub id: u64,
    pub map: String,
    pub item_def: String,
    pub quantity: u32,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KarmaEntry {
    pub tick: u64,
    pub world_minute: u64,
    /// "merit" (功德) or "sin" (业障)
    pub kind: String,
    pub amount: i32,
    pub reason: String,
    pub total_after: i32,
}

/// The authoritative save payload. Contains no ECS handles or render caches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveData {
    pub save_schema: u32,
    pub game_version: String,
    pub content_digest: String,
    pub world_seed: u64,
    pub tick: u64,
    pub world_minute: u64,
    pub calendar: Calendar,
    pub player: PlayerSave,
    pub quests: Vec<QuestSave>,
    pub dead_enemies: Vec<u64>,
    pub drops: Vec<DropSave>,
    pub next_entity_id: u64,
    pub next_event_id: u64,
    pub karma_ledger: Vec<KarmaEntry>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_roundtrip() {
        let c = Calendar::from_world_minute(0);
        assert_eq!((c.year, c.month, c.day, c.hour, c.minute), (1, 1, 1, 0, 0));
        let c2 = Calendar::from_world_minute(MINUTES_PER_YEAR + MINUTES_PER_DAY + 90);
        assert_eq!(
            (c2.year, c2.month, c2.day, c2.hour, c2.minute),
            (2, 1, 2, 1, 30)
        );
        assert_eq!(c2.world_minute(), MINUTES_PER_YEAR + MINUTES_PER_DAY + 90);
    }
}
