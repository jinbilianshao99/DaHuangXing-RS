//! Domain commands accepted by the simulation. JSON shape: `{"type": "move", ...}`.

use serde::{Deserialize, Serialize};

use crate::ids::{CommandId, EntityId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EquipSlot {
    #[default]
    MainWeapon,
    Offhand,
    Head,
    Body,
    Feet,
    Accessory1,
    Accessory2,
}

impl EquipSlot {
    pub const ALL: [EquipSlot; 7] = [
        EquipSlot::MainWeapon,
        EquipSlot::Offhand,
        EquipSlot::Head,
        EquipSlot::Body,
        EquipSlot::Feet,
        EquipSlot::Accessory1,
        EquipSlot::Accessory2,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            EquipSlot::MainWeapon => "主武器",
            EquipSlot::Offhand => "副手",
            EquipSlot::Head => "头部",
            EquipSlot::Body => "衣甲",
            EquipSlot::Feet => "鞋履",
            EquipSlot::Accessory1 => "饰品一",
            EquipSlot::Accessory2 => "饰品二",
        }
    }

    pub const fn key(self) -> &'static str {
        match self {
            EquipSlot::MainWeapon => "main_weapon",
            EquipSlot::Offhand => "offhand",
            EquipSlot::Head => "head",
            EquipSlot::Body => "body",
            EquipSlot::Feet => "feet",
            EquipSlot::Accessory1 => "accessory1",
            EquipSlot::Accessory2 => "accessory2",
        }
    }
}

/// Which kind of slot an item definition fits into (accessories fit two slots).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlotKind {
    MainWeapon,
    Offhand,
    Head,
    Body,
    Feet,
    Accessory,
}

impl SlotKind {
    pub fn accepts(self, slot: EquipSlot) -> bool {
        match self {
            SlotKind::MainWeapon => slot == EquipSlot::MainWeapon,
            SlotKind::Offhand => slot == EquipSlot::Offhand,
            SlotKind::Head => slot == EquipSlot::Head,
            SlotKind::Body => slot == EquipSlot::Body,
            SlotKind::Feet => slot == EquipSlot::Feet,
            SlotKind::Accessory => slot == EquipSlot::Accessory1 || slot == EquipSlot::Accessory2,
        }
    }

    pub fn default_slot(self) -> Option<EquipSlot> {
        match self {
            SlotKind::MainWeapon => Some(EquipSlot::MainWeapon),
            SlotKind::Offhand => Some(EquipSlot::Offhand),
            SlotKind::Head => Some(EquipSlot::Head),
            SlotKind::Body => Some(EquipSlot::Body),
            SlotKind::Feet => Some(EquipSlot::Feet),
            SlotKind::Accessory => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    /// Held movement input, each component in -1..=1.
    Move {
        dx: i8,
        dy: i8,
    },
    /// Aim direction in world sub-units (not necessarily normalized).
    Aim {
        dx: i32,
        dy: i32,
    },
    /// Start casting a skill (or the basic attack) by definition id.
    Cast {
        skill: String,
    },
    /// Hold/release defense.
    Defend {
        on: bool,
    },
    /// Interact with the nearest interactable (board, npc, portal).
    Interact,
    /// Pick up a ground drop explicitly (auto-pickup also exists).
    Pickup {
        drop: u64,
    },
    Equip {
        item: u64,
    },
    Unequip {
        slot: EquipSlot,
    },
    UseItem {
        item: u64,
    },
    AcceptQuest {
        quest: String,
    },
    ClaimQuest {
        quest: String,
    },
    Meditate {
        on: bool,
    },
    /// Formal breakthrough attempt (冲关) from the current full stage to the next.
    /// The simulation validates prerequisites, advances world time by the 耗日 and
    /// resolves success/failure atomically.
    Breakthrough,
    /// 闭关：批量推进世界 `days` 日（每日消耗一株灵草，世界生计照常结算）。
    /// 重要事件（寿命将尽、受伤、境界变化）会提前结束闭关。
    AdvanceWorld {
        days: u32,
    },
    /// 炼化一颗回气丹，闭关一日，获得三倍日修为。
    RefinePill,
    /// 在安全处休整一日，世界照常运行，不得修为。
    RestDay,
    /// 与身旁的传功弟子或散修遗刻交互。
    Sect {
        site: String,
        action: SectAction,
    },
    /// 研习功法秘籍（消耗背包中的 manual 物品，习得对应功法）。
    LearnTechnique {
        item: u64,
    },
    /// 切换当前修习的功法（须已习得）。
    SetTechnique {
        technique: String,
    },
    /// 与 NPC 交谈某个话题。
    Talk {
        npc: String,
        topic: String,
    },
    /// 请同地图、交互范围内的一位村民吃饭。
    InviteMeal {
        npc: String,
    },
    /// 在对应工位开工一份配方（材料与铜钱由模拟托管）。
    StartCraft {
        recipe: String,
    },
    /// 取消进行中的生产并全额返还托管材料与铜钱；已完工待领取时不可取消。
    CancelCraft,
    /// 在对应工位领取已完工的产物（背包不足则保留待领取）。
    ClaimCraft,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandEnvelope {
    pub id: CommandId,
    pub issuer: EntityId,
    pub payload: Command,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_json_roundtrip() {
        let c = Command::Cast {
            skill: "skill.sword.qingyuan".to_string(),
        };
        let s = serde_json::to_string(&c).unwrap();
        assert_eq!(s, r#"{"type":"cast","skill":"skill.sword.qingyuan"}"#);
        let back: Command = serde_json::from_str(&s).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn accessory_slot_kind_accepts_both_slots() {
        assert!(SlotKind::Accessory.accepts(EquipSlot::Accessory1));
        assert!(SlotKind::Accessory.accepts(EquipSlot::Accessory2));
        assert!(!SlotKind::Accessory.accepts(EquipSlot::Head));
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SectAction {
    Join,
    Donate,
    Study,
    Leave,
    Attack,
    Inscribe,
    TraceSword,
    Promote,
}
