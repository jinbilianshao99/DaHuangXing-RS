//! View DTOs: the read-only snapshot the simulation hands to the UI/bridge.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::character::{Attributes, Origin, SpiritualRoot};
use crate::command::EquipSlot;
use crate::geometry::{Pos, Vec2};
use crate::save::{Calendar, QuestState};

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ViewSnapshot {
    pub revision: u64,
    pub tick: u64,
    pub map: String,
    pub map_name: String,
    pub calendar: Calendar,
    pub calendar_text: String,
    pub player: PlayerView,
    pub entities: Vec<EntityView>,
    pub projectiles: Vec<ProjectileView>,
    pub drops: Vec<DropView>,
    pub skills: Vec<SkillView>,
    pub inventory: Vec<InventoryItemView>,
    pub equipment: Vec<EquipmentSlotView>,
    pub quests: Vec<QuestView>,
    pub interact: Option<InteractView>,
    pub flags: ViewFlags,
    /// 所有 NPC 的对话信息（位置见 entities）。
    #[serde(default)]
    pub npcs: Vec<NpcDialogView>,
    /// v0.6.0：工坊配方与当前托管任务。
    #[serde(default)]
    pub production: ProductionView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProductionView {
    pub recipes: Vec<RecipeView>,
    pub job: Option<CraftJobView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecipeView {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub station: String,
    pub station_label: String,
    pub copper_cost: u32,
    pub duration_ticks: u32,
    pub inputs: Vec<RecipeItemView>,
    pub outputs: Vec<RecipeItemView>,
    /// 背包中的材料与铜钱是否足够。
    pub has_materials: bool,
    /// 当前所在工位是否匹配。
    pub at_station: bool,
    /// 可开工（无其他任务、材料足、人在工位）。
    pub can_start: bool,
    pub block_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecipeItemView {
    pub item: String,
    pub name: String,
    pub qty: u32,
    pub owned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CraftJobView {
    pub recipe_id: String,
    pub name: String,
    pub station: String,
    pub station_label: String,
    pub started_tick: u64,
    pub ready_tick: u64,
    pub remaining_ticks: u32,
    pub progress_bp: i32,
    pub ready: bool,
    pub outputs: Vec<RecipeItemView>,
    /// 当前工位匹配，可在完工后领取。
    pub at_station: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PlayerView {
    pub id: u64,
    pub name: String,
    pub origin: String,
    pub origin_label: String,
    pub age: u32,
    pub spiritual_root: SpiritualRoot,
    pub spiritual_root_label: String,
    pub realm: String,
    pub realm_label: String,
    /// Cultivation detail for the HUD / cultivation panel.
    #[serde(default)]
    pub cultivation: CultivationView,
    /// Spirit stone counts [下品, 中品, 上品, 极品].
    #[serde(default)]
    pub spirit_stones: [u32; 4],
    /// 已习得与可习得的功法列表（M4）。
    #[serde(default)]
    pub techniques: Vec<TechniqueView>,
    #[serde(default)]
    pub active_technique: Option<String>,
    #[serde(default)]
    pub active_technique_name: Option<String>,
    pub attributes: Attributes,
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub shield: i32,
    pub max_shield: i32,
    pub attack: i32,
    pub defense: i32,
    pub crit_bp: i32,
    pub move_speed: i32,
    pub copper: u32,
    pub karma: i32,
    pub sin: i32,
    pub pos: Pos,
    pub facing: Vec2,
    pub aim: Vec2,
    pub dead: bool,
    pub meditating: bool,
    pub defending: bool,
    pub casting: Option<CastingView>,
    pub statuses: Vec<StatusView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CultivationView {
    pub realm: String,
    pub realm_label: String,
    pub stage: String,
    pub stage_label: String,
    /// Full label "炼气3层" etc.
    pub label: String,
    /// Progress points in thousandths and the threshold.
    pub points: i64,
    pub threshold: u64,
    /// 0..10000 progress fraction.
    pub progress_bp: i32,
    pub is_full: bool,
    /// Whether the next step is a formal breakthrough (冲关).
    pub needs_breakthrough: bool,
    /// Current environment multiplier (basis points) and where it comes from.
    pub env_bp: i32,
    pub env_label: String,
    /// Cultivation gained per real second at the current rate (for UI display).
    pub rate_per_second: i64,
    /// 当前地点、主修、灵根与悟性合算的每日收益（千分点）。
    pub daily_gain: i64,
    pub herb_count: u32,
    pub pill_count: u32,
    pub retreat_block: Option<String>,
    pub failure_loss_bp: i32,
    pub failure_years: u32,
    pub age_years: u32,
    pub age_minutes: u32,
    pub lifespan_years: u32,
    pub remaining_years: u32,
    pub can_breakthrough: bool,
    pub block_reason: Option<String>,
    /// Success chance of the current breakthrough in basis points (if applicable).
    pub breakthrough_chance_bp: i32,
    /// Material needed for the current breakthrough (def id), if any.
    pub breakthrough_material: Option<String>,
    pub breakthrough_material_name: Option<String>,
    pub breakthrough_material_owned: u32,
    pub breakthrough_days: u32,
    pub retreat_days_requested: u32,
    pub retreat_active: bool,
    /// M4：是否已修习功法（未修习则打坐不产修为）。
    #[serde(default)]
    pub has_technique: bool,
    #[serde(default)]
    pub technique_name: Option<String>,
    #[serde(default)]
    pub technique_grade_label: Option<String>,
    #[serde(default)]
    pub technique_max_realm_label: Option<String>,
    /// 当前功法是否足以完成下一次大境界冲关。
    #[serde(default)]
    pub technique_can_major: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TechniqueView {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub grade_label: String,
    pub required_realm_label: String,
    pub max_realm_label: String,
    pub rate_multiplier_bp: i32,
    pub requires_element: Option<String>,
    /// 当前熟练度档位下的主修战斗被动摘要（随熟练度缩放）。
    #[serde(default)]
    pub combat_summary: String,
    /// v0.7.0：累计熟练点（仅已习得功法可能非零）。
    #[serde(default)]
    pub proficiency: u64,
    /// 熟练度档位索引0..=4（入门/小成/大成/圆满/化境）。
    #[serde(default)]
    pub mastery_rank: u8,
    #[serde(default)]
    pub mastery_label: String,
    /// 下一档所需累计熟练点；化境为 null。
    #[serde(default)]
    pub mastery_next_threshold: Option<u64>,
    /// 当前档位到下一档的进度（基点0..=10000）；化境为10000。
    #[serde(default)]
    pub mastery_progress_bp: i32,
    /// 当前档位的被动倍率基点（10000=100%）。
    #[serde(default)]
    pub mastery_bonus_bp: i32,
    /// 当前档位对主修匹配神通的灵力消耗减免。
    #[serde(default)]
    pub mastery_cost_discount: i32,
    pub learned: bool,
    pub active: bool,
    /// 是否满足修习条件（境界/灵根）。
    pub can_learn: bool,
    pub block_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NpcTopicView {
    pub id: String,
    pub label: String,
    pub done: bool,
    pub available: bool,
    pub hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NpcDialogView {
    pub def_id: String,
    pub name: String,
    pub activity: String,
    pub greeting: String,
    pub topics: Vec<NpcTopicView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CastingView {
    pub skill: String,
    pub name: String,
    pub remaining_ticks: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StatusView {
    pub kind: String,
    pub label: String,
    pub remaining_ticks: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TelegraphView {
    pub kind: String,
    pub pos: Pos,
    pub radius: i32,
    pub ticks_left: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EntityView {
    pub id: u64,
    /// "enemy" | "npc" | "interactable"
    pub kind: String,
    pub def_id: String,
    pub name: String,
    pub pos: Pos,
    pub radius: i32,
    pub hp: i32,
    pub max_hp: i32,
    pub state: String,
    pub is_boss: bool,
    pub element: Option<String>,
    pub statuses: Vec<StatusView>,
    pub telegraph: Option<TelegraphView>,
    pub interact_kind: Option<String>,
    pub label: String,
    pub hidden: bool,
    /// NPC 当前活动（其余实体为 None）。
    #[serde(default)]
    pub activity: Option<String>,
    /// 敌人身上的五行灵印（M2）；其他实体为 None。
    #[serde(default)]
    pub mark: Option<ElementMarkView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ElementMarkView {
    pub element: String,
    pub label: String,
    pub remaining_ticks: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProjectileView {
    pub id: u64,
    pub owner: u64,
    pub skill: String,
    pub pos: Pos,
    pub radius: i32,
    pub element: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DropView {
    pub id: u64,
    pub def_id: String,
    pub name: String,
    pub quantity: u32,
    pub pos: Pos,
    pub rarity: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SkillView {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub hotkey: String,
    pub mana_cost: i32,
    pub cooldown_ticks: u32,
    pub cooldown_remaining: u32,
    pub ready: bool,
    pub element: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StatBonusesView {
    pub attack: i32,
    pub defense: i32,
    pub max_hp: i32,
    pub max_mp: i32,
    pub move_speed: i32,
    pub crit_bp: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InventoryItemView {
    pub instance_id: u64,
    pub def_id: String,
    pub name: String,
    pub desc: String,
    /// "equipment" | "consumable" | "material"
    pub kind: String,
    pub slot: Option<EquipSlot>,
    pub slot_label: Option<String>,
    pub rarity: String,
    pub quantity: u32,
    pub equipped: bool,
    pub bonuses: StatBonusesView,
    pub use_text: Option<String>,
    pub value: u32,
    /// 秘籍所传授的功法 id（kind = manual 时存在）。
    #[serde(default)]
    pub teaches: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EquipmentSlotView {
    pub slot: EquipSlot,
    pub label: String,
    pub item: Option<InventoryItemView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ObjectiveView {
    pub text: String,
    pub current: u32,
    pub target: u32,
    pub done: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QuestView {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub state: QuestState,
    pub objectives: Vec<ObjectiveView>,
    pub reward_text: String,
    pub can_accept: bool,
    pub can_claim: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct InteractView {
    pub kind: String,
    pub target: String,
    pub label: String,
    pub prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ViewFlags {
    pub in_combat: bool,
    pub near_board: bool,
    pub boss_alive: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TileInfo {
    pub kind: String,
    pub blocked: bool,
}

/// Terrain snapshot for the renderer; sent once per map change.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MapView {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub tile_size_px: u32,
    pub tiles: Vec<String>,
    pub legend: BTreeMap<String, TileInfo>,
}

/// Character creation defaults shown by the UI.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CreationOptions {
    pub origins: Vec<OriginOption>,
    pub attribute_min: i32,
    pub attribute_max: i32,
    pub attribute_base: i32,
    pub creation_pool: i32,
    pub age_min: u32,
    pub age_max: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct OriginOption {
    pub id: String,
    pub label: String,
    pub desc: String,
    pub copper: u32,
}

pub fn origin_options() -> CreationOptions {
    CreationOptions {
        origins: Origin::ALL
            .iter()
            .map(|o| OriginOption {
                id: o.id().to_string(),
                label: o.label_zh().to_string(),
                desc: o.desc_zh().to_string(),
                copper: o.starting_copper(),
            })
            .collect(),
        attribute_min: crate::character::ATTRIBUTE_MIN,
        attribute_max: crate::character::ATTRIBUTE_MAX,
        attribute_base: crate::character::ATTRIBUTE_BASE,
        creation_pool: crate::character::CREATION_POOL,
        age_min: crate::character::AGE_MIN,
        age_max: crate::character::AGE_MAX,
    }
}
