//! M3 cultivation system: progress, realm/stage advancement, breakthrough (冲关),
//! lifespan accounting, retreat (闭关) and cultivation environment.
//!
//! Rules are driven by `dhx_content::types::CultivationRules` (data/cultivation.toml).
//! All effects go through `emit` so the UI sees them as domain events.

use bevy_ecs::prelude::*;
use dhx_content::types::CultivationRules as Rules;
use dhx_model::character::SpiritualRoot;
use dhx_model::cultivation::{AdvanceBlock, BreakthroughRecord, Cultivation, CultivationPlace};
use dhx_model::event::EventKind;
use dhx_model::geometry::{Pos, TILE_UNITS};
use dhx_model::realm::{Realm, Stage};
use dhx_model::rng::DetRng;
use dhx_model::save::{DAYS_PER_YEAR, MINUTES_PER_DAY};

use crate::components::*;
use crate::util::{emit, toast};

/// A cultivation-environment lookup result for a player position.
#[derive(Debug, Clone)]
pub struct EnvInfo {
    pub env_bp: i32,
    pub label: String,
    pub place: CultivationPlace,
}

/// Cultivation environment at (map, pos): quiet spot or spirit vein from content.
pub fn env_at(world: &World, map_id: &str, pos: Pos) -> EnvInfo {
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.cultivation();
    let tile_x = pos.x.div_euclid(TILE_UNITS);
    let tile_y = pos.y.div_euclid(TILE_UNITS);
    for vein in reg.spirit_veins() {
        if vein.map == map_id && in_radius(tile_x, tile_y, vein.pos, vein.radius_tiles) {
            return EnvInfo {
                env_bp: vein.env_bp,
                label: vein.name.clone(),
                place: CultivationPlace::SpiritVein,
            };
        }
    }
    for q in reg.quiet_spots() {
        if q.map == map_id && in_radius(tile_x, tile_y, q.pos, q.radius_tiles) {
            return EnvInfo {
                env_bp: rules.quiet_spot_bp,
                label: q.name.clone(),
                place: CultivationPlace::QuietSpot,
            };
        }
    }
    EnvInfo {
        env_bp: 10_000,
        label: "—".to_string(),
        place: CultivationPlace::None,
    }
}

fn in_radius(tx: i32, ty: i32, center: [i32; 2], radius_tiles: i32) -> bool {
    (tx - center[0]).abs() <= radius_tiles && (ty - center[1]).abs() <= radius_tiles
}

/// Threshold for a step, using content rules.
pub fn threshold_of(rules: &Rules, realm: Realm, stage: Stage) -> u64 {
    match realm {
        Realm::Mortal => rules.mortal_threshold,
        Realm::QiRefining => match stage {
            Stage::Qi { layer: 9 } => rules.big_realm_threshold,
            _ => rules.qi_layer_threshold,
        },
        Realm::Foundation | Realm::GoldenCore => match stage {
            Stage::Peak => rules.high_realm_threshold,
            _ => rules.big_realm_threshold,
        },
        Realm::NascentSoul | Realm::SoulFormation => rules.high_realm_threshold,
        Realm::Ascended => u64::MAX,
    }
}

/// Base lifespan by realm from rules (or design defaults).
pub fn lifespan_of(rules: &Rules, realm: Realm) -> u32 {
    let idx = realm.index() as usize;
    match rules.lifespan_years.get(idx) {
        Some(v) if *v > 0 => *v,
        _ => realm.lifespan_years(),
    }
}

pub fn cult_lifespan(rules: &Rules, c: &Cultivation) -> u32 {
    lifespan_of(rules, c.realm)
        .saturating_add(c.lifespan_bonus_years)
        .saturating_sub(c.lifespan_penalty_years)
}

pub fn sync_realm_fields(pd: &mut PlayerData) {
    pd.realm = pd.cultivation.realm;
    pd.age = pd.cultivation.age_years;
}

/// Cultivation rate in thousandths of a point per real second while meditating.
/// Q = B × G(灵根) × T(悟性) × E(环境) × S(状态).
pub fn rate_per_second(rules: &Rules, pd: &PlayerData, env: &EnvInfo, meditating: bool) -> i64 {
    if !meditating {
        return 0;
    }
    let root_bp: i64 = match &pd.spiritual_root {
        SpiritualRoot::Single { .. } => 10_000,
        SpiritualRoot::Dual { .. } => 9_000,
        SpiritualRoot::Heavenly => 11_000,
    };
    let comp_bp: i64 =
        (10_000 + i64::from(pd.attributes.comprehension - 50) * 200).clamp(5_000, 15_000);
    let base = rules.base_rate_per_second.max(0);
    base * root_bp / 10_000 * comp_bp / 10_000 * i64::from(env.env_bp.max(0)) / 10_000
}

/// Award cultivation points (thousandths); automatic minor-stage advancement when full.
/// Major-realm steps stop at full and await `Command::Breakthrough`.
pub fn add_cultivation_points(world: &mut World, amount: i64) -> bool {
    if amount <= 0 {
        return false;
    }
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.cultivation().clone();
    let mut advanced: Vec<(String, String)> = Vec::new();
    {
        let mut pd = world.resource_mut::<PlayerData>();
        if pd.cultivation.realm == Realm::Ascended || pd.cultivation.lifespan_death_fired {
            return false;
        }
        let mut remaining = amount;
        for _guard in 0..64 {
            let th = threshold_of(&rules, pd.cultivation.realm, pd.cultivation.stage)
                .min(i64::MAX as u64) as i64;
            if pd.cultivation.points + remaining < th {
                pd.cultivation.points += remaining;
                break;
            }
            remaining -= (th - pd.cultivation.points).max(0);
            pd.cultivation.points = th;
            if pd.cultivation.needs_breakthrough() {
                break;
            }
            let Some((nr, ns)) = pd.cultivation.realm.next_breakthrough(pd.cultivation.stage)
            else {
                break;
            };
            let from = pd.cultivation.label();
            pd.cultivation.realm = nr;
            pd.cultivation.stage = ns;
            pd.cultivation.points = 0;
            advanced.push((from, pd.cultivation.label()));
            if pd.cultivation.realm == Realm::Ascended {
                break;
            }
        }
        sync_realm_fields(&mut pd);
    }
    for (from, to) in &advanced {
        emit(
            world,
            EventKind::RealmAdvanced {
                from: from.clone(),
                to: to.clone(),
            },
        );
        toast(world, format!("境界精进：{from} → {to}"), "good");
    }
    !advanced.is_empty()
}

/// Success chance of the current breakthrough in basis points:
/// clamp(base + 灵根 + 悟性 + 气运 + 场地, 500, 9500).
pub fn breakthrough_chance(rules: &Rules, pd: &PlayerData, env: &EnvInfo) -> i32 {
    let root_bp = match &pd.spiritual_root {
        SpiritualRoot::Single { .. } => rules.root_single_bp,
        SpiritualRoot::Dual { .. } => rules.root_dual_bp,
        SpiritualRoot::Heavenly => rules.root_heavenly_bp,
    };
    let comp_bp = (pd.attributes.comprehension - 50) * rules.comprehension_weight_bp;
    let luck_bp = (pd.attributes.luck - 50) * 5;
    let env_bp = if env.place == CultivationPlace::None {
        0
    } else {
        (env.env_bp - 10_000) / 5
    };
    (rules.breakthrough_base_bp + root_bp + comp_bp + luck_bp + env_bp).clamp(500, 9500)
}

/// Attempt a formal breakthrough (冲关) from a full major-realm step.
pub fn try_breakthrough(world: &mut World) -> Result<BreakthroughRecord, AdvanceBlock> {
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.cultivation().clone();
    let pe = world.resource::<PlayerEntity>().0;
    let tick = world.resource::<ClockRes>().tick;
    let alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    if !alive {
        return Err(AdvanceBlock::Dead);
    }
    let (cult, pos, map_id) = {
        let pd = world.resource::<PlayerData>();
        (
            pd.cultivation.clone(),
            world.get::<Position>(pe).map(|p| p.0).unwrap_or_default(),
            world.resource::<CurrentMap>().id.clone(),
        )
    };
    if cult.realm == Realm::Ascended {
        return Err(AdvanceBlock::Ascended);
    }
    if cult.lifespan_death_fired {
        return Err(AdvanceBlock::LifespanExhausted);
    }
    if !cult.is_full() {
        return Err(AdvanceBlock::NotFull);
    }
    if !cult.needs_breakthrough() {
        return Err(AdvanceBlock::NeedsBreakthrough);
    }
    if let Some(mat) = &rules.breakthrough_material {
        let owned: u32 = world
            .resource::<PlayerData>()
            .inventory
            .iter()
            .filter(|i| &i.def_id == mat)
            .map(|i| i.quantity)
            .sum();
        if owned == 0 {
            return Err(AdvanceBlock::NeedsMaterial(mat.clone()));
        }
    }
    let env = env_at(world, &map_id, pos);
    let chance = breakthrough_chance(&rules, world.resource::<PlayerData>(), &env);
    let seed = world.resource::<WorldSeedRes>().0;
    let mut rng = DetRng::stream(seed, "breakthrough", tick, cult.realm.index() as u64);
    let success = rng.chance_bp(chance as u32);
    if let Some(mat) = &rules.breakthrough_material {
        let mut pd = world.resource_mut::<PlayerData>();
        if let Some(inst) = pd.inventory.iter_mut().find(|i| &i.def_id == mat) {
            inst.quantity = inst.quantity.saturating_sub(1);
        }
        pd.inventory.retain(|i| i.quantity > 0);
    }
    let from_label = cult.label();
    let mut record = BreakthroughRecord {
        tick,
        from_realm: cult.realm,
        from_stage: cult.stage,
        success,
        to_realm: cult.realm,
        to_stage: cult.stage,
        days: rules.breakthrough_days,
        material: rules.breakthrough_material.clone(),
        points_lost: 0,
    };
    if success {
        if let Some((nr, ns)) = cult.realm.next_breakthrough(cult.stage) {
            {
                let mut pd = world.resource_mut::<PlayerData>();
                pd.cultivation.realm = nr;
                pd.cultivation.stage = ns;
                pd.cultivation.points = 0;
                sync_realm_fields(&mut pd);
            }
            record.to_realm = nr;
            record.to_stage = ns;
            let (max_hp, max_mp) = world
                .get::<Vitals>(pe)
                .map(|v| (v.max_hp, v.max_mp))
                .unwrap_or((300, 150));
            if let Some(mut v) = world.get_mut::<Vitals>(pe) {
                v.hp = (max_hp / 2).max(1);
                v.mp = max_mp / 2;
            }
            crate::systems::recompute_player_stats(world);
            emit(
                world,
                EventKind::RealmAdvanced {
                    from: from_label.clone(),
                    to: ns.label_with_realm(nr),
                },
            );
            toast(
                world,
                format!("冲关成功：{} → {}", from_label, ns.label_with_realm(nr)),
                "good",
            );
        }
        advance_world_minutes(world, u64::from(rules.breakthrough_days) * MINUTES_PER_DAY);
    } else {
        let th = threshold_of(&rules, cult.realm, cult.stage).min(i64::MAX as u64) as i64;
        let lost = th * i64::from(rules.fail_points_loss_bp) / 10_000;
        {
            let mut pd = world.resource_mut::<PlayerData>();
            pd.cultivation.points = (cult.points - lost).max(0);
            pd.cultivation.lifespan_penalty_years = pd
                .cultivation
                .lifespan_penalty_years
                .saturating_add(rules.fail_lifespan_loss_years);
        }
        record.points_lost = lost;
        if let Some(mut v) = world.get_mut::<Vitals>(pe) {
            v.hp = (v.hp - (v.max_hp / 5)).max(1);
        }
        emit(
            world,
            EventKind::BreakthroughFailed {
                from: from_label.clone(),
                to: cult.label(),
                points_lost: lost,
                lifespan_lost_years: rules.fail_lifespan_loss_years,
            },
        );
        toast(
            world,
            format!(
                "冲关失败：损失修为 {} 点、寿元 {} 年。",
                lost / 1000,
                rules.fail_lifespan_loss_years
            ),
            "warn",
        );
        advance_world_minutes(world, u64::from(rules.breakthrough_days) * MINUTES_PER_DAY);
    }
    world
        .resource_mut::<CultivationLog>()
        .records
        .push(record.clone());
    Ok(record)
}

/// Advance the world clock by whole world minutes (retreat / breakthrough 耗日).
pub fn advance_world_minutes(world: &mut World, minutes: u64) {
    if minutes == 0 {
        return;
    }
    {
        let mut clock = world.resource_mut::<ClockRes>();
        clock.world_minute = clock.world_minute.saturating_add(minutes);
    }
    advance_ages(world, minutes);
}

/// Age the player by `minutes` of world time; 寿尽 → death (once).
pub fn advance_ages(world: &mut World, minutes: u64) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.cultivation().clone();
    let minutes_per_year = u64::from(DAYS_PER_YEAR) * MINUTES_PER_DAY;
    let mut death = false;
    {
        let mut pd = world.resource_mut::<PlayerData>();
        let mut left = minutes + u64::from(pd.cultivation.age_minutes);
        let years = left / minutes_per_year;
        left %= minutes_per_year;
        pd.cultivation.age_years = pd
            .cultivation
            .age_years
            .saturating_add(years.min(u32::MAX as u64) as u32);
        pd.cultivation.age_minutes = left as u32;
        pd.age = pd.cultivation.age_years;
        let max_life = cult_lifespan(&rules, &pd.cultivation);
        let age_total = u64::from(pd.cultivation.age_years) * minutes_per_year
            + u64::from(pd.cultivation.age_minutes);
        if age_total >= u64::from(max_life) * minutes_per_year
            && !pd.cultivation.lifespan_death_fired
        {
            pd.cultivation.lifespan_death_fired = true;
            death = true;
        }
    }
    if death {
        let pe = world.resource::<PlayerEntity>().0;
        if let Some(mut v) = world.get_mut::<Vitals>(pe) {
            v.hp = 0;
        }
        emit(
            world,
            EventKind::PlayerDied {
                reason: "寿元耗尽".to_string(),
            },
        );
        toast(world, "寿元耗尽，坐化而去。", "warn");
    }
}

/// Batch retreat: advance `days` days awarding cultivation while safe, stopping
/// early on death, lifespan exhaustion, or a full major-realm step.
pub fn retreat(world: &mut World, days: u32) -> u32 {
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.cultivation().clone();
    let pe = world.resource::<PlayerEntity>().0;
    let alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    if !alive {
        crate::util::error_event(world, "dead", "重伤状态下无法闭关");
        return 0;
    }
    let in_combat = crate::systems::player_in_combat(world);
    if in_combat {
        crate::util::error_event(world, "in_combat", "战斗之中无法闭关");
        return 0;
    }
    let map_id = world.resource::<CurrentMap>().id.clone();
    let pos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let env = env_at(world, &map_id, pos);
    let rate = {
        let pd = world.resource::<PlayerData>();
        rate_per_second(&rules, pd, &env, true)
    };
    let per_day = rate * 60;
    let mut days_done = 0u32;
    let mut exit_reason = "finished".to_string();
    for _ in 0..days {
        add_cultivation_points(world, per_day);
        advance_world_minutes(world, MINUTES_PER_DAY);
        days_done += 1;
        let stop = {
            let pd = world.resource::<PlayerData>();
            if pd.cultivation.lifespan_death_fired || pd.cultivation.realm == Realm::Ascended {
                Some(if pd.cultivation.realm == Realm::Ascended {
                    "ascended"
                } else {
                    "lifespan"
                })
            } else if pd.cultivation.is_full() && pd.cultivation.needs_breakthrough() {
                Some("breakthrough_ready")
            } else {
                None
            }
        };
        if let Some(reason) = stop {
            exit_reason = reason.to_string();
            break;
        }
    }
    {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.retreat_days = 0;
        pd.retreat_days_done = 0;
    }
    emit(
        world,
        EventKind::RetreatFinished {
            days_done,
            days_requested: days,
            reason: exit_reason.clone(),
        },
    );
    let msg = match exit_reason.as_str() {
        "breakthrough_ready" => format!("闭关 {days_done} 日，修为圆满，可以冲关。"),
        "lifespan" => format!("闭关 {days_done} 日，寿元已尽。"),
        "ascended" => "闭关结束：已登仙境。".to_string(),
        _ => format!("闭关 {days_done} 日结束。"),
    };
    let level = if exit_reason == "finished" {
        "info"
    } else {
        "warn"
    };
    toast(world, msg, level);
    days_done
}

/// Per-tick cultivation while meditating (real-time mode).
pub fn sys_cultivate(world: &mut World) {
    let tick = world.resource::<ClockRes>().tick;
    let pe = world.resource::<PlayerEntity>().0;
    let meditating = world.resource::<PlayerData>().meditating;
    if !meditating {
        return;
    }
    let alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    if !alive {
        return;
    }
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.cultivation().clone();
    let map_id = world.resource::<CurrentMap>().id.clone();
    let pos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let env = env_at(world, &map_id, pos);
    let rate = {
        let pd = world.resource::<PlayerData>();
        rate_per_second(&rules, pd, &env, true)
    };
    // rate is thousandths per second; accumulate rate per tick and award every 60.
    let award = {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.cultivation_frac += rate;
        let whole = pd.cultivation_frac / 60;
        pd.cultivation_frac %= 60;
        pd.last_cultivate_tick = tick;
        whole
    };
    if award > 0 {
        add_cultivation_points(world, award);
    }
    if tick.is_multiple_of(3600) {
        let pd = world.resource::<PlayerData>();
        let life = cult_lifespan(&rules, &pd.cultivation);
        let remaining = life.saturating_sub(pd.cultivation.age_years);
        if remaining <= 1 && !pd.cultivation.lifespan_death_fired {
            emit(
                world,
                EventKind::LifespanWarning {
                    remaining_years: remaining,
                },
            );
        }
    }
}
