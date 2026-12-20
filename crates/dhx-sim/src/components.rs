//! ECS components and resources owned by the authoritative simulation.
//!
//! ECS `Entity` values are temporary handles; every persistent object also carries
//! a `DomainEntity(u64)` id that survives map changes and save/load.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use dhx_content::ContentRegistry;
use dhx_content::types::{EnemyKind, NpcTopic, RoutineStop, StatusKind, TileKind};
use dhx_model::character::{Attributes, Origin, SpiritualRoot};
use dhx_model::command::CommandEnvelope;
use dhx_model::cultivation::Cultivation;
use dhx_model::element::Element;
use dhx_model::event::DomainEvent;
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::realm::Realm;
use dhx_model::save::{CraftJobSave, DropSave, Equipment, ItemInstance, KarmaEntry, QuestState};

// ---------------------------------------------------------------------------
// Components
// ---------------------------------------------------------------------------

#[derive(Component, Clone, Copy, Debug)]
pub struct DomainEntity(pub u64);

#[derive(Component, Clone, Copy, Debug)]
pub struct Position(pub Pos);

#[derive(Component, Clone, Copy, Debug)]
pub struct Facing(pub Vec2);

#[derive(Component, Clone, Copy, Debug)]
pub struct Vitals {
    pub hp: i32,
    pub max_hp: i32,
    pub mp: i32,
    pub max_mp: i32,
    pub shield: i32,
    pub shield_expires_tick: u64,
}

#[derive(Component, Clone, Copy, Debug)]
pub struct CombatStats {
    pub attack: i32,
    pub defense: i32,
    pub crit_bp: i32,
    pub move_speed: i32,
}

#[derive(Component, Debug)]
pub struct PlayerTag;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiState {
    Idle,
    Chase,
    Windup,
    Charging,
    Recover,
}

impl AiState {
    pub const fn id(self) -> &'static str {
        match self {
            AiState::Idle => "idle",
            AiState::Chase => "chase",
            AiState::Windup => "windup",
            AiState::Charging => "charging",
            AiState::Recover => "recover",
        }
    }
}

#[derive(Debug, Clone)]
pub enum PendingAttack {
    Melee {
        hit_at: u64,
        range: i32,
        mult_bp: i32,
    },
    Ranged {
        hit_at: u64,
        dir: Vec2,
    },
    Slam {
        hit_at: u64,
        pos: Pos,
        radius: i32,
        mult_bp: i32,
    },
    Charge {
        hit_at: u64,
        dir: Vec2,
        mult_bp: i32,
    },
}

#[derive(Debug, Clone)]
pub struct StatusInstance {
    pub kind: StatusKind,
    pub damage_per_sec: i32,
    pub expires_tick: u64,
    pub next_tick: u64,
    pub source_is_player: bool,
}

/// 五行灵印：玩家以某元素命中后留在敌人身上的短暂标记，供后续技能触发连携。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementMark {
    pub element: Element,
    pub expires_tick: u64,
}

#[derive(Component, Debug, Clone)]
pub struct Enemy {
    pub def_id: String,
    pub kind: EnemyKind,
    pub state: AiState,
    pub aggro: bool,
    pub hidden: bool,
    pub next_attack_tick: u64,
    pub recovery_end_tick: u64,
    pub pending: Option<PendingAttack>,
    pub charge_dir: Vec2,
    pub charge_until_tick: u64,
    pub charge_hit: bool,
    pub charge_mult_bp: i32,
    pub next_slam_tick: u64,
    pub next_charge_tick: u64,
    pub phase: u8,
    pub summoned: bool,
    pub statuses: Vec<StatusInstance>,
    /// 最近的元素灵印（M2）；过期后由伤害结算与视图忽略。
    pub mark: Option<ElementMark>,
}

#[derive(Component, Debug, Clone)]
pub struct Npc {
    pub def_id: String,
    pub name: String,
    pub dialogue: Vec<String>,
    pub sprite: String,
    pub greeting: String,
    pub routine: Vec<RoutineStop>,
    pub topics: Vec<NpcTopic>,
    pub current_stop: usize,
    pub wait_until_tick: u64,
    pub activity: String,
}

#[derive(Component, Debug)]
pub struct Interactable {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub text: String,
    pub target_map: Option<String>,
    pub target_pos: Option<[i32; 2]>,
}

#[derive(Component, Debug, Clone)]
pub struct Projectile {
    pub owner: u64,
    pub owner_is_player: bool,
    pub skill_id: String,
    pub element: Option<dhx_model::Element>,
    pub multiplier_bp: i32,
    pub affinity_bp: i32,
    pub dir: Vec2,
    pub radius: i32,
    pub aoe_radius: i32,
    pub expires_tick: u64,
    pub remaining_hits: u32,
    pub status: Option<dhx_content::types::StatusApplication>,
    pub hit: Vec<u64>,
    /// Attack power of the owner captured at launch time.
    pub attack: i32,
}

/// Marks a ground drop entity; the authoritative record lives in `DropRegistry`.
#[derive(Component, Debug)]
pub struct DropTag;

// ---------------------------------------------------------------------------
// Resources
// ---------------------------------------------------------------------------

#[derive(Resource, Clone)]
pub struct RegistryRes(pub Arc<ContentRegistry>);

#[derive(Resource, Debug, Clone, Copy)]
pub struct ClockRes {
    pub tick: u64,
    pub world_minute: u64,
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct WorldSeedRes(pub u64);

#[derive(Resource, Debug, Clone, Copy)]
pub struct IdAlloc {
    pub next_entity: u64,
}

#[derive(Resource, Debug, Default)]
pub struct EventBus {
    pub events: VecDeque<DomainEvent>,
    pub next_id: u64,
    pub overflow_dropped: u64,
}

pub const EVENT_BUFFER_LIMIT: usize = 4096;

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct InputState {
    pub move_dx: i32,
    pub move_dy: i32,
}

#[derive(Resource, Debug, Default)]
pub struct PendingCommands {
    pub queue: VecDeque<CommandEnvelope>,
    pub next_id: u64,
}

pub const COMMAND_QUEUE_LIMIT: usize = 256;

#[derive(Debug, Clone)]
pub struct CastState {
    pub skill_id: String,
    pub started_tick: u64,
    pub windup_end: u64,
    pub recovery_end: u64,
    pub aim: Vec2,
    pub resolved: bool,
}

#[derive(Debug, Clone)]
pub struct DashState {
    pub dir: Vec2,
    pub ticks_left: u32,
    pub per_tick: i32,
}

#[derive(Resource, Debug, Clone)]
pub struct PlayerData {
    pub name: String,
    pub origin: Origin,
    pub age: u32,
    pub spiritual_root: SpiritualRoot,
    pub attributes: Attributes,
    pub realm: Realm,
    pub copper: u32,
    pub karma: i32,
    pub sin: i32,
    pub inventory: Vec<ItemInstance>,
    pub equipment: Equipment,
    pub next_item_id: u64,
    pub defending: bool,
    pub meditating: bool,
    pub cast: Option<CastState>,
    pub cooldowns: std::collections::BTreeMap<String, u64>,
    pub dash: Option<DashState>,
    pub statuses: Vec<StatusInstance>,
    pub aim: Vec2,
    pub facing: Vec2,
    /// M3: cultivation state (realm/stage/points/lifespan/age).
    pub cultivation: Cultivation,
    /// M3: spirit stones [下品, 中品, 上品, 极品].
    pub spirit_stones: [u32; 4],
    /// M3: active retreat (闭关) request: days requested (0 = none).
    pub retreat_days: u32,
    /// M3: days already processed in the current retreat.
    pub retreat_days_done: u32,
    /// M4: learned technique ids.
    pub learned_techniques: Vec<String>,
    /// M4: currently active technique id.
    pub active_technique: Option<String>,
    /// M4: triggered one-shot NPC topics ("npc_id:topic_id").
    pub topic_flags: Vec<String>,
    /// v0.6.0: escrowed production job (at most one at a time).
    pub craft_job: Option<CraftJobSave>,
    /// v0.7.0: accumulated mastery points per learned technique id.
    pub technique_proficiency: std::collections::BTreeMap<String, u64>,
}

#[derive(Resource, Debug, Clone, Copy)]
pub struct PlayerEntity(pub Entity);

#[derive(Debug, Clone)]
pub struct QuestRuntime {
    pub id: String,
    pub state: QuestState,
    pub progress: Vec<u32>,
}

#[derive(Resource, Debug, Default)]
pub struct QuestLog {
    pub quests: Vec<QuestRuntime>,
}

#[derive(Resource, Debug, Default)]
pub struct KarmaLog {
    pub ledger: Vec<KarmaEntry>,
}

/// M3: history of breakthrough attempts (persisted).
#[derive(Resource, Debug, Default)]
pub struct CultivationLog {
    pub records: Vec<dhx_model::cultivation::BreakthroughRecord>,
}

#[derive(Resource, Debug, Default)]
pub struct DeadEnemies {
    pub ids: HashSet<u64>,
}
#[derive(Resource, Debug, Default)]
pub struct DropRegistry {
    pub drops: HashMap<u64, DropSave>,
}

#[derive(Resource, Debug)]
pub struct CurrentMap {
    pub id: String,
    pub grid: Vec<Vec<TileKind>>,
    pub width: i32,
    pub height: i32,
}

#[derive(Resource, Debug, Default, Clone, Copy)]
pub struct Revision(pub u64);

#[derive(Resource, Debug, Default)]
pub struct TimeAccum {
    pub accum: f64,
}

/// Cached NPC state for maps other than the current one.
#[derive(Resource, Debug, Default)]
pub struct NpcStatesCache {
    pub states: HashMap<(String, String), dhx_model::save::NpcStateSave>,
}

#[derive(Resource, Default)]
pub(crate) struct HarvestTimes(pub std::collections::BTreeMap<String, u64>);

/// Throttles repeated "inventory full" toasts to one per 120 ticks.
#[derive(Resource, Debug, Default)]
pub struct ToastThrottle(pub u64);
