//! 石灯渡人物生计的持久化状态和按需读取的观人视图。

use std::collections::{BTreeMap, VecDeque};

use serde::{Deserialize, Serialize};

/// 每人只承诺一个行动，下一整点结算。自购餐占用一份粮，未提前扣款。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plan {
    BuyMeal,
    Harvest,
    Rest,
    AfterMeal,
    NoGrain,
    NoWage,
    FullStore,
    NoFood,
}

/// 近期账目只存已发生的交易。请客是玩家支付，村民个人铜钱不变。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transaction {
    Wage,
    Meal,
    Guest,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub minute: u64,
    pub kind: Transaction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resident {
    #[serde(default)]
    pub deceased: bool,
    /// 已迁入山门或雾汀谷等异地；迁出后石灯渡村账冻结收支与活动。
    #[serde(default)]
    pub relocated: bool,
    pub hunger: u8,
    pub copper: u32,
    pub favor: i16,
    pub plan: Plan,
    pub recent: VecDeque<Entry>,
}

/// 本地公共账及累计流量。键为跨地图唯一的 NPC 定义 ID。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VillageSave {
    pub field: u32,
    pub grain: u32,
    pub treasury: u64,
    pub grown: u64,
    pub harvested: u64,
    pub meals: u64,
    pub invited: u64,
    pub people: BTreeMap<String, Resident>,
}

/// 只在打开观人札记时查询，避免逐帧传输人物历史。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VillageView {
    pub field: u32,
    pub grain: u32,
    pub reserved: u32,
    pub treasury: u64,
    pub price: u32,
    pub residents: Vec<ResidentView>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResidentView {
    pub id: String,
    pub name: String,
    pub activity: String,
    pub hunger: u8,
    pub copper: u32,
    pub favor: i16,
    pub intention: String,
    pub reason: String,
    pub recent: Vec<String>,
    pub nearby: bool,
    /// 缺省表示当前允许请客。提交时重新验证。
    pub invite_block: Option<String>,
}
