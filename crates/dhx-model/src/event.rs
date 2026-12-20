//! Domain events describe facts that already happened. The UI consumes them for
//! damage numbers, toasts and animations; it can never fabricate them.

use serde::{Deserialize, Serialize};

use crate::command::EquipSlot;
use crate::geometry::Pos;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainEvent {
    pub event_id: u64,
    pub tick: u64,
    pub world_minute: u64,
    #[serde(flatten)]
    pub kind: EventKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EventKind {
    Damage {
        source: u64,
        target: u64,
        amount: i32,
        absorbed: i32,
        crit: bool,
        element: Option<String>,
    },
    Heal {
        target: u64,
        amount: i32,
    },
    Death {
        entity: u64,
        def_id: String,
        name: String,
        is_boss: bool,
    },
    LootDropped {
        drop: u64,
        item: String,
        name: String,
        quantity: u32,
        pos: Pos,
    },
    CopperGained {
        amount: u32,
        total: u32,
    },
    ItemPicked {
        item: String,
        name: String,
        quantity: u32,
    },
    ItemEquipped {
        slot: EquipSlot,
        item: String,
        name: String,
    },
    ItemUnequipped {
        slot: EquipSlot,
    },
    ItemUsed {
        item: String,
        name: String,
    },
    SkillCast {
        caster: u64,
        skill: String,
        name: String,
    },
    ShieldBroken {
        target: u64,
    },
    StatusApplied {
        target: u64,
        status: String,
    },
    QuestAccepted {
        quest: String,
        name: String,
    },
    QuestCompleted {
        quest: String,
        name: String,
    },
    QuestClaimed {
        quest: String,
        name: String,
        reward: String,
    },
    KarmaGained {
        amount: i32,
        reason: String,
        total: i32,
    },
    SinGained {
        amount: i32,
        reason: String,
        total: i32,
    },
    MapChanged {
        map: String,
        name: String,
    },
    Interacted {
        target_kind: String,
        target: String,
        text: String,
    },
    PlayerDied {
        reason: String,
    },
    PlayerRespawned {
        map: String,
    },
    BossPhase {
        entity: u64,
        phase: u8,
    },
    /// 剑气离手：从 from 沿直线到 to 的瞬发轨迹（表现用，不参与权威判定）。
    BeamFired {
        caster: u64,
        skill: String,
        from: Pos,
        to: Pos,
        width: i32,
        element: Option<String>,
    },
    /// 五行连携：旧灵印被新元素触发。kind = resonance（相生）或 overcome（相克）。
    ElementReaction {
        target: u64,
        previous: String,
        incoming: String,
        reaction: String,
        bonus_damage: i32,
        mana_restored: i32,
        interrupted: bool,
    },
    /// A telegraphed danger zone appeared (rendered as a warning circle).
    Telegraph {
        entity: u64,
        shape: String,
        pos: Pos,
        radius: i32,
        ticks: u32,
    },
    /// 习得功法。
    TechniqueLearned {
        technique: String,
        name: String,
    },
    /// 切换当前功法。
    TechniqueSet {
        technique: String,
        name: String,
    },
    /// NPC 话题回应。
    Dialogue {
        npc: String,
        name: String,
        topic: String,
        text: String,
    },
    /// 玩家付款并消耗公仓粮食后发出，取消该村民未结算的自购餐。
    MealShared {
        npc: String,
        name: String,
        cost: u32,
        replaced_order: bool,
        favor: i16,
    },
    /// 修为/境界推进（自动突破小境界或成功冲关）。
    RealmAdvanced {
        from: String,
        to: String,
    },
    /// 冲关失败。
    BreakthroughFailed {
        from: String,
        to: String,
        points_lost: i64,
        lifespan_lost_years: u32,
    },
    /// 采集入包成功后才记录再生时间。
    Gathered {
        site: String,
        item: String,
        name: String,
        quantity: u32,
        ready_minute: u64,
    },
    /// 闭关结束（提前中断或正常结束）。
    RetreatFinished {
        days_done: u32,
        days_requested: u32,
        reason: String,
    },
    /// 寿元将尽（剩余年限 <= 1）。
    LifespanWarning {
        remaining_years: u32,
    },
    /// 玩家职级晋升（外门→内门→真传→长老）。
    SectRankUp {
        sect: String,
        rank: u8,
        label: String,
    },
    /// 主修功法熟练度提升到新档位（入门→小成→大成→圆满→化境）。
    TechniqueMasteryUp {
        technique: String,
        name: String,
        rank: u8,
        label: String,
    },
    /// 生产开工：材料与铜钱已托管。
    CraftStarted {
        recipe: String,
        name: String,
        ready_tick: u64,
    },
    /// 生产完成；产物已入包或留在工位待领取。
    CraftCompleted {
        recipe: String,
        name: String,
        delivered: bool,
    },
    /// 待领取成品已入包。
    CraftClaimed {
        recipe: String,
        name: String,
    },
    /// 生产取消并返还托管物。
    CraftCancelled {
        recipe: String,
        name: String,
    },
    Toast {
        text: String,
        level: String,
    },
    Error {
        code: String,
        message: String,
    },
}
