//! 石灯渡生计按世界整点推进，与地图加载及表现层行走解耦。
//! 先履行上一小时的承诺，再分配有限的粮食、田地、仓位和工资预算。

use bevy_ecs::prelude::*;
use dhx_content::ContentRegistry;
use dhx_model::event::EventKind;
use dhx_model::save::Calendar;
use dhx_model::village::{
    Entry, Plan, Resident, ResidentView, Transaction, VillageSave, VillageView,
};

use crate::SimError;
use crate::components::{ClockRes, Npc, PlayerData, PlayerEntity, Position, Vitals};
use crate::systems::INTERACT_RADIUS;
use crate::util::{emit, error_event};

const PRICE: u32 = 4;
const WAGE: u32 = 4;
const START_COPPER: u32 = 8;
const START_TREASURY: u64 = 120;
const START_FIELD: u32 = 24;
const START_GRAIN: u32 = 16;
const CAPACITY: u32 = 32;
const HISTORY: usize = 6;
const APPETITE: u8 = 32;
const HUNGER_PER_HOUR: u8 = 8;
const MEAL_RELIEF: u8 = 64;

#[derive(Resource)]
pub(crate) struct Village(pub VillageSave);

impl Village {
    pub(crate) fn new(reg: &ContentRegistry, minute: u64) -> Self {
        let people = reg
            .maps()
            .iter()
            .flat_map(|map| &map.npcs)
            .map(|npc| {
                (
                    npc.id.clone(),
                    Resident {
                        deceased: false,
                        relocated: false,
                        hunger: 0,
                        copper: START_COPPER,
                        favor: 0,
                        plan: Plan::Rest,
                        recent: Default::default(),
                    },
                )
            })
            .collect();
        let mut village = Self(VillageSave {
            field: START_FIELD,
            grain: START_GRAIN,
            treasury: START_TREASURY,
            grown: 0,
            harvested: 0,
            meals: 0,
            invited: 0,
            people,
        });
        // 错开首餐。BTreeMap 的 ID 顺序与地图加载顺序无关。
        for (i, person) in village.0.people.values_mut().enumerate() {
            person.hunger = 36 + ((i * 11) % 42) as u8;
        }
        village.plan(minute / 60);
        village
    }

    pub(crate) fn restore(
        reg: &ContentRegistry,
        minute: u64,
        saved: Option<&VillageSave>,
    ) -> Result<Self, SimError> {
        let initial = Self::new(reg, minute);
        let Some(s) = saved else { return Ok(initial) };
        let mut orders = 0;
        let mut workers = 0;
        let mut money = u128::from(s.treasury);
        for person in s.people.values() {
            if (person.deceased && person.plan != Plan::Rest)
                || (person.relocated && person.plan != Plan::Rest)
                || person.hunger > 100
                || !(-100..=100).contains(&person.favor)
                || person.recent.len() > HISTORY
                || person.recent.iter().any(|e| e.minute > minute)
                || !person.recent.iter().map(|e| e.minute).is_sorted()
                || (person.plan == Plan::BuyMeal && person.copper < PRICE)
                || person.copper > u32::MAX - WAGE
            {
                return Err(SimError::InvalidSave("村民生计或收支记录不合法".into()));
            }
            money += u128::from(person.copper);
            orders += u32::from(person.plan == Plan::BuyMeal);
            workers += u32::from(person.plan == Plan::Harvest);
        }
        // 历史滚动截断后，仍能用累计流量核对物资与钱款，拒绝超额预订。
        let paid = u128::from(s.invited) * u128::from(PRICE);
        let hourly_budget = u128::from(minute / 60) * s.people.len() as u128;
        if !s.people.keys().eq(initial.0.people.keys())
            || s.field > CAPACITY
            || s.grain > CAPACITY
            || orders > s.grain
            || workers > s.field
            || workers > CAPACITY - s.grain
            || u64::from(workers) * u64::from(WAGE) > s.treasury
            || s.invited > s.meals
            || s.grown > (minute / 360) * 6
            || u128::from(s.harvested) > hourly_budget
            || u128::from(START_FIELD) + u128::from(s.grown)
                != u128::from(s.field) + u128::from(s.harvested)
            || u128::from(START_GRAIN) + u128::from(s.harvested)
                != u128::from(s.grain) + u128::from(s.meals)
            || money
                != u128::from(START_TREASURY)
                    + s.people.len() as u128 * u128::from(START_COPPER)
                    + paid
            || u128::from(s.treasury) + u128::from(s.harvested) * u128::from(WAGE)
                != u128::from(START_TREASURY) + u128::from(s.meals) * u128::from(PRICE)
        {
            return Err(SimError::InvalidSave(
                "石灯渡村账、名册或预约数量不符".into(),
            ));
        }
        Ok(Self(s.clone()))
    }

    fn plan(&mut self, hour: u64) {
        let s = &mut self.0;
        let mut food = s.grain;
        let mut slots = CAPACITY - s.grain;
        let mut field = s.field;
        let mut budget = s.treasury;
        let daylight = (6..19).contains(&(hour % 24));
        let mut people: Vec<_> = s
            .people
            .values_mut()
            .filter(|p| !p.deceased && !p.relocated)
            .collect();
        // 同等条件轮换先后，避免物资紧缺时永久由最小 ID 占用名额。
        if !people.is_empty() {
            let start = (hour % people.len() as u64) as usize;
            people.rotate_left(start);
        }
        for p in people {
            let eat = i32::from(p.hunger) * 2;
            let work = if p.copper < PRICE {
                120
            } else if p.copper < 3 * PRICE || s.grain == 0 {
                96
            } else {
                30
            };
            let rest = if daylight { 60 } else { 100 };
            p.plan = if food > 0 && p.copper >= PRICE && p.hunger >= 56 && eat >= work.max(rest) {
                food -= 1;
                Plan::BuyMeal
            } else if work > rest && field > 0 && slots > 0 && budget >= u64::from(WAGE) {
                field -= 1;
                slots -= 1;
                budget -= u64::from(WAGE);
                Plan::Harvest
            } else if p.hunger >= 56 && food == 0 {
                Plan::NoFood
            } else if work <= rest {
                Plan::Rest
            } else if field == 0 {
                Plan::NoGrain
            } else if slots == 0 {
                Plan::FullStore
            } else {
                Plan::NoWage
            };
        }
    }

    /// 只遍历 (开始, 结束] 内实际跨过的整点，批量推进不逐帧模拟。
    pub(crate) fn advance(&mut self, start: u64, end: u64) {
        for hour in (start / 60 + 1)..=(end / 60) {
            let s = &mut self.0;
            for p in s
                .people
                .values_mut()
                .filter(|p| !p.deceased && !p.relocated)
            {
                match p.plan {
                    Plan::Harvest => {
                        s.field -= 1;
                        s.grain += 1;
                        s.harvested += 1;
                        s.treasury -= u64::from(WAGE);
                        p.copper += WAGE;
                        record(p, hour * 60, Transaction::Wage);
                    }
                    Plan::BuyMeal => {
                        p.copper -= PRICE;
                        s.grain -= 1;
                        s.treasury += u64::from(PRICE);
                        s.meals += 1;
                        record(p, hour * 60, Transaction::Meal);
                    }
                    _ => {}
                }
                p.hunger = (p.hunger + HUNGER_PER_HOUR).min(100);
            }
            if hour.is_multiple_of(6) {
                let growth = (CAPACITY - s.field).min(6);
                s.field += growth;
                s.grown += u64::from(growth);
            }
            self.plan(hour);
        }
    }

    fn reserved(&self) -> u32 {
        self.0
            .people
            .values()
            .filter(|p| p.plan == Plan::BuyMeal)
            .count() as u32
    }

    fn invite_check(
        &self,
        p: &Resident,
        nearby: bool,
        alive: bool,
        copper: u32,
    ) -> Result<(), (&'static str, &'static str)> {
        if !alive {
            Err(("dead", "重伤时无法请客"))
        } else if p.relocated {
            Err(("relocated", "此人已迁出石灯渡"))
        } else if !nearby {
            Err(("out_of_range", "走到对方身边才能请客"))
        } else if p.hunger < APPETITE || p.plan == Plan::AfterMeal {
            Err(("not_hungry", "刚吃饱，暂时不用请客"))
        } else if copper < PRICE {
            Err(("insufficient_copper", "随身铜钱不足"))
        } else if p.plan != Plan::BuyMeal && self.0.grain <= self.reserved() {
            Err(("no_food", "公仓没有可用余粮"))
        } else {
            Ok(())
        }
    }
}

fn record(p: &mut Resident, minute: u64, kind: Transaction) {
    if kind != Transaction::Wage {
        p.hunger = p.hunger.saturating_sub(MEAL_RELIEF);
    }
    if p.recent.len() == HISTORY {
        p.recent.pop_front();
    }
    p.recent.push_back(Entry { minute, kind });
}

fn player(world: &World) -> (dhx_model::Pos, bool, u32) {
    let pe = world.resource::<PlayerEntity>().0;
    let pos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let alive = world.get::<Vitals>(pe).is_some_and(|v| v.hp > 0);
    (pos, alive, world.resource::<PlayerData>().copper)
}

pub(crate) fn invite(world: &mut World, id: &str) {
    let (pos, alive, copper) = player(world);
    let mut locals = world.query::<(&Position, &Npc)>();
    let Some((at, npc)) = locals.iter(world).find(|(_, n)| n.def_id == id) else {
        error_event(world, "unknown_npc", "这里没有这位村民");
        return;
    };
    let name = npc.name.clone();
    let nearby = pos.dist(at.0) <= INTERACT_RADIUS;
    let minute = world.resource::<ClockRes>().world_minute;
    let mut village = world.resource_mut::<Village>();
    let Some(person) = village.0.people.get(id) else {
        error_event(world, "unknown_npc", "村册中没有此人");
        return;
    };
    if let Err((code, message)) = village.invite_check(person, nearby, alive, copper) {
        error_event(world, code, message);
        return;
    }
    let s = &mut village.0;
    let Some(p) = s.people.get_mut(id) else {
        return;
    };
    let replaced_order = p.plan == Plan::BuyMeal;
    p.plan = Plan::AfterMeal;
    p.favor = (p.favor + 5).min(100);
    record(p, minute, Transaction::Guest);
    let favor = p.favor;
    s.grain -= 1;
    s.meals += 1;
    s.invited += 1;
    s.treasury += u64::from(PRICE);
    world.resource_mut::<PlayerData>().copper -= PRICE;
    emit(
        world,
        EventKind::MealShared {
            npc: id.to_string(),
            name,
            cost: PRICE,
            replaced_order,
            favor,
        },
    );
}

fn describe(plan: Plan) -> (&'static str, &'static str) {
    match plan {
        Plan::BuyMeal => (
            "自购饭食",
            "腹中饥饿，已留一份粮。整点付款，若你请客就撤销自购。",
        ),
        Plan::Harvest => ("收谷入仓", "补贴家用或补充公仓，已留好谷物、仓位和工钱。"),
        Plan::Rest => ("歇息", "盘缠暂足，或已入夜，先歇一歇。"),
        Plan::AfterMeal => ("赴宴归来", "刚受你款待，下一整点再打算。"),
        Plan::NoGrain => ("等谷熟", "谷圃暂无可收的粮，等下一轮成熟。"),
        Plan::FullStore => ("等仓位", "公仓已满，暂时不收谷。"),
        Plan::NoWage => ("等工钱", "村库没有足够的工钱，暂缓做工。"),
        Plan::NoFood => ("等饭食", "可用的粮都已订完，等公仓补粮。"),
    }
}

fn entry_text(e: &Entry) -> String {
    let c = Calendar::from_world_minute(e.minute);
    let detail = match e.kind {
        Transaction::Wage => format!("收谷入仓　+{WAGE} 铜"),
        Transaction::Meal => format!("自购饭食　−{PRICE} 铜"),
        Transaction::Guest => "受你款待　未花铜钱".to_string(),
    };
    format!(
        "{}月{}日 {:02}:{:02}　{detail}",
        c.month, c.day, c.hour, c.minute
    )
}

pub(crate) fn view(world: &mut World) -> VillageView {
    let (pos, alive, copper) = player(world);
    let mut locals = world.query::<(&Position, &Npc)>();
    let village = world.resource::<Village>();
    let s = &village.0;
    let mut residents: Vec<_> = locals
        .iter(world)
        .filter(|(_, n)| {
            s.people
                .get(&n.def_id)
                .is_some_and(|p| !p.deceased && !p.relocated)
        })
        .filter_map(|(at, n)| {
            let p = s.people.get(&n.def_id)?;
            let nearby = pos.dist(at.0) <= INTERACT_RADIUS;
            let (intention, reason) = describe(p.plan);
            Some(ResidentView {
                id: n.def_id.clone(),
                name: n.name.clone(),
                activity: n.activity.clone(),
                hunger: p.hunger,
                copper: p.copper,
                favor: p.favor,
                nearby,
                intention: intention.into(),
                reason: reason.into(),
                recent: p.recent.iter().rev().map(entry_text).collect(),
                invite_block: village
                    .invite_check(p, nearby, alive, copper)
                    .err()
                    .map(|(_, reason)| reason.into()),
            })
        })
        .collect();
    residents.sort_by(|a, b| b.nearby.cmp(&a.nearby).then(a.id.cmp(&b.id)));
    VillageView {
        field: s.field,
        grain: s.grain,
        reserved: village.reserved(),
        treasury: s.treasury,
        price: PRICE,
        residents,
    }
}
