//! Persistent save DTOs. `SaveData` is the payload written into a slot generation.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use crate::cultivation::Cultivation;
use crate::geometry::{Pos, Vec2};
use crate::realm::Realm;

/// Current save payload schema. Bumped only with an explicit migration.
pub const SAVE_SCHEMA_VERSION: u32 = 3;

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
    /// 已习得的功法 id（schema 3）。
    #[serde(default)]
    pub learned_techniques: Vec<String>,
    /// 当前修习的功法 id（schema 3）。
    #[serde(default)]
    pub active_technique: Option<String>,
    /// 已触发过的 NPC 一次性话题（"npc_id:topic_id"，schema 3）。
    #[serde(default)]
    pub topic_flags: Vec<String>,
    /// v0.6.0：当前唯一的生产托管任务（缺省无任务）。
    #[serde(default)]
    pub craft_job: Option<CraftJobSave>,
    /// v0.7.0：各功法累计熟练点（只保存已习得的有效 id；缺省为空）。
    #[serde(default)]
    pub technique_proficiency: BTreeMap<String, u64>,
}

/// 已托管材料与铜钱的进行中/待领取生产任务。产物不预先生成，完工时才结算。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftJobSave {
    pub recipe_id: String,
    pub started_tick: u64,
    pub ready_tick: u64,
    /// true 表示已到工期且已发完成事件，但因背包不足尚未交付产物。
    #[serde(default)]
    pub ready: bool,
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
    /// NPC 世界状态（位置/当前行程点/停留截止/活动，schema 3）。
    #[serde(default)]
    pub npcs: Vec<NpcStateSave>,
    /// 同内容的旧卷缺少本字段，首次读取时从当前世界时刻建立村账。
    #[serde(default)]
    pub village: Option<crate::village::VillageSave>,
    /// 仅保存尚未再生的采集点及世界分钟截止时间。
    #[serde(default)]
    pub harvest_until: BTreeMap<String, u64>,
    #[serde(default)]
    pub sects: SectLedger,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct NpcStateSave {
    pub def_id: String,
    pub map: String,
    pub pos: Pos,
    pub current_stop: usize,
    pub wait_until_tick: u64,
    pub activity: String,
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

/// 两处分院使用同一世界历，门贡与铜钱分别记账。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SectLedger {
    pub member: Option<String>,
    pub contribution: u32,
    /// 玩家职级：0外门、1内门、2真传、3长老；退出师门时归零。
    #[serde(default)]
    pub member_rank: u8,
    pub halls: BTreeMap<String, Hall>,
    #[serde(default)]
    pub society: Society,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Society {
    /// 从开局起已过去的整日，0 表示第一天。
    pub day: u64,
    pub people: BTreeMap<String, Practitioner>,
    pub vein: Option<String>,
    pub tension: u8,
    pub war_days: u8,
    pub wars: u64,
    pub news: std::collections::VecDeque<String>,
    /// 两盟关系：-100 交恶 ..= 100 和睦。旧档缺省为中立。
    #[serde(default, skip_serializing_if = "is_zero_i16")]
    pub relations: i16,
    /// 战后停战剩余日数：0..=30。旧档缺省为 0。
    #[serde(default, skip_serializing_if = "is_zero_u8")]
    pub truce_days: u8,
    /// 停战期满后的次日待议盟：仅在 `truce_days` 从 1 倒数到 0 且已有战史时置位，派差前消费一次。
    #[serde(default, skip_serializing_if = "is_false")]
    pub talks_due: bool,
    /// 在世者 id -> 当日中文行动摘要，每日重算；旧档缺省为空。
    #[serde(default, skip_serializing_if = "is_empty_map")]
    pub assignments: BTreeMap<String, String>,
    /// 在世者 id -> 当日差事类型，与 `assignments` 同键同源；供地图出勤与对话读取。
    #[serde(default, skip_serializing_if = "is_empty_map")]
    pub duties: BTreeMap<String, Duty>,
    /// 当日四宗同盟：宗门 site -> 0甲/1乙；空则沿用 `HALLS` 的既定同盟。
    #[serde(default, skip_serializing_if = "is_empty_map")]
    pub alliances: BTreeMap<String, u8>,
    /// 无向宗门好感：两 site 字典序以 `|` 连接 -> -100..=100，缺省为 0。
    #[serde(default, skip_serializing_if = "is_empty_map")]
    pub affinity: BTreeMap<String, i16>,
    /// 当日出使门人 id -> 唯一目的宗门 site；旧档缺省为空。
    #[serde(default, skip_serializing_if = "is_empty_map")]
    pub envoy_targets: BTreeMap<String, String>,
}

/// 门人当日差事。由世界日结算统一安排，视图、地图出勤与对话共用同一份记录。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Duty {
    /// 尚未引气入体，在渡口劳作谋生。
    Toil,
    /// 初得功法，正在研读。
    Study,
    /// 递补值守，熟悉山门事务。
    Settle,
    /// 散修静心修炼。
    Cultivate,
    /// 在药库领药修炼。
    Train,
    /// 入山采药。
    Gather,
    /// 出使邻盟。
    Envoy,
    /// 战时守山。
    Guard,
    /// 战时运粮。
    Haul,
    /// 值守山门、整理药圃。
    Tend,
    /// 静养调息。
    Rest,
}

fn is_zero_i16(value: &i16) -> bool {
    *value == 0
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero_u8(value: &u8) -> bool {
    *value == 0
}

fn is_empty_map<V>(map: &BTreeMap<String, V>) -> bool {
    map.is_empty()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeathCause {
    Age,
    War,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Practitioner {
    pub name: String,
    pub age_days: u64,
    pub died: Option<u64>,
    /// 旧版只记录了死亡日期，无法回推死因。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub death_cause: Option<DeathCause>,
    pub sect: Option<String>,
    pub manual: Option<String>,
    pub realm: Realm,
    pub stage: crate::Stage,
    pub progress: u32,
    pub duty: u32,
    pub generation: u32,
    /// 已迁入的山门地图 id；None 表示仍居石灯渡。旧档缺省为 None。
    #[serde(default)]
    pub home_map: Option<String>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hall {
    pub herbs: u32,
    pub training_days: u64,
    pub hostile: bool,
}
