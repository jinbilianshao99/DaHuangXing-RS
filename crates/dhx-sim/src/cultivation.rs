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

pub(crate) const HERB: &str = "item.spirit_herb";
pub(crate) const PILL: &str = "item.potion_mana";

/// One day of refinement, in thousandths. Round only after multiplying all modifiers.
pub(crate) fn daily_gain(
    rules: &Rules,
    pd: &PlayerData,
    env: &EnvInfo,
    tech_rate_bp: Option<i64>,
) -> i64 {
    let Some(tech_bp) = tech_rate_bp else {
        return 0;
    };
    let root_bp: i128 = match &pd.spiritual_root {
        SpiritualRoot::Single { .. } => 10_000,
        SpiritualRoot::Dual { .. } => 9_000,
        SpiritualRoot::Heavenly => 11_000,
    };
    let comp_bp =
        (10_000 + (i128::from(pd.attributes.comprehension) - 50) * 200).clamp(5_000, 15_000);
    let raw = i128::from(rules.base_rate_per_second)
        * 60
        * root_bp
        * comp_bp
        * i128::from(env.env_bp.clamp(0, 100_000))
        * i128::from(tech_bp.clamp(0, 100_000));
    (raw / 10_000_i128.pow(4)).clamp(0, i128::from(i64::MAX / 3)) as i64
}

/// 当前生效功法的修炼倍率（未修习/未设置功法时为 None）。
pub fn active_tech_rate_bp(world: &World) -> Option<i64> {
    let reg = world.resource::<RegistryRes>().0.clone();
    let pd = world.resource::<PlayerData>();
    let active = pd.active_technique.as_deref()?;
    if !pd.learned_techniques.iter().any(|t| t == active) {
        return None;
    }
    reg.technique(active)
        .map(|d| i64::from(d.rate_multiplier_bp))
}

pub(crate) fn supports_realm(world: &World) -> bool {
    let pd = world.resource::<PlayerData>();
    let cult = &pd.cultivation;
    pd.active_technique
        .as_deref()
        .and_then(|id| world.resource::<RegistryRes>().0.technique(id))
        .is_some_and(|t| t.max_realm.index() >= cult.realm.index())
}

/// Award cultivation points (thousandths); automatic minor-stage advancement when full.
/// Major-realm steps stop at full and await `Command::Breakthrough`.
pub fn add_cultivation_points(world: &mut World, amount: i64) -> bool {
    if amount <= 0 || !supports_realm(world) {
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
            if pd.cultivation.needs_breakthrough()
                || (pd.cultivation.realm == Realm::SoulFormation
                    && pd.cultivation.stage == Stage::Peak)
            {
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
    if cult.points < threshold_of(&rules, cult.realm, cult.stage) as i64 {
        return Err(AdvanceBlock::NotFull);
    }
    if !cult.needs_breakthrough() {
        return Err(AdvanceBlock::NeedsBreakthrough);
    }
    // 功法门槛：必须先修习功法，且功法品阶足以支撑下一次大境界。
    {
        let pd = world.resource::<PlayerData>();
        let next_realm = cult.realm.next_breakthrough(cult.stage).map(|(nr, _)| nr);
        match pd.active_technique.as_deref() {
            None => return Err(AdvanceBlock::NoTechnique),
            Some(tid) => {
                if !pd.learned_techniques.iter().any(|t| t == tid) {
                    return Err(AdvanceBlock::NoTechnique);
                }
                let Some(tdef) = reg.technique(tid) else {
                    return Err(AdvanceBlock::NoTechnique);
                };
                if let Some(nr) = next_realm
                    && tdef.max_realm.index() < nr.index()
                {
                    return Err(AdvanceBlock::TechniqueInsufficient(
                        nr.label_zh().to_string(),
                    ));
                }
            }
        }
    }
    if retreat_block(world).is_some() {
        return Err(AdvanceBlock::NeedsPlace);
    }
    if let Some(mat) = &rules.breakthrough_material
        && crate::systems::count_item(world.resource::<PlayerData>(), mat) == 0
    {
        return Err(AdvanceBlock::NeedsMaterial(
            reg.item(mat)
                .map(|it| it.name.clone())
                .unwrap_or_else(|| mat.clone()),
        ));
    }
    let env = env_at(world, &map_id, pos);
    let chance = breakthrough_chance(&rules, world.resource::<PlayerData>(), &env);
    let seed = world.resource::<WorldSeedRes>().0;
    let mut rng = DetRng::stream(seed, "breakthrough", tick, cult.realm.index() as u64);
    let success = rng.chance_bp(chance as u32);
    if let Some(mat) = &rules.breakthrough_material {
        crate::systems::consume_item(&mut world.resource_mut::<PlayerData>(), mat, 1);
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
    let start = world.resource::<ClockRes>().world_minute;
    let end = start.saturating_add(minutes);
    world.resource_mut::<ClockRes>().world_minute = end;
    let mut cursor = start;
    for day in start / MINUTES_PER_DAY + 1..=end / MINUTES_PER_DAY {
        let midnight = day * MINUTES_PER_DAY;
        world
            .resource_mut::<crate::village::Village>()
            .advance(cursor, midnight);
        cursor = midnight;
        crate::society::midnight(world);
    }
    if cursor / 60 != end / 60 {
        world
            .resource_mut::<crate::village::Village>()
            .advance(cursor, end);
    }
    if start / MINUTES_PER_DAY != end / MINUTES_PER_DAY {
        crate::spawn::refresh_envoys(world);
    }
    advance_ages(world, end - start);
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

/// 与视图共用的安全条件。危险区清场后才能借用古灵脉。
pub(crate) fn retreat_block(world: &mut World) -> Option<(&'static str, &'static str)> {
    if active_tech_rate_bp(world).is_none() {
        return Some(("no_technique", "请先向村长请教，在行囊中研习《引气诀》"));
    }
    if !supports_realm(world) {
        return Some(("technique_cap", "主修功法已到尽头，请改修更高阶心法"));
    }
    rest_block(world)
}

pub(crate) fn rest_block(world: &mut World) -> Option<(&'static str, &'static str)> {
    let pe = world.resource::<PlayerEntity>().0;
    if !world.get::<Vitals>(pe).is_some_and(|v| v.hp > 0) {
        return Some(("dead", "重伤时无法行功"));
    }
    let pd = world.resource::<PlayerData>();
    if pd.cultivation.realm == Realm::Ascended {
        return Some(("already_ascended", "已登仙境"));
    }
    if pd.cast.is_some() || pd.dash.is_some() || !pd.statuses.is_empty() {
        return Some(("busy", "收招或异常状态结束后才能行功"));
    }
    let pos = world.get::<Position>(pe)?.0;
    let mut enemies = world.query::<(&Enemy, &Vitals, &Position)>();
    if enemies.iter(world).any(|(enemy, v, at)| {
        v.hp > 0 && (enemy.aggro || pos.dist(at.0) <= 10 * i64::from(TILE_UNITS))
    }) {
        return Some(("in_combat", "附近有敌人，请先到安全处"));
    }
    None
}

/// 闭关每日消耗一株灵草，到达大境界瓶颈或用完药材立即停止。
pub fn retreat(world: &mut World, days: u32) -> u32 {
    refine(world, days, HERB, 1)
}

pub(crate) fn refine_pill(world: &mut World) {
    refine(world, 1, PILL, 3);
}

fn refine(world: &mut World, days: u32, material: &str, potency: i64) -> u32 {
    if let Some((code, message)) = retreat_block(world) {
        crate::util::error_event(world, code, message);
        return 0;
    }
    let reg = world.resource::<RegistryRes>().0.clone();
    let pd = world.resource::<PlayerData>();
    let ready = |pd: &PlayerData| {
        let c = &pd.cultivation;
        (c.needs_breakthrough() || (c.realm == Realm::SoulFormation && c.stage == Stage::Peak))
            && c.points >= threshold_of(reg.cultivation(), c.realm, c.stage) as i64
    };
    if ready(pd) {
        crate::util::error_event(world, "breakthrough_ready", "已至瓶颈，请准备冲关");
        return 0;
    }
    let supply = crate::systems::count_item(pd, material);
    let name = reg
        .item(material)
        .map(|it| it.name.as_str())
        .unwrap_or(material);
    if supply == 0 || days == 0 {
        crate::util::error_event(world, "missing_material", format!("缺少{name}，未消耗时日"));
        return 0;
    }
    let pe = world.resource::<PlayerEntity>().0;
    let pos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let env = env_at(world, &world.resource::<CurrentMap>().id, pos);
    let gain = daily_gain(reg.cultivation(), pd, &env, active_tech_rate_bp(world)) * potency;
    if gain <= 0 {
        crate::util::error_event(world, "no_gain", "此地无法炼化，未消耗材料");
        return 0;
    }
    // 以实际消耗的天数结算，不预扣整个请求。界面与模拟均以 90 日为单次上限。
    let limit = days.min(supply).min(90);
    let mut reason = if limit == days {
        "finished"
    } else if supply == limit {
        "supplies_exhausted"
    } else {
        "time_limit"
    };
    let mut done = 0;
    for _ in 0..limit {
        if !crate::systems::consume_item(&mut world.resource_mut::<PlayerData>(), material, 1) {
            reason = "supplies_exhausted";
            break;
        }
        advance_world_minutes(world, MINUTES_PER_DAY);
        done += 1;
        if world
            .resource::<PlayerData>()
            .cultivation
            .lifespan_death_fired
        {
            reason = "lifespan";
            break;
        }
        add_cultivation_points(world, gain);
        let pd = world.resource::<PlayerData>();
        if ready(pd) {
            reason = "breakthrough_ready";
            break;
        }
        if pd.cultivation.realm == Realm::Ascended {
            reason = "ascended";
            break;
        }
    }
    emit(
        world,
        EventKind::RetreatFinished {
            days_done: done,
            days_requested: days,
            reason: reason.into(),
        },
    );
    let end = match reason {
        "breakthrough_ready" => "修为圆满，需冲关",
        "supplies_exhausted" => "药材已尽，提前出关",
        "lifespan" => "寿元耗尽",
        "time_limit" => "本次已满九十日",
        "ascended" => "已登仙境",
        _ => "功行已毕",
    };
    toast(
        world,
        format!("闭关 {done} 日，消耗{name} ×{done}。{end}。"),
        "info",
    );
    done
}

/// 整点检查寿元。打坐仅调息、温养功法，不从空闲时间生成修为。
pub fn sys_cultivate(world: &mut World) {
    let tick = world.resource::<ClockRes>().tick;
    if tick.is_multiple_of(3600) {
        let pd = world.resource::<PlayerData>();
        let life = cult_lifespan(
            world.resource::<RegistryRes>().0.cultivation(),
            &pd.cultivation,
        );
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
