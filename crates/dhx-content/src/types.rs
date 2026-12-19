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
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Poison,
    Burn,
}

impl StatusKind {
    pub const fn id(self) -> &'static str {
        match self {
            StatusKind::Poison => "poison",
            StatusKind::Burn => "burn",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            StatusKind::Poison => "中毒",
            StatusKind::Burn => "灼烧",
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
}

impl ItemKind {
    pub const fn id(self) -> &'static str {
        match self {
            ItemKind::Equipment => "equipment",
            ItemKind::Consumable => "consumable",
            ItemKind::Material => "material",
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
    Heal { hp: i32 },
    RestoreMana { mp: i32 },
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
    pub text: String,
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
        }
    }

    pub const fn is_blocked(self) -> bool {
        matches!(
            self,
            TileKind::Water | TileKind::Tree | TileKind::Rock | TileKind::Wall
        )
    }
}

/// Cultivation tuning (cultivation.toml): rate/breakthrough rules.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct CultivationRules {
    /// Base cultivation points per real second while meditating at a normal place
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
