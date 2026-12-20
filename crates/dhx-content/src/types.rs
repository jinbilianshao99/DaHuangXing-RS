//! Content definition types (schema_version = 1).

use std::collections::BTreeMap;

use dhx_model::Element;
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;

fn default_mult() -> i32 {
    10_000
}

fn default_tile_px() -> u32 {
    32
}

fn default_one() -> u32 {
    1
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SkillDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub hotkey: String,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default)]
    pub mana_cost: i32,
    pub cooldown_ticks: u32,
    pub windup_ticks: u32,
    #[serde(default)]
    pub recovery_ticks: u32,
    #[serde(default = "default_mult")]
    pub damage_multiplier_bp: i32,
    pub effect: SkillEffect,
    #[serde(default)]
    pub status: Option<StatusApplication>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillEffect {
    Melee {
        range: i32,
        arc_deg: i32,
    },
    Projectile {
        speed: i32,
        lifetime_ticks: u32,
        radius: i32,
        #[serde(default)]
        aoe_radius: i32,
    },
    Shield {
        base: i32,
        spirit_bp: i32,
        duration_ticks: u32,
    },
    Dash {
        distance: i32,
        ticks: u32,
    },
    /// 贯日剑气：沿瞄准方向瞬发直线伤害，命中路径上所有可见敌人，遇墙即止。
    Beam {
        range: i32,
        width: i32,
    },
    /// 回春：回复自身气血并驱散持续伤害/减速状态。
    Heal {
        base: i32,
        spirit_bp: i32,
    },
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Poison,
    Burn,
    /// 寒滞：降低敌人移动速度，不造成持续伤害。
    Chill,
}

impl StatusKind {
    pub const fn id(self) -> &'static str {
        match self {
            StatusKind::Poison => "poison",
            StatusKind::Burn => "burn",
            StatusKind::Chill => "chill",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            StatusKind::Poison => "中毒",
            StatusKind::Burn => "灼烧",
            StatusKind::Chill => "寒滞",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub struct StatusApplication {
    pub kind: StatusKind,
    pub chance_bp: u32,
    pub damage_per_sec: i32,
    pub duration_ticks: u32,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    #[default]
    Equipment,
    Consumable,
    Material,
    /// 功法秘籍：使用后习得对应功法。
    Manual,
}

impl ItemKind {
    pub const fn id(self) -> &'static str {
        match self {
            ItemKind::Equipment => "equipment",
            ItemKind::Consumable => "consumable",
            ItemKind::Material => "material",
            ItemKind::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    #[default]
    Common,
    Uncommon,
    Rare,
}

impl Rarity {
    pub const fn id(self) -> &'static str {
        match self {
            Rarity::Common => "common",
            Rarity::Uncommon => "uncommon",
            Rarity::Rare => "rare",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Rarity::Common => "凡品",
            Rarity::Uncommon => "良品",
            Rarity::Rare => "珍品",
        }
    }
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
pub struct StatBonuses {
    #[serde(default)]
    pub attack: i32,
    #[serde(default)]
    pub defense: i32,
    #[serde(default)]
    pub max_hp: i32,
    #[serde(default)]
    pub max_mp: i32,
    #[serde(default)]
    pub move_speed: i32,
    #[serde(default)]
    pub crit_bp: i32,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UseEffect {
    Heal {
        hp: i32,
    },
    RestoreMana {
        mp: i32,
    },
    /// 同时回复气血与灵力（任一未满即可服用，已满项不浪费上限）。
    RestoreBoth {
        hp: i32,
        mp: i32,
    },
}

/// 生产工位类别（recipes.toml）。
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StationKind {
    /// 药铺丹炉。
    AlchemyFurnace,
    /// 铁匠铺锻炉。
    Forge,
}

impl StationKind {
    pub const fn id(self) -> &'static str {
        match self {
            StationKind::AlchemyFurnace => "alchemy_furnace",
            StationKind::Forge => "forge",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            StationKind::AlchemyFurnace => "丹炉",
            StationKind::Forge => "锻炉",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct RecipeIO {
    pub item: String,
    pub qty: u32,
}

/// 共享配方执行器（炼丹/炼器）的静态定义。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct RecipeDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub station: StationKind,
    /// 开工时托管并消耗的铜钱。
    #[serde(default)]
    pub copper: u32,
    /// 完工所需固定 tick（60 tick = 1 秒）。
    pub duration_ticks: u32,
    pub inputs: Vec<RecipeIO>,
    pub outputs: Vec<RecipeIO>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RecipeFile {
    pub schema_version: u32,
    pub recipes: Vec<RecipeDef>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub kind: ItemKind,
    #[serde(default)]
    pub slot: Option<dhx_model::command::SlotKind>,
    #[serde(default)]
    pub rarity: Rarity,
    pub max_stack: u32,
    #[serde(default)]
    pub value: u32,
    #[serde(default)]
    pub bonuses: StatBonuses,
    #[serde(default)]
    pub element: Option<Element>,
    #[serde(default)]
    pub use_effect: Option<UseEffect>,
    #[serde(default)]
    pub icon: String,
    /// 功法秘籍所传授的功法 id（kind = manual 时必填）。
    #[serde(default)]
    pub teaches: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EnemyKind {
    Melee,
    Ranged,
    Ambusher,
    Boss,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct LootEntry {
    pub item: String,
    #[serde(default = "default_one")]
    pub min: u32,
    #[serde(default = "default_one")]
    pub max: u32,
    pub chance_bp: u32,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub struct BossSlam {
    pub cooldown_ticks: u32,
    pub windup_ticks: u32,
    pub radius: i32,
    pub damage_multiplier_bp: i32,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
pub struct BossCharge {
    pub cooldown_ticks: u32,
    pub windup_ticks: u32,
    pub speed: i32,
    pub max_ticks: u32,
    pub damage_multiplier_bp: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct BossSummon {
    pub hp_bp: u32,
    pub enemy: String,
    pub count: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct EnemyDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub kind: EnemyKind,
    pub element: Element,
    pub max_hp: i32,
    pub attack: i32,
    pub defense: i32,
    pub move_speed: i32,
    pub radius: i32,
    pub aggro_radius: i32,
    pub attack_range: i32,
    pub attack_cooldown_ticks: u32,
    pub windup_ticks: u32,
    #[serde(default)]
    pub recovery_ticks: u32,
    #[serde(default = "default_mult")]
    pub damage_multiplier_bp: i32,
    #[serde(default)]
    pub projectile_speed: Option<i32>,
    #[serde(default)]
    pub projectile_lifetime_ticks: Option<u32>,
    #[serde(default)]
    pub projectile_radius: Option<i32>,
    #[serde(default)]
    pub keep_distance: Option<i32>,
    #[serde(default)]
    pub ambush_radius: Option<i32>,
    #[serde(default)]
    pub status: Option<StatusApplication>,
    #[serde(default)]
    pub loot: Vec<LootEntry>,
    #[serde(default)]
    pub copper: u32,
    #[serde(default)]
    pub karma_reward: i32,
    #[serde(default)]
    pub sin_reward: i32,
    #[serde(default)]
    pub boss_phase2_hp_bp: Option<u32>,
    #[serde(default)]
    pub boss_slam: Option<BossSlam>,
    #[serde(default)]
    pub boss_charge: Option<BossCharge>,
    #[serde(default)]
    pub boss_summon: Option<BossSummon>,
    #[serde(default)]
    pub sprite: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ItemStackDef {
    pub item: String,
    pub quantity: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq, Default)]
pub struct QuestReward {
    #[serde(default)]
    pub copper: u32,
    #[serde(default)]
    pub items: Vec<ItemStackDef>,
    #[serde(default)]
    pub karma: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum QuestObjective {
    Defeat {
        enemy: String,
        count: u32,
        text: String,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct QuestDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub objectives: Vec<QuestObjective>,
    #[serde(default)]
    pub reward: QuestReward,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    pub pos: [i32; 2],
    #[serde(default)]
    pub dialogue: Vec<String>,
    #[serde(default)]
    pub sprite: String,
    /// 打开对话时的招呼语（为空则用 dialogue 第一句）。
    #[serde(default)]
    pub greeting: String,
    /// 日常行动路线：按序走到各点做事，停留 duration_secs 秒后去下一点（为空则原地不动）。
    #[serde(default)]
    pub routine: Vec<RoutineStop>,
    /// 可询问的话题（点击后产生回应，可附带一次性赠礼/交换）。
    #[serde(default)]
    pub topics: Vec<NpcTopic>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct RoutineStop {
    pub pos: [i32; 2],
    #[serde(default)]
    pub activity: String,
    #[serde(default = "default_routine_duration")]
    pub duration_secs: u32,
}

fn default_routine_duration() -> u32 {
    20
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct NpcTopic {
    pub id: String,
    pub label: String,
    pub text: String,
    /// 话题只能触发一次（如赠礼）。
    #[serde(default)]
    pub once: bool,
    /// 触发时消耗/需要背包中的物品（交换/条件）。
    #[serde(default)]
    pub require_item: Option<String>,
    #[serde(default = "default_one")]
    pub require_qty: u32,
    /// 触发时赠予的物品。
    #[serde(default)]
    pub give_item: Option<String>,
    #[serde(default = "default_one")]
    pub give_qty: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct InteractableDef {
    pub id: String,
    /// "bounty_board" | "portal"
    pub kind: String,
    pub label: String,
    pub pos: [i32; 2],
    #[serde(default)]
    pub target_map: Option<String>,
    #[serde(default)]
    pub target_pos: Option<[i32; 2]>,
    #[serde(default)]
    pub harvest: Option<HarvestDef>,
    #[serde(default)]
    pub text: String,
}

/// 有限采集点的单次产出和再生间隔（世界分钟）。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HarvestDef {
    pub item: String,
    pub qty: u32,
    pub regrow_minutes: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct EnemySpawnDef {
    /// Stable domain entity id; used for dead-enemy persistence.
    pub id: u64,
    pub enemy: String,
    pub pos: [i32; 2],
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct MapDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub width: u32,
    pub height: u32,
    #[serde(default = "default_tile_px")]
    pub tile_size_px: u32,
    /// legend char -> tile kind id
    pub legend: BTreeMap<String, String>,
    /// height rows, each with `width` chars from the legend
    pub tiles: Vec<String>,
    /// player spawn tile
    pub spawn: [i32; 2],
    #[serde(default)]
    pub npcs: Vec<NpcDef>,
    #[serde(default)]
    pub interactables: Vec<InteractableDef>,
    #[serde(default)]
    pub enemies: Vec<EnemySpawnDef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TileKind {
    Grass,
    DarkGrass,
    Path,
    Water,
    Tree,
    Rock,
    Wall,
    Floor,
    Bridge,
    // ---- 村庄/室内扩展（v0.3.0）----
    Flower,
    StoneFloor,
    WoodFloor,
    Rug,
    Roof,
    Fence,
    Well,
    Bed,
    Table,
    Chair,
    Cabinet,
    Bookshelf,
    Stove,
    Barrel,
    Crate,
    Pot,
    Window,
    Counter,
    Herbs,
}

impl TileKind {
    pub fn from_id(s: &str) -> Option<TileKind> {
        match s {
            "grass" => Some(TileKind::Grass),
            "dark_grass" => Some(TileKind::DarkGrass),
            "path" => Some(TileKind::Path),
            "water" => Some(TileKind::Water),
            "tree" => Some(TileKind::Tree),
            "rock" => Some(TileKind::Rock),
            "wall" => Some(TileKind::Wall),
            "floor" => Some(TileKind::Floor),
            "bridge" => Some(TileKind::Bridge),
            "flower" => Some(TileKind::Flower),
            "stone_floor" => Some(TileKind::StoneFloor),
            "wood_floor" => Some(TileKind::WoodFloor),
            "rug" => Some(TileKind::Rug),
            "roof" => Some(TileKind::Roof),
            "fence" => Some(TileKind::Fence),
            "well" => Some(TileKind::Well),
            "bed" => Some(TileKind::Bed),
            "table" => Some(TileKind::Table),
            "chair" => Some(TileKind::Chair),
            "cabinet" => Some(TileKind::Cabinet),
            "bookshelf" => Some(TileKind::Bookshelf),
            "stove" => Some(TileKind::Stove),
            "barrel" => Some(TileKind::Barrel),
            "crate" => Some(TileKind::Crate),
            "pot" => Some(TileKind::Pot),
            "window" => Some(TileKind::Window),
            "counter" => Some(TileKind::Counter),
            "herbs" => Some(TileKind::Herbs),
            _ => None,
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            TileKind::Grass => "grass",
            TileKind::DarkGrass => "dark_grass",
            TileKind::Path => "path",
            TileKind::Water => "water",
            TileKind::Tree => "tree",
            TileKind::Rock => "rock",
            TileKind::Wall => "wall",
            TileKind::Floor => "floor",
            TileKind::Bridge => "bridge",
            TileKind::Flower => "flower",
            TileKind::StoneFloor => "stone_floor",
            TileKind::WoodFloor => "wood_floor",
            TileKind::Rug => "rug",
            TileKind::Roof => "roof",
            TileKind::Fence => "fence",
            TileKind::Well => "well",
            TileKind::Bed => "bed",
            TileKind::Table => "table",
            TileKind::Chair => "chair",
            TileKind::Cabinet => "cabinet",
            TileKind::Bookshelf => "bookshelf",
            TileKind::Stove => "stove",
            TileKind::Barrel => "barrel",
            TileKind::Crate => "crate",
            TileKind::Pot => "pot",
            TileKind::Window => "window",
            TileKind::Counter => "counter",
            TileKind::Herbs => "herbs",
        }
    }

    pub const fn is_blocked(self) -> bool {
        matches!(
            self,
            TileKind::Water
                | TileKind::Tree
                | TileKind::Rock
                | TileKind::Wall
                | TileKind::Roof
                | TileKind::Fence
                | TileKind::Well
                | TileKind::Bed
                | TileKind::Table
                | TileKind::Chair
                | TileKind::Cabinet
                | TileKind::Bookshelf
                | TileKind::Stove
                | TileKind::Barrel
                | TileKind::Crate
                | TileKind::Pot
                | TileKind::Window
                | TileKind::Counter
        )
    }
}

/// 功法品阶。
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TechniqueGrade {
    /// 凡品（入门）
    Mortal,
    /// 黄品
    Yellow,
    /// 玄品
    Mystic,
    /// 地品
    Earth,
    /// 天品
    Heaven,
}

impl TechniqueGrade {
    pub const fn label_zh(self) -> &'static str {
        match self {
            TechniqueGrade::Mortal => "凡品",
            TechniqueGrade::Yellow => "黄品",
            TechniqueGrade::Mystic => "玄品",
            TechniqueGrade::Earth => "地品",
            TechniqueGrade::Heaven => "天品",
        }
    }
}

/// 主修功法提供的战斗被动（仅在作为当前主修功法时生效）。
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
pub struct TechniqueCombat {
    #[serde(default)]
    pub max_hp: i32,
    #[serde(default)]
    pub max_mp: i32,
    #[serde(default)]
    pub attack: i32,
    #[serde(default)]
    pub defense: i32,
    /// 与功法所需灵根同元素的直接伤害加成（基点）。
    #[serde(default)]
    pub element_damage_bp: i32,
    /// 回春诀治疗量加成（基点）。
    #[serde(default)]
    pub heal_bonus_bp: i32,
    /// 灵盾术护盾量加成（基点）。
    #[serde(default)]
    pub shield_bonus_bp: i32,
}

impl TechniqueCombat {
    pub fn is_empty(&self) -> bool {
        self.max_hp == 0
            && self.max_mp == 0
            && self.attack == 0
            && self.defense == 0
            && self.element_damage_bp == 0
            && self.heal_bonus_bp == 0
            && self.shield_bonus_bp == 0
    }

    pub fn summary_zh(&self, element: Option<Element>) -> String {
        fn pct(bp: i32) -> String {
            if bp % 100 == 0 {
                format!("{}%", bp / 100)
            } else {
                format!("{:.1}%", f64::from(bp) / 100.0)
            }
        }
        let mut parts = Vec::new();
        if self.max_hp != 0 {
            parts.push(format!("气血上限{:+}", self.max_hp));
        }
        if self.max_mp != 0 {
            parts.push(format!("灵力上限{:+}", self.max_mp));
        }
        if self.attack != 0 {
            parts.push(format!("攻击{:+}", self.attack));
        }
        if self.defense != 0 {
            parts.push(format!("防御{:+}", self.defense));
        }
        if self.element_damage_bp != 0 {
            let label = element.map(Element::label_zh).unwrap_or("无属性");
            parts.push(format!("{label}系直接伤害+{}", pct(self.element_damage_bp)));
        }
        if self.heal_bonus_bp != 0 {
            parts.push(format!("回春治疗+{}", pct(self.heal_bonus_bp)));
        }
        if self.shield_bonus_bp != 0 {
            parts.push(format!("灵盾护盾+{}", pct(self.shield_bonus_bp)));
        }
        if parts.is_empty() {
            "无战斗加成".to_string()
        } else {
            parts.join(" · ")
        }
    }
}

/// 功法（心法）：决定能否修炼、修炼速度、可突破到的最高境界，并在主修时提供战斗被动。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct TechniqueDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub desc: String,
    pub grade: TechniqueGrade,
    /// 修习所需的最低境界。
    pub required_realm: dhx_model::Realm,
    /// 此功法可修到的最高境界（可冲关进入的最高大境界）。
    pub max_realm: dhx_model::Realm,
    /// 修炼速度倍率（基点，10000 = 1.0）。
    pub rate_multiplier_bp: i32,
    /// 需要的灵根元素（任意一个匹配即可；None 表示不限）。
    #[serde(default)]
    pub requires_element: Option<Element>,
    /// 主修时的战斗被动；旧数据缺省为全零（无战斗加成）。
    #[serde(default)]
    pub combat: TechniqueCombat,
}

/// 功法熟练度全局规则（techniques.toml 的 [proficiency]）：五档境界、被动缩放与同系耗蓝减免。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ProficiencyRules {
    /// 五档累计熟练点门槛：入门/小成/大成/圆满/化境，首项必须0且严格递增。
    #[serde(default = "default_mastery_thresholds")]
    pub thresholds: [u64; 5],
    /// 各档被动效果倍率（基点，10000=100%）。
    #[serde(default = "default_mastery_passive_bp")]
    pub passive_bp: [i32; 5],
    /// 各档对主修匹配神通的灵力消耗减免（点，最终不低于0）。
    #[serde(default = "default_mastery_discount")]
    pub cost_discount: [i32; 5],
    /// 每次打坐满1秒（60 tick）获得的熟练点。
    #[serde(default = "default_mastery_meditation_gain")]
    pub meditation_gain: u64,
    /// 每次主修匹配元素神通成功结算获得的熟练点。
    #[serde(default = "default_mastery_cast_gain")]
    pub cast_gain: u64,
}

fn default_mastery_thresholds() -> [u64; 5] {
    [0, 60, 180, 420, 840]
}
fn default_mastery_passive_bp() -> [i32; 5] {
    [10_000, 11_000, 12_000, 13_000, 15_000]
}
fn default_mastery_discount() -> [i32; 5] {
    [0, 1, 2, 3, 4]
}
fn default_mastery_meditation_gain() -> u64 {
    1
}
fn default_mastery_cast_gain() -> u64 {
    2
}

impl Default for ProficiencyRules {
    fn default() -> Self {
        Self {
            thresholds: default_mastery_thresholds(),
            passive_bp: default_mastery_passive_bp(),
            cost_discount: default_mastery_discount(),
            meditation_gain: default_mastery_meditation_gain(),
            cast_gain: default_mastery_cast_gain(),
        }
    }
}

impl ProficiencyRules {
    pub const LABELS: [&'static str; 5] = ["入门", "小成", "大成", "圆满", "化境"];
    /// 最高档门槛，也是熟练点封顶值。
    pub fn cap(&self) -> u64 {
        self.thresholds[4]
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct TechniqueFile {
    pub schema_version: u32,
    pub techniques: Vec<TechniqueDef>,
    #[serde(default)]
    pub proficiency: ProficiencyRules,
}

/// Cultivation tuning (cultivation.toml): rate/breakthrough rules.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct CultivationRules {
    /// Base cultivation per refinement unit (60 units per retreat day)
    /// (thousandths; 1000 = 1.0 point/s).
    pub base_rate_per_second: i64,
    /// Multiplier for meditating in a QuietSpot (basis points).
    pub quiet_spot_bp: i32,
    /// A breakthrough attempt's base success chance (basis points).
    pub breakthrough_base_bp: i32,
    /// Bonus per point of 悟性 (comprehension) weight: chance += comprehension * weight.
    pub comprehension_weight_bp: i32,
    /// Bonus from 灵根: single element.
    pub root_single_bp: i32,
    /// Bonus from 灵根: dual element.
    pub root_dual_bp: i32,
    /// Bonus from 灵根: heavenly.
    pub root_heavenly_bp: i32,
    /// Failure penalty: points lost as a fraction of threshold (basis points).
    pub fail_points_loss_bp: i32,
    /// Failure penalty: lifespan lost (years).
    pub fail_lifespan_loss_years: u32,
    /// Days consumed by a major-realm breakthrough attempt (冲关).
    pub breakthrough_days: u32,
    /// Thresholds per step (points, thousandths).
    pub mortal_threshold: u64,
    pub qi_layer_threshold: u64,
    pub big_realm_threshold: u64,
    pub high_realm_threshold: u64,
    /// Each major realm breakthrough requires this item (def id), if any.
    #[serde(default)]
    pub breakthrough_material: Option<String>,
    /// Base lifespan years per realm override (index 0..=5: 凡人..化神); empty = design defaults.
    #[serde(default)]
    pub lifespan_years: Vec<u32>,
}

impl Default for CultivationRules {
    fn default() -> Self {
        Self {
            base_rate_per_second: 1200,
            quiet_spot_bp: 15_000,
            breakthrough_base_bp: 6500,
            comprehension_weight_bp: 20,
            root_single_bp: 800,
            root_dual_bp: 300,
            root_heavenly_bp: 1500,
            fail_points_loss_bp: 5000,
            fail_lifespan_loss_years: 2,
            breakthrough_days: 14,
            mortal_threshold: 30_000,
            qi_layer_threshold: 40_000,
            big_realm_threshold: 120_000,
            high_realm_threshold: 360_000,
            breakthrough_material: None,
            lifespan_years: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CultivationFile {
    pub schema_version: u32,
    pub rules: CultivationRules,
    /// Named places where cultivation is faster. "map" and "pos"/"radius_tiles" position it.
    #[serde(default)]
    pub spirit_veins: Vec<dhx_model::SpiritVein>,
    /// Quiet spots (打坐点): npc-style interactable ids that also grant quiet_spot_bp.
    #[serde(default)]
    pub quiet_spots: Vec<QuietSpotDef>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct QuietSpotDef {
    pub map: String,
    pub pos: [i32; 2],
    pub radius_tiles: i32,
    pub name: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SkillFile {
    pub schema_version: u32,
    pub skills: Vec<SkillDef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ItemFile {
    pub schema_version: u32,
    pub items: Vec<ItemDef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct EnemyFile {
    pub schema_version: u32,
    pub enemies: Vec<EnemyDef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct QuestFile {
    pub schema_version: u32,
    pub quests: Vec<QuestDef>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MapFile {
    pub schema_version: u32,
    pub maps: Vec<MapDef>,
}
