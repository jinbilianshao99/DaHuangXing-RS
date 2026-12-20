//! Fixed-order authoritative systems (exclusive systems over `&mut World`).
//!
//! Schedule order is declared once in `Game::build_schedule`; every system here
//! assumes that order and never depends on ECS iteration order for outcomes that
//! affect the authoritative state.

use bevy_ecs::prelude::*;
use dhx_content::types::{
    EnemyKind, ItemKind, ProficiencyRules, QuestObjective, RecipeIO, SkillEffect, StationKind,
    StatusApplication, StatusKind, UseEffect,
};
use dhx_model::command::{Command, EquipSlot};
use dhx_model::event::EventKind;
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::ids::EntityId;
use dhx_model::rng::DetRng;
use dhx_model::save::{CraftJobSave, DropSave, ItemInstance, KarmaEntry, QuestState};

use crate::components::*;
use crate::rules::*;
use crate::spawn::{spawn_enemy, travel_to};
use crate::util::*;

pub const PLAYER_RADIUS: i32 = 300;
pub const MAX_INVENTORY_SLOTS: usize = 30;
pub const PICKUP_RADIUS: i64 = 650;
pub const INTERACT_RADIUS: i64 = 1300;

fn tick_of(world: &World) -> u64 {
    world.resource::<ClockRes>().tick
}

fn player_entity(world: &World) -> Entity {
    world.resource::<PlayerEntity>().0
}

// ---------------------------------------------------------------------------
// 1. Commands
// ---------------------------------------------------------------------------

pub fn sys_apply_commands(world: &mut World) {
    let cmds: Vec<dhx_model::command::CommandEnvelope> = {
        let mut q = world.resource_mut::<PendingCommands>();
        q.queue.drain(..).collect()
    };
    for env in cmds {
        if world
            .resource::<PlayerData>()
            .cultivation
            .lifespan_death_fired
        {
            break;
        }
        handle_command(world, &env.payload);
    }
}

fn handle_command(world: &mut World, cmd: &Command) {
    match cmd {
        Command::Move { dx, dy } => {
            let dx = i32::from((*dx).clamp(-1, 1));
            let dy = i32::from((*dy).clamp(-1, 1));
            {
                let mut input = world.resource_mut::<InputState>();
                input.move_dx = dx;
                input.move_dy = dy;
            }
            if dx != 0 || dy != 0 {
                let mut pd = world.resource_mut::<PlayerData>();
                pd.meditating = false;
            }
        }
        Command::Aim { dx, dy } => {
            let v = Vec2::new(*dx, *dy);
            if v.length() > 0 {
                let n = v.normalized_to(1000);
                let pe = player_entity(world);
                {
                    let mut pd = world.resource_mut::<PlayerData>();
                    pd.aim = n;
                    if pd.cast.is_none() {
                        pd.facing = n;
                    }
                }
                if let Some(mut f) = world.get_mut::<Facing>(pe) {
                    f.0 = n;
                }
            }
        }
        Command::Cast { skill } => start_cast(world, skill),
        Command::Defend { on } => {
            if *on {
                let casting = world
                    .resource::<PlayerData>()
                    .cast
                    .as_ref()
                    .map(|c| tick_of(world) < c.recovery_end)
                    .unwrap_or(false);
                if casting {
                    error_event(world, "busy", "施法收招时无法格挡");
                    return;
                }
            }
            let mut pd = world.resource_mut::<PlayerData>();
            pd.defending = *on;
            if *on {
                pd.meditating = false;
            }
        }
        Command::Sect { site, action } => crate::sect::act(world, site, *action),
        Command::Interact => handle_interact(world),
        Command::Pickup { drop } => pickup_drop(world, *drop),
        Command::Equip { item } => equip_item(world, *item),
        Command::Unequip { slot } => unequip_item(world, *slot),
        Command::UseItem { item } => use_item(world, *item),
        Command::AcceptQuest { quest } => accept_quest(world, quest),
        Command::ClaimQuest { quest } => claim_quest(world, quest),
        Command::Breakthrough => {
            if let Err(block) = crate::cultivation::try_breakthrough(world) {
                error_event(world, block.code(), breakthrough_block_message(&block));
            }
        }
        Command::AdvanceWorld { days } => {
            if *days > 0 {
                crate::cultivation::retreat(world, *days);
            }
        }
        Command::LearnTechnique { item } => learn_technique(world, *item),
        Command::SetTechnique { technique } => set_technique(world, technique),
        Command::Talk { npc, topic } => talk_npc(world, npc, topic),
        Command::InviteMeal { npc } => crate::village::invite(world, npc),
        Command::RestDay => {
            if let Some((code, msg)) = crate::cultivation::rest_block(world) {
                error_event(world, code, msg);
            } else {
                crate::cultivation::advance_world_minutes(world, dhx_model::save::MINUTES_PER_DAY);
                toast(world, "休整一日，草木生长，村庄与分院已结账。", "info");
            }
        }
        Command::RefinePill => {
            crate::cultivation::refine_pill(world);
        }
        Command::StartCraft { recipe } => start_craft(world, recipe),
        Command::CancelCraft => cancel_craft(world),
        Command::ClaimCraft => claim_craft(world),
        Command::Meditate { on } => {
            let alive = world
                .get::<Vitals>(player_entity(world))
                .map(|v| v.hp > 0)
                .unwrap_or(false);
            if *on {
                if !alive {
                    error_event(world, "dead", "重伤状态下无法打坐");
                    return;
                }
                let casting = world
                    .resource::<PlayerData>()
                    .cast
                    .as_ref()
                    .map(|c| tick_of(world) < c.recovery_end)
                    .unwrap_or(false);
                if casting {
                    error_event(world, "busy", "施法收招时无法打坐");
                    return;
                }
            }
            let mut pd = world.resource_mut::<PlayerData>();
            pd.meditating = *on;
            if *on {
                pd.defending = false;
            }
        }
    }
}

/// 研习功法秘籍：消耗背包中的秘籍物品，习得对应功法。
fn learn_technique(world: &mut World, item_id: u64) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let (item_def, root, realm) = {
        let pd = world.resource::<PlayerData>();
        let Some(inst) = pd.inventory.iter().find(|i| i.id == item_id) else {
            error_event(world, "unknown_item", "背包中没有这件物品");
            return;
        };
        (
            inst.def_id.clone(),
            pd.spiritual_root.clone(),
            pd.cultivation.realm,
        )
    };
    let Some(def) = reg.item(&item_def) else {
        error_event(world, "unknown_item", "未知物品定义");
        return;
    };
    if def.kind != dhx_content::types::ItemKind::Manual {
        error_event(world, "not_manual", "这不是功法秘籍");
        return;
    }
    let Some(tid) = def.teaches.clone() else {
        error_event(world, "not_manual", "秘籍未记载功法");
        return;
    };
    let Some(tdef) = reg.technique(&tid) else {
        error_event(world, "unknown_technique", "秘籍记载的功法不存在");
        return;
    };
    if realm.index() < tdef.required_realm.index() {
        error_event(
            world,
            "realm_too_low",
            format!(
                "境界不足：研习《{}》需要{}境",
                tdef.name,
                tdef.required_realm.label_zh()
            ),
        );
        return;
    }
    if let Some(el) = tdef.requires_element {
        let ok = match &root {
            dhx_model::character::SpiritualRoot::Single { element } => *element == el,
            dhx_model::character::SpiritualRoot::Dual { first, second } => {
                *first == el || *second == el
            }
            dhx_model::character::SpiritualRoot::Heavenly => true,
        };
        if !ok {
            error_event(
                world,
                "wrong_element",
                format!("灵根不合：修习《{}》需要{}灵根", tdef.name, el.label_zh()),
            );
            return;
        }
    }
    let already = world
        .resource::<PlayerData>()
        .learned_techniques
        .iter()
        .any(|x| x == &tid);
    if already {
        error_event(world, "already_learned", format!("已习得《{}》", tdef.name));
        return;
    }
    let first_tech = world.resource::<PlayerData>().learned_techniques.is_empty();
    {
        let mut pd = world.resource_mut::<PlayerData>();
        if let Some(inst) = pd.inventory.iter_mut().find(|i| i.id == item_id) {
            inst.quantity = inst.quantity.saturating_sub(1);
        }
        pd.inventory.retain(|i| i.quantity > 0);
        pd.learned_techniques.push(tid.clone());
        if first_tech || pd.active_technique.is_none() {
            pd.active_technique = Some(tid.clone());
        }
    }
    recompute_player_stats(world);
    emit(
        world,
        EventKind::TechniqueLearned {
            technique: tid.clone(),
            name: tdef.name.clone(),
        },
    );
    toast(
        world,
        format!(
            "习得功法《{}》：{}。主修战斗被动：{}。可在行功录炼化灵草或丹药。",
            tdef.name,
            tdef.grade.label_zh(),
            tdef.combat.summary_zh(tdef.requires_element)
        ),
        "good",
    );
}

/// 切换当前修习的功法。
fn set_technique(world: &mut World, technique: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(tdef) = reg.technique(technique) else {
        error_event(world, "unknown_technique", "未知功法");
        return;
    };
    let learned = world
        .resource::<PlayerData>()
        .learned_techniques
        .iter()
        .any(|x| x == technique);
    if !learned {
        error_event(world, "not_learned", format!("尚未习得《{}》", tdef.name));
        return;
    }
    world.resource_mut::<PlayerData>().active_technique = Some(technique.to_string());
    recompute_player_stats(world);
    emit(
        world,
        EventKind::TechniqueSet {
            technique: technique.to_string(),
            name: tdef.name.clone(),
        },
    );
    toast(
        world,
        format!(
            "当前主修功法：《{}》｜战斗被动：{}",
            tdef.name,
            tdef.combat.summary_zh(tdef.requires_element)
        ),
        "info",
    );
}

/// 与 NPC 交谈某个话题：处理一次性标记、物品条件与赠礼。
fn talk_npc(world: &mut World, npc_id: &str, topic_id: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let pe = player_entity(world);
    let ppos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let npc_info = {
        let mut q = world.query::<(&Position, &Npc)>();
        q.iter(world)
            .find(|(p, n)| n.def_id == npc_id && ppos.dist(p.0) <= INTERACT_RADIUS)
            .map(|(_, n)| (n.name.clone(), n.topics.clone()))
    };
    let Some((name, topics)) = npc_info else {
        error_event(world, "unknown_npc", "附近没有这位村民");
        return;
    };
    let Some(topic) = topics.iter().find(|tp| tp.id == topic_id) else {
        error_event(world, "unknown_topic", "没有这个话题");
        return;
    };
    let flag = format!("{npc_id}:{topic_id}");
    let already_done = world
        .resource::<PlayerData>()
        .topic_flags
        .iter()
        .any(|f| f == &flag);
    if topic.once && already_done {
        error_event(world, "topic_done", "这件事已经谈过了");
        return;
    }
    if let Some(req) = &topic.require_item {
        let owned: u32 = world
            .resource::<PlayerData>()
            .inventory
            .iter()
            .filter(|i| &i.def_id == req)
            .map(|i| i.quantity)
            .sum();
        if owned < topic.require_qty {
            let name = reg
                .item(req)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| req.clone());
            error_event(
                world,
                "missing_item",
                format!("需要 {} ×{}（现有 {}）", name, topic.require_qty, owned),
            );
            return;
        }
        let mut pd = world.resource_mut::<PlayerData>();
        let mut left = topic.require_qty;
        for inst in pd.inventory.iter_mut() {
            if left == 0 {
                break;
            }
            if &inst.def_id == req {
                let take = inst.quantity.min(left);
                inst.quantity -= take;
                left -= take;
            }
        }
        pd.inventory.retain(|i| i.quantity > 0);
    }
    let mut given_ok = true;
    if let Some(give) = &topic.give_item {
        let mut pd = world.resource_mut::<PlayerData>();
        let added = add_item_to_inventory(&mut pd, &reg, give, topic.give_qty);
        if added < topic.give_qty {
            given_ok = false;
        }
    }
    if topic.once {
        world.resource_mut::<PlayerData>().topic_flags.push(flag);
    }
    emit(
        world,
        EventKind::Dialogue {
            npc: npc_id.to_string(),
            name: name.clone(),
            topic: topic_id.to_string(),
            text: topic.text.clone(),
        },
    );
    if topic.give_item.is_some() {
        if given_ok {
            let gname = topic
                .give_item
                .as_deref()
                .and_then(|g| reg.item(g))
                .map(|d| d.name.clone())
                .unwrap_or_default();
            toast(world, format!("获得 {} ×{}", gname, topic.give_qty), "good");
        } else {
            toast(world, "背包已满，未能收下物品。", "warn");
        }
    }
}

/// NPC 自主行动：按路线在各地之间走动，到达后停留做事，再前往下一处。
pub fn sys_npc_ai(world: &mut World) {
    let tick = world.resource::<ClockRes>().tick;
    let mut updates: Vec<(Entity, Pos, usize, u64, String)> = Vec::new();
    {
        let mut q = world.query::<(Entity, &Position, &Npc)>();
        for (e, pos, npc) in q.iter(world) {
            if npc.routine.is_empty() {
                continue;
            }
            // 停留中：状态不变。
            if npc.wait_until_tick != 0 && tick < npc.wait_until_tick {
                continue;
            }
            let mut idx = npc.current_stop % npc.routine.len();
            let mut wait_until = npc.wait_until_tick;
            if npc.wait_until_tick != 0 && tick >= npc.wait_until_tick {
                // 上一站停留结束 → 前往下一站。
                idx = (idx + 1) % npc.routine.len();
                wait_until = 0;
            }
            let stop = &npc.routine[idx];
            let target = tile_center(stop.pos);
            if pos.0.dist(target) <= 120 {
                // 到达 → 停留做事。
                let until = tick + u64::from(stop.duration_secs) * 60;
                updates.push((e, target, idx, until, stop.activity.clone()));
            } else {
                // 朝目标移动（NPC 不参与碰撞，沿路线点行走）。
                let delta = pos.0.delta(target);
                let step = delta.normalized_to(900.min(delta.length() as i32));
                updates.push((
                    e,
                    pos.0.offset(step),
                    idx,
                    wait_until,
                    format!("前往：{}", stop.activity),
                ));
            }
        }
    }
    for (e, new_pos, idx, wait_until, activity) in updates {
        if let Some(mut p) = world.get_mut::<Position>(e) {
            p.0 = new_pos;
        }
        if let Some(mut npc) = world.get_mut::<Npc>(e) {
            npc.current_stop = idx;
            npc.wait_until_tick = wait_until;
            npc.activity = activity;
        }
    }
}

fn breakthrough_block_message(block: &dhx_model::cultivation::AdvanceBlock) -> String {
    use dhx_model::cultivation::AdvanceBlock as B;
    match block {
        B::NotFull => "修为尚未圆满，无法冲关".to_string(),
        B::NeedsBreakthrough => "当前为小境界，修为圆满后自动精进".to_string(),
        B::NeedsRealm(s) => format!("境界不足：需要 {s}"),
        B::NeedsMaterial(m) => format!("缺少冲关材料：{m}"),
        B::NeedsPlace => "此时无法安全冲关，请先远离妖兽并等待收招或异常状态结束".to_string(),
        B::LifespanExhausted => "寿元已尽".to_string(),
        B::Dead => "重伤状态下无法冲关".to_string(),
        B::Ascended => "已超脱凡尘".to_string(),
        B::NoTechnique => "尚未修习功法，无法冲关".to_string(),
        B::TechniqueInsufficient(r) => {
            format!("当前功法不足以突破到{r}境，需寻更高品阶功法")
        }
    }
}

/// Whether the player is in combat (any alive, non-hidden enemy is aggroed).
pub fn player_in_combat(world: &mut World) -> bool {
    let mut q = world.query::<(&Enemy, &Vitals)>();
    q.iter(world)
        .any(|(en, v)| v.hp > 0 && !en.hidden && en.aggro)
}

/// 给当前主修功法增加熟练点；仅有效主修可增长，封顶化境门槛，跨档时重算被动并发出事件。
fn grant_technique_proficiency(world: &mut World, tech_id: &str, amount: u64) {
    if amount == 0 {
        return;
    }
    let reg = world.resource::<RegistryRes>().0.clone();
    let rules = reg.proficiency();
    let Some(tech) = reg.technique(tech_id).cloned() else {
        return;
    };
    let old_points = {
        let pd = world.resource::<PlayerData>();
        let valid =
            active_technique_def(&reg, pd.active_technique.as_deref(), &pd.learned_techniques)
                .map(|t| t.id == tech_id)
                .unwrap_or(false);
        if !valid {
            return;
        }
        pd.technique_proficiency.get(tech_id).copied().unwrap_or(0)
    };
    let new_points = old_points.saturating_add(amount).min(rules.cap());
    if new_points == old_points {
        return;
    }
    let old_rank = mastery_rank(old_points, rules);
    let new_rank = mastery_rank(new_points, rules);
    world
        .resource_mut::<PlayerData>()
        .technique_proficiency
        .insert(tech_id.to_string(), new_points);
    if new_rank > old_rank {
        recompute_player_stats(world);
        let label = ProficiencyRules::LABELS[new_rank].to_string();
        emit(
            world,
            EventKind::TechniqueMasteryUp {
                technique: tech.id.clone(),
                name: tech.name.clone(),
                rank: new_rank as u8,
                label: label.clone(),
            },
        );
        toast(
            world,
            format!(
                "《{}》熟练度提升至{}：被动效果×{}%，匹配神通耗蓝-{}。",
                tech.name,
                label,
                rules.passive_bp[new_rank] / 100,
                rules.cost_discount[new_rank]
            ),
            "good",
        );
    }
}

fn start_cast(world: &mut World, skill_id: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(def) = reg.skill(skill_id) else {
        error_event(world, "unknown_skill", format!("未知神通：{skill_id}"));
        return;
    };
    let pe = player_entity(world);
    let tick = tick_of(world);
    let Some(vitals) = world.get::<Vitals>(pe).copied() else {
        return;
    };
    if vitals.hp <= 0 {
        error_event(world, "dead", "重伤状态下无法施法");
        return;
    }
    {
        let pd = world.resource::<PlayerData>();
        if pd.defending {
            error_event(world, "defending", "收招格挡时无法施展神通");
            return;
        }
        if let Some(c) = &pd.cast
            && tick < c.recovery_end
        {
            error_event(world, "busy", "正在施法，收招未毕");
            return;
        }
        if let Some(ready) = pd.cooldowns.get(skill_id)
            && tick < *ready
        {
            error_event(world, "on_cooldown", format!("{}尚在冷却", def.name));
            return;
        }
    }
    let mana_cost = {
        let pd = world.resource::<PlayerData>();
        let discount =
            active_technique_def(&reg, pd.active_technique.as_deref(), &pd.learned_techniques)
                .map(|tech| {
                    let points = pd.technique_proficiency.get(&tech.id).copied().unwrap_or(0);
                    mastery_cost_discount_for(tech, points, reg.proficiency(), def.element)
                })
                .unwrap_or(0);
        effective_mana_cost(def.mana_cost, discount)
    };
    if vitals.mp < mana_cost {
        error_event(world, "insufficient_mana", "灵力不足");
        return;
    }
    if matches!(def.effect, SkillEffect::Heal { .. }) {
        let has_status = !world.resource::<PlayerData>().statuses.is_empty();
        if vitals.hp >= vitals.max_hp && !has_status {
            error_event(world, "full_health", "气血充盈，无需回春");
            return;
        }
    }
    let aim = {
        let pd = world.resource::<PlayerData>();
        let mut a = pd.aim;
        if a.length() == 0 {
            a = pd.facing;
        }
        if a.length() == 0 {
            a = Vec2::new(0, 1000);
        }
        a.normalized_to(1000)
    };
    if let Some(mut v) = world.get_mut::<Vitals>(pe) {
        v.mp -= mana_cost;
    }
    let windup = u64::from(def.windup_ticks.max(1));
    let recovery = u64::from(def.recovery_ticks);
    {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.meditating = false;
        pd.facing = aim;
        pd.cast = Some(CastState {
            skill_id: skill_id.to_string(),
            started_tick: tick,
            windup_end: tick + windup,
            recovery_end: tick + windup + recovery,
            aim,
            resolved: false,
        });
        pd.cooldowns
            .insert(skill_id.to_string(), tick + u64::from(def.cooldown_ticks));
    }
    if let Some(mut f) = world.get_mut::<Facing>(pe) {
        f.0 = aim;
    }
    emit(
        world,
        EventKind::SkillCast {
            caster: EntityId::PLAYER.raw(),
            skill: skill_id.to_string(),
            name: def.name.clone(),
        },
    );
}

// ---------------------------------------------------------------------------
// 2. Player movement
// ---------------------------------------------------------------------------

pub fn sys_player_move(world: &mut World) {
    let pe = player_entity(world);
    let tick = tick_of(world);
    let alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    if !alive {
        return;
    }
    let (grid, gw, gh) = map_grid(world);
    let Some(pos) = world.get::<Position>(pe).map(|p| p.0) else {
        return;
    };

    let dash = world.resource::<PlayerData>().dash.clone();
    if let Some(mut d) = dash {
        let delta = Vec2::new(d.dir.x * d.per_tick / 1000, d.dir.y * d.per_tick / 1000);
        let new_pos = move_circle(&grid, gw, gh, pos, delta, PLAYER_RADIUS);
        if let Some(mut p) = world.get_mut::<Position>(pe) {
            p.0 = new_pos;
        }
        d.ticks_left = d.ticks_left.saturating_sub(1);
        let done = d.ticks_left == 0;
        world.resource_mut::<PlayerData>().dash = if done { None } else { Some(d) };
        return;
    }

    let (dx, dy) = {
        let i = world.resource::<InputState>();
        (i.move_dx, i.move_dy)
    };
    if dx == 0 && dy == 0 {
        return;
    }
    let speed = world
        .get::<CombatStats>(pe)
        .map(|s| s.move_speed)
        .unwrap_or(48);
    let (defending, meditating, casting) = {
        let pd = world.resource::<PlayerData>();
        (
            pd.defending,
            pd.meditating,
            pd.cast
                .as_ref()
                .map(|c| tick < c.recovery_end)
                .unwrap_or(false),
        )
    };
    if meditating {
        world.resource_mut::<PlayerData>().meditating = false;
    }
    let speed = if defending { speed * 60 / 100 } else { speed };
    let v = Vec2::from_input(dx, dy);
    let delta = Vec2::new(v.x * speed / 1000, v.y * speed / 1000);
    let new_pos = move_circle(&grid, gw, gh, pos, delta, PLAYER_RADIUS);
    if new_pos != pos {
        if let Some(mut p) = world.get_mut::<Position>(pe) {
            p.0 = new_pos;
        }
        if !casting {
            let dir = Vec2::from_input(dx, dy).normalized_to(1000);
            world.resource_mut::<PlayerData>().facing = dir;
            if let Some(mut f) = world.get_mut::<Facing>(pe) {
                f.0 = dir;
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 3. Player cast resolution
// ---------------------------------------------------------------------------

pub fn sys_player_cast(world: &mut World) {
    let tick = tick_of(world);
    let pe = player_entity(world);
    if let Some(mut v) = world.get_mut::<Vitals>(pe)
        && v.shield > 0
        && tick >= v.shield_expires_tick
    {
        v.shield = 0;
    }
    let cast = world.resource::<PlayerData>().cast.clone();
    let Some(c) = cast else { return };
    if !c.resolved && tick >= c.windup_end {
        resolve_cast(world, &c.skill_id, c.aim);
        let mut pd = world.resource_mut::<PlayerData>();
        if let Some(cur) = pd.cast.as_mut() {
            cur.resolved = true;
        }
    }
    if tick >= c.recovery_end {
        let mut pd = world.resource_mut::<PlayerData>();
        if pd.cast.as_ref().map(|x| x.recovery_end) == Some(c.recovery_end) {
            pd.cast = None;
        }
    }
}

fn resolve_cast(world: &mut World, skill_id: &str, aim: Vec2) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(def) = reg.skill(skill_id).cloned() else {
        return;
    };
    let pe = player_entity(world);
    let tick = tick_of(world);
    let Some(pos) = world.get::<Position>(pe).map(|p| p.0) else {
        return;
    };
    let Some(stats) = world.get::<CombatStats>(pe).copied() else {
        return;
    };
    let (spiritual_root, spirit_sense, weapon_element) = {
        let pd = world.resource::<PlayerData>();
        let weapon_element = pd
            .equipment
            .main_weapon
            .and_then(|id| pd.inventory.iter().find(|i| i.id == id))
            .and_then(|inst| reg.item(&inst.def_id))
            .and_then(|d| d.element);
        (
            pd.spiritual_root.clone(),
            pd.attributes.spirit_sense,
            weapon_element,
        )
    };
    let attack_element = def.element.or(weapon_element);
    let affinity_bp = match def.element {
        Some(e) => spiritual_root.affinity_bp(e),
        None => 10_000,
    };
    let tech_combat = {
        let pd = world.resource::<PlayerData>();
        active_technique_def(&reg, pd.active_technique.as_deref(), &pd.learned_techniques)
            .map(|t| {
                let points = pd.technique_proficiency.get(&t.id).copied().unwrap_or(0);
                active_scaled_combat(t, points, reg.proficiency())
            })
            .unwrap_or_default()
    };

    match &def.effect {
        SkillEffect::Melee { range, arc_deg } => {
            let targets: Vec<(Entity, u64, Pos, i32)> = collect_enemy_targets(world, &reg);
            let mut hits: Vec<(Entity, u64, Pos, i32)> = targets
                .into_iter()
                .filter(|(_, _, tp, tr)| {
                    pos.dist(*tp) <= i64::from(*range + *tr) && in_arc(pos, aim, *tp, *arc_deg)
                })
                .collect();
            hits.sort_by_key(|(_, id, _, _)| *id);
            for (entity, _, _, _) in hits {
                damage_enemy(
                    world,
                    entity,
                    stats.attack,
                    def.damage_multiplier_bp,
                    attack_element,
                    affinity_bp,
                    true,
                    EntityId::PLAYER.raw(),
                    def.status,
                );
            }
        }
        SkillEffect::Projectile {
            speed,
            lifetime_ticks,
            radius,
            aoe_radius,
        } => {
            let pid = alloc_entity(world);
            let dir = aim.normalized_to(*speed);
            let spawn_pos = Pos::new(
                pos.x + aim.x * (PLAYER_RADIUS + *radius) / 1000,
                pos.y + aim.y * (PLAYER_RADIUS + *radius) / 1000,
            );
            let (grid, gw, gh) = map_grid(world);
            let spawn_pos = if circle_collides(&grid, gw, gh, spawn_pos, *radius) {
                pos
            } else {
                spawn_pos
            };
            world.spawn((
                DomainEntity(pid),
                Position(spawn_pos),
                Facing(aim),
                Projectile {
                    owner: EntityId::PLAYER.raw(),
                    owner_is_player: true,
                    skill_id: skill_id.to_string(),
                    element: def.element,
                    multiplier_bp: def.damage_multiplier_bp,
                    affinity_bp,
                    dir,
                    radius: *radius,
                    aoe_radius: *aoe_radius,
                    expires_tick: tick + u64::from(*lifetime_ticks),
                    remaining_hits: 1,
                    status: def.status,
                    hit: Vec::new(),
                    attack: stats.attack,
                },
            ));
        }
        SkillEffect::Shield {
            base,
            spirit_bp,
            duration_ticks,
        } => {
            let raw = base + spirit_sense * spirit_bp / 10_000;
            let amount = scale_bp(raw, 10_000 + tech_combat.shield_bonus_bp);
            let amount = if def.element.is_some() {
                scale_bp(amount, affinity_bp)
            } else {
                amount
            };
            let mut applied = 0;
            if let Some(mut v) = world.get_mut::<Vitals>(pe) {
                let new_shield = v.shield.max(amount);
                applied = new_shield - v.shield;
                v.shield = new_shield;
                v.shield_expires_tick = tick + u64::from(*duration_ticks);
            }
            emit(
                world,
                EventKind::StatusApplied {
                    target: EntityId::PLAYER.raw(),
                    status: "shield".into(),
                },
            );
            toast(
                world,
                format!(
                    "灵盾术：护盾 {amount}（持续 {} 秒）",
                    f64::from(*duration_ticks) / 60.0
                ),
                "good",
            );
            let _ = applied;
        }
        SkillEffect::Dash { distance, ticks } => {
            let ticks = (*ticks).max(1);
            let per_tick = (*distance / ticks as i32).max(1);
            let mut pd = world.resource_mut::<PlayerData>();
            pd.dash = Some(DashState {
                dir: aim,
                ticks_left: ticks,
                per_tick,
            });
            pd.facing = aim;
        }
        SkillEffect::Beam { range, width } => {
            let (grid, gw, gh) = map_grid(world);
            let endpoint = beam_endpoint(&grid, gw, gh, pos, aim, *range);
            let end_dist = pos.dist(endpoint);
            let mut hits: Vec<(Entity, u64, Pos, i32)> = collect_enemy_targets(world, &reg)
                .into_iter()
                .filter(|(_, _, tp, tr)| in_beam(pos, aim, end_dist, *width, *tp, *tr))
                .collect();
            hits.sort_by_key(|(_, id, _, _)| *id);
            emit(
                world,
                EventKind::BeamFired {
                    caster: EntityId::PLAYER.raw(),
                    skill: skill_id.to_string(),
                    from: pos,
                    to: endpoint,
                    width: *width,
                    element: def.element.map(|e| e.id().to_string()),
                },
            );
            for (entity, _, _, _) in hits {
                damage_enemy(
                    world,
                    entity,
                    stats.attack,
                    def.damage_multiplier_bp,
                    attack_element,
                    affinity_bp,
                    true,
                    EntityId::PLAYER.raw(),
                    def.status,
                );
            }
        }
        SkillEffect::Heal { base, spirit_bp } => {
            let raw = base + spirit_sense * spirit_bp / 10_000;
            let raw = scale_bp(raw, 10_000 + tech_combat.heal_bonus_bp);
            let amount = if def.element.is_some() {
                scale_bp(raw, affinity_bp)
            } else {
                raw
            };
            let (healed, cleansed) = {
                let mut healed = 0;
                if let Some(mut v) = world.get_mut::<Vitals>(pe) {
                    let before = v.hp;
                    v.hp = v.hp.saturating_add(amount).min(v.max_hp);
                    healed = (v.hp - before).max(0);
                }
                let mut pd = world.resource_mut::<PlayerData>();
                let cleansed = pd.statuses.len();
                pd.statuses.clear();
                (healed, cleansed)
            };
            if healed > 0 {
                emit(
                    world,
                    EventKind::Heal {
                        target: EntityId::PLAYER.raw(),
                        amount: healed,
                    },
                );
            }
            let mut msg = format!("{}：回复气血 {healed}", def.name);
            if cleansed > 0 {
                msg.push_str(&format!("，驱散 {cleansed} 种异常"));
            }
            toast(world, msg, "good");
        }
    }
    // v0.7.0：主修功法在施放匹配元素的神通后获得熟练点；被拒绝的施法不会到达这里。
    let active_id = world.resource::<PlayerData>().active_technique.clone();
    if let Some(id) = active_id
        && let Some(tech) = reg.technique(&id)
        && technique_matches_element(tech, def.element)
    {
        grant_technique_proficiency(world, &id, reg.proficiency().cast_gain);
    }
}

// ---------------------------------------------------------------------------
// 4. Enemy AI
// ---------------------------------------------------------------------------

struct EnemySnapshot {
    entity: Entity,
    id: u64,
    pos: Pos,
    hp: i32,
    max_hp: i32,
    def_id: String,
}

pub fn sys_enemy_ai(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let seed = world.resource::<WorldSeedRes>().0;
    let tick = tick_of(world);
    let pe = player_entity(world);
    let Some(player_pos) = world.get::<Position>(pe).map(|p| p.0) else {
        return;
    };
    let player_alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    let (grid, gw, gh) = map_grid(world);

    let list: Vec<EnemySnapshot> = {
        let mut q = world.query::<(Entity, &DomainEntity, &Position, &Vitals, &Enemy)>();
        q.iter(world)
            .map(|(e, id, p, v, en)| EnemySnapshot {
                entity: e,
                id: id.0,
                pos: p.0,
                hp: v.hp,
                max_hp: v.max_hp,
                def_id: en.def_id.clone(),
            })
            .collect()
    };

    for snap in list {
        if snap.hp <= 0 {
            continue;
        }
        let Some(def) = reg.enemy(&snap.def_id).cloned() else {
            continue;
        };
        let Some(mut en) = world.get::<Enemy>(snap.entity).cloned() else {
            continue;
        };
        let mut epos = snap.pos;
        let dist = epos.dist(player_pos);
        let radius = def.radius;
        let chilled = en
            .statuses
            .iter()
            .any(|s| s.kind == StatusKind::Chill && tick < s.expires_tick);
        let move_speed = if chilled {
            scale_bp(def.move_speed, CHILL_SPEED_BP)
        } else {
            def.move_speed
        };

        if en.hidden {
            let ambush = i64::from(def.ambush_radius.unwrap_or(0));
            if dist <= ambush {
                en.hidden = false;
                en.aggro = true;
                en.state = AiState::Chase;
                toast(world, format!("{} 从暗处扑出！", def.name), "warn");
            } else {
                continue;
            }
        }
        if !en.aggro && dist <= i64::from(def.aggro_radius) {
            en.aggro = true;
            en.state = AiState::Chase;
        }
        if !en.aggro {
            continue;
        }

        // Boss phase transition and one-time summon.
        if def.kind == EnemyKind::Boss {
            if en.phase == 1
                && let Some(bp) = def.boss_phase2_hp_bp
                && i64::from(snap.hp) * 10_000 <= i64::from(snap.max_hp) * i64::from(bp)
            {
                en.phase = 2;
                en.next_slam_tick = tick + 60;
                emit(
                    world,
                    EventKind::BossPhase {
                        entity: snap.id,
                        phase: 2,
                    },
                );
                toast(world, format!("{} 狂暴了！", def.name), "warn");
            }
            if let Some(sum) = &def.boss_summon
                && !en.summoned
                && i64::from(snap.hp) * 10_000 <= i64::from(snap.max_hp) * i64::from(sum.hp_bp)
            {
                en.summoned = true;
                let offsets = [
                    (1500, 0),
                    (-1500, 0),
                    (0, 1500),
                    (0, -1500),
                    (1100, 1100),
                    (-1100, 1100),
                    (1100, -1100),
                    (-1100, -1100),
                ];
                for k in 0..sum.count as usize {
                    let (ox, oy) = offsets[k % offsets.len()];
                    let cand = Pos::new(epos.x + ox, epos.y + oy);
                    let spawn_pos = if circle_collides(&grid, gw, gh, cand, 320) {
                        epos
                    } else {
                        cand
                    };
                    let new_id = alloc_entity(world);
                    if let Some(new_entity) =
                        spawn_enemy(world, &reg, new_id, &sum.enemy, spawn_pos, true)
                        && let Some(mut e2) = world.get_mut::<Enemy>(new_entity)
                    {
                        e2.aggro = true;
                        e2.state = AiState::Chase;
                    }
                }
                toast(world, format!("{} 召来了狼群！", def.name), "warn");
            }
        }

        match en.state {
            AiState::Windup => {
                if let Some(pending) = en.pending.clone() {
                    let hit_at = match &pending {
                        PendingAttack::Melee { hit_at, .. }
                        | PendingAttack::Ranged { hit_at, .. }
                        | PendingAttack::Slam { hit_at, .. }
                        | PendingAttack::Charge { hit_at, .. } => *hit_at,
                    };
                    if tick >= hit_at {
                        match pending {
                            PendingAttack::Melee { range, mult_bp, .. } => {
                                if player_alive && dist <= i64::from(range + PLAYER_RADIUS) {
                                    let f = world
                                        .get::<Facing>(snap.entity)
                                        .map(|f| f.0)
                                        .unwrap_or(Vec2::new(0, 1000));
                                    let d = dir_towards(epos, player_pos);
                                    if f.dot(d) >= 0 {
                                        damage_player(
                                            world,
                                            def.attack,
                                            mult_bp,
                                            Some(def.element),
                                            10_000,
                                            false,
                                            snap.id,
                                            None,
                                        );
                                    }
                                }
                                en.state = AiState::Recover;
                                en.recovery_end_tick = tick + u64::from(def.recovery_ticks);
                                en.next_attack_tick = tick + u64::from(def.attack_cooldown_ticks);
                                en.pending = None;
                            }
                            PendingAttack::Ranged { dir, .. } => {
                                let speed = def.projectile_speed.unwrap_or(150);
                                let lifetime = def.projectile_lifetime_ticks.unwrap_or(50);
                                let pradius = def.projectile_radius.unwrap_or(250);
                                let pid = alloc_entity(world);
                                let spawn_pos = Pos::new(
                                    epos.x + dir.x * (radius + pradius) / 1000,
                                    epos.y + dir.y * (radius + pradius) / 1000,
                                );
                                let spawn_pos =
                                    if circle_collides(&grid, gw, gh, spawn_pos, pradius) {
                                        epos
                                    } else {
                                        spawn_pos
                                    };
                                world.spawn((
                                    DomainEntity(pid),
                                    Position(spawn_pos),
                                    Facing(dir),
                                    Projectile {
                                        owner: snap.id,
                                        owner_is_player: false,
                                        skill_id: format!("{}.ranged", def.id),
                                        element: Some(def.element),
                                        multiplier_bp: def.damage_multiplier_bp,
                                        affinity_bp: 10_000,
                                        dir: dir.normalized_to(speed),
                                        radius: pradius,
                                        aoe_radius: 0,
                                        expires_tick: tick + u64::from(lifetime),
                                        remaining_hits: 1,
                                        status: def.status,
                                        hit: Vec::new(),
                                        attack: def.attack,
                                    },
                                ));
                                en.state = AiState::Recover;
                                en.recovery_end_tick = tick + u64::from(def.recovery_ticks);
                                en.next_attack_tick = tick + u64::from(def.attack_cooldown_ticks);
                                en.pending = None;
                            }
                            PendingAttack::Slam {
                                pos: slam_pos,
                                radius: slam_r,
                                mult_bp,
                                ..
                            } => {
                                if player_alive
                                    && player_pos.dist(slam_pos)
                                        <= i64::from(slam_r + PLAYER_RADIUS)
                                {
                                    damage_player(
                                        world,
                                        def.attack,
                                        mult_bp,
                                        Some(def.element),
                                        10_000,
                                        false,
                                        snap.id,
                                        None,
                                    );
                                }
                                en.state = AiState::Recover;
                                en.recovery_end_tick = tick + u64::from(def.recovery_ticks);
                                en.next_slam_tick = tick
                                    + u64::from(
                                        def.boss_slam.map(|s| s.cooldown_ticks).unwrap_or(240),
                                    );
                                en.next_attack_tick = tick + u64::from(def.attack_cooldown_ticks);
                                en.pending = None;
                            }
                            PendingAttack::Charge { dir, mult_bp, .. } => {
                                en.state = AiState::Charging;
                                en.charge_dir = dir;
                                en.charge_hit = false;
                                en.charge_mult_bp = mult_bp;
                                en.charge_until_tick = tick
                                    + u64::from(def.boss_charge.map(|c| c.max_ticks).unwrap_or(40));
                                en.pending = None;
                            }
                        }
                    }
                }
            }
            AiState::Charging => {
                let speed = def.boss_charge.map(|c| c.speed).unwrap_or(100);
                let delta = Vec2::new(
                    en.charge_dir.x * speed / 1000,
                    en.charge_dir.y * speed / 1000,
                );
                let np = move_circle(&grid, gw, gh, epos, delta, radius);
                let blocked = np == epos;
                epos = np;
                if player_alive
                    && !en.charge_hit
                    && epos.dist(player_pos) <= i64::from(radius + PLAYER_RADIUS + 100)
                {
                    en.charge_hit = true;
                    damage_player(
                        world,
                        def.attack,
                        en.charge_mult_bp,
                        Some(def.element),
                        10_000,
                        false,
                        snap.id,
                        None,
                    );
                }
                if blocked || tick >= en.charge_until_tick {
                    en.state = AiState::Recover;
                    en.recovery_end_tick = tick + u64::from(def.recovery_ticks);
                    en.next_charge_tick =
                        tick + u64::from(def.boss_charge.map(|c| c.cooldown_ticks).unwrap_or(300));
                }
            }
            AiState::Recover => {
                if tick >= en.recovery_end_tick {
                    en.state = AiState::Chase;
                }
            }
            AiState::Idle | AiState::Chase => {
                let d = dir_towards(epos, player_pos);
                if d.length() > 0
                    && let Some(mut f) = world.get_mut::<Facing>(snap.entity)
                {
                    f.0 = d;
                }
                let mut started = false;
                if def.kind == EnemyKind::Boss {
                    if let Some(slam) = def.boss_slam
                        && en.phase >= 2
                        && tick >= en.next_slam_tick
                        && dist <= i64::from(slam.radius)
                    {
                        en.pending = Some(PendingAttack::Slam {
                            hit_at: tick + u64::from(slam.windup_ticks),
                            pos: epos,
                            radius: slam.radius,
                            mult_bp: slam.damage_multiplier_bp,
                        });
                        en.state = AiState::Windup;
                        started = true;
                        emit(
                            world,
                            EventKind::Telegraph {
                                entity: snap.id,
                                shape: "circle".into(),
                                pos: epos,
                                radius: slam.radius,
                                ticks: slam.windup_ticks,
                            },
                        );
                    }
                    if !started
                        && let Some(ch) = def.boss_charge
                        && tick >= en.next_charge_tick
                        && dist > 2500
                        && dist <= i64::from(def.aggro_radius)
                        && d.length() > 0
                    {
                        en.pending = Some(PendingAttack::Charge {
                            hit_at: tick + u64::from(ch.windup_ticks),
                            dir: d,
                            mult_bp: ch.damage_multiplier_bp,
                        });
                        en.state = AiState::Windup;
                        started = true;
                        emit(
                            world,
                            EventKind::Telegraph {
                                entity: snap.id,
                                shape: "line".into(),
                                pos: epos,
                                radius: ch.speed * ch.max_ticks as i32,
                                ticks: ch.windup_ticks,
                            },
                        );
                    }
                }
                if !started
                    && def.kind == EnemyKind::Ranged
                    && tick >= en.next_attack_tick
                    && dist <= i64::from(def.attack_range)
                    && d.length() > 0
                {
                    en.pending = Some(PendingAttack::Ranged {
                        hit_at: tick + u64::from(def.windup_ticks),
                        dir: d,
                    });
                    en.state = AiState::Windup;
                    started = true;
                }
                if !started
                    && def.kind != EnemyKind::Ranged
                    && tick >= en.next_attack_tick
                    && dist <= i64::from(def.attack_range + PLAYER_RADIUS)
                {
                    en.pending = Some(PendingAttack::Melee {
                        hit_at: tick + u64::from(def.windup_ticks),
                        range: def.attack_range,
                        mult_bp: def.damage_multiplier_bp,
                    });
                    en.state = AiState::Windup;
                    started = true;
                }
                if !started {
                    let mut move_dir = Vec2::zero();
                    if def.kind == EnemyKind::Ranged {
                        let keep = def.keep_distance.unwrap_or(4500);
                        if dist < i64::from(keep - 600) {
                            move_dir = Vec2::new(-d.x, -d.y);
                        } else if dist > i64::from(keep + 1500) {
                            move_dir = d;
                        }
                    } else if dist > i64::from(def.attack_range) * 85 / 100 {
                        move_dir = d;
                    }
                    if move_dir.length() > 0 {
                        let delta = Vec2::new(
                            move_dir.x * move_speed / 1000,
                            move_dir.y * move_speed / 1000,
                        );
                        epos = move_circle(&grid, gw, gh, epos, delta, radius);
                    }
                }
            }
        }

        if let Some(mut p) = world.get_mut::<Position>(snap.entity) {
            p.0 = epos;
        }
        if let Some(mut e) = world.get_mut::<Enemy>(snap.entity) {
            *e = en;
        }
    }
    let _ = seed;
}

// ---------------------------------------------------------------------------
// 5. Projectiles
// ---------------------------------------------------------------------------

fn collect_enemy_targets(
    world: &mut World,
    reg: &dhx_content::ContentRegistry,
) -> Vec<(Entity, u64, Pos, i32)> {
    let mut q = world.query::<(Entity, &DomainEntity, &Position, &Enemy, &Vitals)>();
    q.iter(world)
        .filter(|(_, _, _, en, v)| v.hp > 0 && !en.hidden)
        .filter_map(|(e, id, p, en, _)| {
            let d = reg.enemy(&en.def_id)?;
            Some((e, id.0, p.0, d.radius))
        })
        .collect()
}

pub fn sys_projectiles(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let tick = tick_of(world);
    let pe = player_entity(world);
    let player_pos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let player_alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    let (grid, gw, gh) = map_grid(world);
    let list: Vec<(Entity, u64, Pos, Projectile)> = {
        let mut q = world.query::<(Entity, &DomainEntity, &Position, &Projectile)>();
        q.iter(world)
            .map(|(e, id, p, pr)| (e, id.0, p.0, (*pr).clone()))
            .collect()
    };
    for (entity, _pid, pos, pr) in list {
        if tick >= pr.expires_tick {
            world.despawn(entity);
            continue;
        }
        let new_pos = pos.offset(pr.dir);
        if circle_collides(&grid, gw, gh, new_pos, pr.radius) {
            if pr.aoe_radius > 0 && pr.owner_is_player {
                explode(world, &reg, &pr, new_pos);
            }
            world.despawn(entity);
            continue;
        }
        if pr.owner_is_player {
            let targets = collect_enemy_targets(world, &reg);
            if pr.aoe_radius > 0 {
                let touched = targets
                    .iter()
                    .any(|(_, _, tp, tr)| new_pos.dist(*tp) <= i64::from(pr.radius + *tr));
                if touched {
                    explode(world, &reg, &pr, new_pos);
                    world.despawn(entity);
                    continue;
                }
            } else {
                let mut best: Option<(Entity, i64)> = None;
                for (e, id, tp, tr) in &targets {
                    if pr.hit.contains(id) {
                        continue;
                    }
                    let d = new_pos.dist(*tp);
                    if d <= i64::from(pr.radius + *tr) && best.map(|(_, bd)| d < bd).unwrap_or(true)
                    {
                        best = Some((*e, d));
                    }
                }
                if let Some((target_entity, _)) = best {
                    damage_enemy(
                        world,
                        target_entity,
                        pr.attack,
                        pr.multiplier_bp,
                        pr.element,
                        pr.affinity_bp,
                        true,
                        pr.owner,
                        pr.status,
                    );
                    world.despawn(entity);
                    continue;
                }
            }
        } else if player_alive && new_pos.dist(player_pos) <= i64::from(pr.radius + PLAYER_RADIUS) {
            damage_player(
                world,
                pr.attack,
                pr.multiplier_bp,
                pr.element,
                pr.affinity_bp,
                false,
                pr.owner,
                pr.status,
            );
            world.despawn(entity);
            continue;
        }
        if let Some(mut p) = world.get_mut::<Position>(entity) {
            p.0 = new_pos;
        }
    }
}

fn explode(world: &mut World, reg: &dhx_content::ContentRegistry, pr: &Projectile, at: Pos) {
    let targets = collect_enemy_targets(world, reg);
    for (e, _, tp, tr) in targets {
        if at.dist(tp) <= i64::from(pr.aoe_radius + tr) {
            damage_enemy(
                world,
                e,
                pr.attack,
                pr.multiplier_bp,
                pr.element,
                pr.affinity_bp,
                true,
                pr.owner,
                pr.status,
            );
        }
    }
    emit(
        world,
        EventKind::Telegraph {
            entity: 0,
            shape: "explosion".into(),
            pos: at,
            radius: pr.aoe_radius,
            ticks: 0,
        },
    );
}

// ---------------------------------------------------------------------------
// Damage helpers
// ---------------------------------------------------------------------------

fn apply_status_to_enemy(
    world: &mut World,
    entity: Entity,
    eid: u64,
    st: StatusApplication,
    tick: u64,
) {
    let seed = world.resource::<WorldSeedRes>().0;
    let mut rng = DetRng::stream(seed, "status", tick, eid);
    if !rng.chance_bp(st.chance_bp) {
        return;
    }
    if let Some(mut en) = world.get_mut::<Enemy>(entity) {
        en.statuses.retain(|s| s.kind != st.kind);
        en.statuses.push(StatusInstance {
            kind: st.kind,
            damage_per_sec: st.damage_per_sec,
            expires_tick: tick + u64::from(st.duration_ticks),
            next_tick: tick + 60,
            source_is_player: true,
        });
    }
    emit(
        world,
        EventKind::StatusApplied {
            target: eid,
            status: st.kind.id().to_string(),
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn damage_enemy(
    world: &mut World,
    entity: Entity,
    attack: i32,
    multiplier_bp: i32,
    element: Option<dhx_model::Element>,
    affinity_bp: i32,
    can_crit: bool,
    source_id: u64,
    status: Option<StatusApplication>,
) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let seed = world.resource::<WorldSeedRes>().0;
    let tick = tick_of(world);
    let Some(def_id) = world.get::<Enemy>(entity).map(|e| e.def_id.clone()) else {
        return;
    };
    let Some(def) = reg.enemy(&def_id) else {
        return;
    };
    let Some(eid) = world.get::<DomainEntity>(entity).map(|d| d.0) else {
        return;
    };
    if world
        .get::<Vitals>(entity)
        .map(|v| v.hp <= 0)
        .unwrap_or(true)
    {
        return;
    }
    let pe = player_entity(world);
    let crit_bp = world.get::<CombatStats>(pe).map(|s| s.crit_bp).unwrap_or(0);
    let crit =
        can_crit && DetRng::stream(seed, "crit", tick, eid ^ source_id).chance_bp(crit_bp as u32);
    let mark_before = world
        .get::<Enemy>(entity)
        .and_then(|en| en.mark)
        .filter(|m| tick < m.expires_tick);
    let reaction = match (element, mark_before) {
        (Some(incoming), Some(mark)) => {
            reaction_between(mark.element, incoming).map(|kind| (mark.element, incoming, kind))
        }
        _ => None,
    };
    let ebp = element_and_affinity_bp(element, Some(def.element), affinity_bp);
    // 主修功法只增强与其灵根对应的直接元素伤害；相生/相克倍率在其后单独结算。
    let outgoing_bp = {
        let pd = world.resource::<PlayerData>();
        match active_technique_def(&reg, pd.active_technique.as_deref(), &pd.learned_techniques) {
            Some(tech)
                if element.is_some()
                    && tech.requires_element.is_some()
                    && tech.requires_element == element =>
            {
                let points = pd.technique_proficiency.get(&tech.id).copied().unwrap_or(0);
                let scaled = active_scaled_combat(tech, points, reg.proficiency());
                10_000 + scaled.element_damage_bp
            }
            _ => 10_000,
        }
    };
    let base_dmg = compute_damage(attack, multiplier_bp, ebp, crit, def.defense, false);
    let tech_dmg = scale_bp(base_dmg, outgoing_bp);
    let (dmg, bonus_damage) = match reaction {
        Some((_, _, kind)) => {
            let boosted = scale_bp(tech_dmg, kind.bonus_bp());
            (boosted, (boosted - tech_dmg).max(0))
        }
        None => (tech_dmg, 0),
    };
    let mut target_alive = false;
    if let Some(mut v) = world.get_mut::<Vitals>(entity) {
        v.hp -= dmg;
        target_alive = v.hp > 0;
    }
    emit(
        world,
        EventKind::Damage {
            source: source_id,
            target: eid,
            amount: dmg,
            absorbed: 0,
            crit,
            element: element.map(|e| e.id().to_string()),
        },
    );
    let mut mana_restored = 0;
    let mut interrupted = false;
    if let Some((previous, incoming, kind)) = reaction {
        match kind {
            ElementReactionKind::Resonance => {
                if let Some(mut v) = world.get_mut::<Vitals>(pe) {
                    let before = v.mp;
                    v.mp = v.mp.saturating_add(RESONANCE_MANA_GAIN).min(v.max_mp);
                    mana_restored = (v.mp - before).max(0);
                }
            }
            ElementReactionKind::Overcome => {
                if target_alive
                    && def.kind != EnemyKind::Boss
                    && let Some(mut en) = world.get_mut::<Enemy>(entity)
                    && matches!(en.state, AiState::Windup | AiState::Charging)
                {
                    en.pending = None;
                    en.state = AiState::Recover;
                    en.recovery_end_tick = tick + OVERCOME_STAGGER_TICKS;
                    en.charge_until_tick = tick;
                    interrupted = true;
                }
            }
        }
        if target_alive && let Some(mut en) = world.get_mut::<Enemy>(entity) {
            en.mark = None;
        }
        emit(
            world,
            EventKind::ElementReaction {
                target: eid,
                previous: previous.id().to_string(),
                incoming: incoming.id().to_string(),
                reaction: kind.id().to_string(),
                bonus_damage,
                mana_restored,
                interrupted,
            },
        );
    } else if target_alive
        && let Some(incoming) = element
        && let Some(mut en) = world.get_mut::<Enemy>(entity)
    {
        en.mark = Some(ElementMark {
            element: incoming,
            expires_tick: tick + MARK_DURATION_TICKS,
        });
    }
    if let Some(st) = status {
        apply_status_to_enemy(world, entity, eid, st, tick);
    }
}

fn apply_status_to_player(
    world: &mut World,
    st: StatusApplication,
    tick: u64,
    source_is_player: bool,
) {
    let seed = world.resource::<WorldSeedRes>().0;
    let mut rng = DetRng::stream(seed, "pstatus", tick, 0);
    if !rng.chance_bp(st.chance_bp) {
        return;
    }
    {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.statuses.retain(|s| s.kind != st.kind);
        pd.statuses.push(StatusInstance {
            kind: st.kind,
            damage_per_sec: st.damage_per_sec,
            expires_tick: tick + u64::from(st.duration_ticks),
            next_tick: tick + 60,
            source_is_player,
        });
    }
    emit(
        world,
        EventKind::StatusApplied {
            target: EntityId::PLAYER.raw(),
            status: st.kind.id().to_string(),
        },
    );
}

#[allow(clippy::too_many_arguments)]
fn damage_player(
    world: &mut World,
    attack: i32,
    multiplier_bp: i32,
    element: Option<dhx_model::Element>,
    affinity_bp: i32,
    is_crit: bool,
    source_id: u64,
    status: Option<StatusApplication>,
) {
    let tick = tick_of(world);
    let pe = player_entity(world);
    let Some(stats) = world.get::<CombatStats>(pe).copied() else {
        return;
    };
    let defending = world.resource::<PlayerData>().defending;
    let ebp = element_and_affinity_bp(element, None, affinity_bp);
    let dmg = compute_damage(
        attack,
        multiplier_bp,
        ebp,
        is_crit,
        stats.defense,
        defending,
    );
    let mut absorbed = 0;
    let mut hp_loss = dmg;
    let mut shield_broken = false;
    if let Some(mut v) = world.get_mut::<Vitals>(pe) {
        if v.hp <= 0 {
            return;
        }
        if v.shield > 0 {
            absorbed = v.shield.min(dmg);
            v.shield -= absorbed;
            hp_loss = dmg - absorbed;
            if v.shield == 0 {
                shield_broken = true;
            }
        }
        v.hp -= hp_loss;
    }
    emit(
        world,
        EventKind::Damage {
            source: source_id,
            target: EntityId::PLAYER.raw(),
            amount: hp_loss,
            absorbed,
            crit: is_crit,
            element: element.map(|e| e.id().to_string()),
        },
    );
    if shield_broken {
        emit(
            world,
            EventKind::ShieldBroken {
                target: EntityId::PLAYER.raw(),
            },
        );
        toast(world, "护盾破碎！", "warn");
    }
    if let Some(st) = status {
        apply_status_to_player(world, st, tick, false);
    }
}

// ---------------------------------------------------------------------------
// 6. Statuses
// ---------------------------------------------------------------------------

pub fn sys_statuses(world: &mut World) {
    let tick = tick_of(world);
    let enemies: Vec<(Entity, u64)> = {
        let mut q = world.query_filtered::<(Entity, &DomainEntity), With<Enemy>>();
        q.iter(world).map(|(e, id)| (e, id.0)).collect()
    };
    for (entity, eid) in enemies {
        let Some(mut en) = world.get::<Enemy>(entity).cloned() else {
            continue;
        };
        let mut dmg = 0;
        for st in en.statuses.iter_mut() {
            if tick >= st.expires_tick {
                continue;
            }
            if tick >= st.next_tick {
                dmg += st.damage_per_sec;
                st.next_tick = tick + 60;
            }
        }
        en.statuses.retain(|s| tick < s.expires_tick);
        if dmg > 0
            && let Some(mut v) = world.get_mut::<Vitals>(entity)
            && v.hp > 0
        {
            v.hp -= dmg;
            emit(
                world,
                EventKind::Damage {
                    source: 0,
                    target: eid,
                    amount: dmg,
                    absorbed: 0,
                    crit: false,
                    element: None,
                },
            );
        }
        if let Some(mut e) = world.get_mut::<Enemy>(entity) {
            *e = en;
        }
    }

    // Player statuses
    let (statuses, mut dmg) = {
        let pd = world.resource::<PlayerData>();
        let mut d = 0;
        let mut list = pd.statuses.clone();
        for st in list.iter_mut() {
            if tick < st.expires_tick && tick >= st.next_tick {
                d += st.damage_per_sec;
                st.next_tick = tick + 60;
            }
        }
        list.retain(|s| tick < s.expires_tick);
        (list, d)
    };
    {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.statuses = statuses;
    }
    if dmg > 0 {
        let pe = player_entity(world);
        let mut applied = 0;
        if let Some(mut v) = world.get_mut::<Vitals>(pe)
            && v.hp > 0
        {
            applied = dmg.min(v.hp.max(0));
            v.hp -= dmg;
        }
        let _ = applied;
        emit(
            world,
            EventKind::Damage {
                source: 0,
                target: EntityId::PLAYER.raw(),
                amount: dmg,
                absorbed: 0,
                crit: false,
                element: None,
            },
        );
    }
    let _ = &mut dmg;
}

// ---------------------------------------------------------------------------
// 7. Deaths, loot, karma, quest progress, player respawn
// ---------------------------------------------------------------------------

pub fn sys_deaths(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let seed = world.resource::<WorldSeedRes>().0;
    let tick = tick_of(world);
    let wm = world.resource::<ClockRes>().world_minute;
    let dead_list: Vec<(Entity, u64, Pos, String, bool)> = {
        let mut q = world.query::<(Entity, &DomainEntity, &Position, &Vitals, &Enemy)>();
        q.iter(world)
            .filter(|(_, _, _, v, _)| v.hp <= 0)
            .map(|(e, id, p, _, en)| (e, id.0, p.0, en.def_id.clone(), en.kind == EnemyKind::Boss))
            .collect()
    };
    for (entity, id, pos, def_id, is_boss) in dead_list {
        if world.resource::<DeadEnemies>().ids.contains(&id) {
            world.despawn(entity);
            continue;
        }
        world.resource_mut::<DeadEnemies>().ids.insert(id);
        let Some(def) = reg.enemy(&def_id).cloned() else {
            world.despawn(entity);
            continue;
        };
        emit(
            world,
            EventKind::Death {
                entity: id,
                def_id: def_id.clone(),
                name: def.name.clone(),
                is_boss,
            },
        );
        if def.karma_reward > 0 {
            let reason = format!("击败{}，解除其对村落的危害", def.name);
            let total = {
                let mut pd = world.resource_mut::<PlayerData>();
                pd.karma += def.karma_reward;
                pd.karma
            };
            world.resource_mut::<KarmaLog>().ledger.push(KarmaEntry {
                tick,
                world_minute: wm,
                kind: "merit".to_string(),
                amount: def.karma_reward,
                reason: reason.clone(),
                total_after: total,
            });
            emit(
                world,
                EventKind::KarmaGained {
                    amount: def.karma_reward,
                    reason,
                    total,
                },
            );
        }
        if def.sin_reward > 0 {
            let reason = format!("击杀{}带来的业障", def.name);
            let total = {
                let mut pd = world.resource_mut::<PlayerData>();
                pd.sin += def.sin_reward;
                pd.sin
            };
            world.resource_mut::<KarmaLog>().ledger.push(KarmaEntry {
                tick,
                world_minute: wm,
                kind: "sin".to_string(),
                amount: def.sin_reward,
                reason: reason.clone(),
                total_after: total,
            });
            emit(
                world,
                EventKind::SinGained {
                    amount: def.sin_reward,
                    reason,
                    total,
                },
            );
        }
        if def.copper > 0 {
            let total = {
                let mut pd = world.resource_mut::<PlayerData>();
                pd.copper = pd.copper.saturating_add(def.copper);
                pd.copper
            };
            emit(
                world,
                EventKind::CopperGained {
                    amount: def.copper,
                    total,
                },
            );
        }
        // Loot rolls use an independent stream per enemy + loot index.
        let map_id = world.resource::<CurrentMap>().id.clone();
        let (grid, gw, gh) = map_grid(world);
        for (idx, entry) in def.loot.iter().enumerate() {
            let mut rng = DetRng::stream(seed, "loot", id, idx as u64);
            if !rng.chance_bp(entry.chance_bp) {
                continue;
            }
            let qty = rng.range_inclusive(entry.min, entry.max);
            let off = Vec2::new(rng.below(801) as i32 - 400, rng.below(801) as i32 - 400);
            let cand = Pos::new(pos.x + off.x, pos.y + off.y);
            let drop_pos = if circle_collides(&grid, gw, gh, cand, 100) {
                pos
            } else {
                cand
            };
            let drop_id = alloc_entity(world);
            let d = DropSave {
                id: drop_id,
                map: map_id.clone(),
                item_def: entry.item.clone(),
                quantity: qty,
                pos: drop_pos,
            };
            world
                .resource_mut::<DropRegistry>()
                .drops
                .insert(drop_id, d);
            world.spawn((DomainEntity(drop_id), Position(drop_pos), DropTag));
            let name = reg
                .item(&entry.item)
                .map(|i| i.name.clone())
                .unwrap_or_else(|| entry.item.clone());
            emit(
                world,
                EventKind::LootDropped {
                    drop: drop_id,
                    item: entry.item.clone(),
                    name,
                    quantity: qty,
                    pos: drop_pos,
                },
            );
        }
        world.despawn(entity);
        update_quest_progress(world, &def_id);
    }

    // Player death -> wounded and carried back to the village.
    let pe = player_entity(world);
    let player_dead = world.get::<Vitals>(pe).map(|v| v.hp <= 0).unwrap_or(false);
    if player_dead
        && !world
            .resource::<PlayerData>()
            .cultivation
            .lifespan_death_fired
    {
        let lost = {
            let mut pd = world.resource_mut::<PlayerData>();
            let lost = pd.copper / 10;
            pd.copper -= lost;
            pd.cast = None;
            pd.dash = None;
            pd.statuses.clear();
            pd.defending = false;
            pd.meditating = false;
            lost
        };
        emit(
            world,
            EventKind::PlayerDied {
                reason: "重伤".to_string(),
            },
        );
        let (max_hp, max_mp) = world
            .get::<Vitals>(pe)
            .map(|v| (v.max_hp, v.max_mp))
            .unwrap_or((300, 150));
        if let Some(mut v) = world.get_mut::<Vitals>(pe) {
            v.hp = (max_hp / 2).max(1);
            v.mp = max_mp / 2;
            v.shield = 0;
            v.shield_expires_tick = 0;
        }
        let home = reg
            .map("map.shidengdu")
            .map(|m| m.spawn)
            .unwrap_or([20, 15]);
        let _ = travel_to(world, "map.shidengdu", home);
        emit(
            world,
            EventKind::PlayerRespawned {
                map: "map.shidengdu".to_string(),
            },
        );
        toast(
            world,
            format!("你重伤昏迷，被村民抬回石灯渡，损失 {lost} 铜钱。"),
            "warn",
        );
    }
}

fn update_quest_progress(world: &mut World, enemy_def_id: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let mut completed: Vec<String> = Vec::new();
    {
        let mut ql = world.resource_mut::<QuestLog>();
        for q in ql.quests.iter_mut() {
            if q.state != QuestState::Active {
                continue;
            }
            let Some(def) = reg.quest(&q.id) else {
                continue;
            };
            for (i, obj) in def.objectives.iter().enumerate() {
                let QuestObjective::Defeat { enemy, count, .. } = obj;
                if enemy == enemy_def_id
                    && let Some(p) = q.progress.get_mut(i)
                    && *p < *count
                {
                    *p += 1;
                }
            }
            let done = def.objectives.iter().enumerate().all(|(i, obj)| {
                let QuestObjective::Defeat { count, .. } = obj;
                q.progress.get(i).copied().unwrap_or(0) >= *count
            });
            if done {
                q.state = QuestState::Completed;
                completed.push(q.id.clone());
            }
        }
    }
    for id in completed {
        let name = reg.quest(&id).map(|q| q.name.clone()).unwrap_or_default();
        emit(
            world,
            EventKind::QuestCompleted {
                quest: id.clone(),
                name: name.clone(),
            },
        );
        toast(
            world,
            format!("悬赏目标完成：{name}。返回石灯渡悬赏板领奖。"),
            "good",
        );
    }
}

// ---------------------------------------------------------------------------
// 8. Pickup
// ---------------------------------------------------------------------------

pub fn sys_pickup(world: &mut World) {
    let pe = player_entity(world);
    let alive = world.get::<Vitals>(pe).map(|v| v.hp > 0).unwrap_or(false);
    if !alive {
        return;
    }
    let Some(ppos) = world.get::<Position>(pe).map(|p| p.0) else {
        return;
    };
    let drops: Vec<(u64, Pos)> = {
        let mut q = world.query_filtered::<(&DomainEntity, &Position), With<DropTag>>();
        q.iter(world).map(|(id, p)| (id.0, p.0)).collect()
    };
    let mut list = drops;
    list.sort_by_key(|(id, _)| *id);
    for (drop_id, dpos) in list {
        if ppos.dist(dpos) <= PICKUP_RADIUS {
            pickup_drop(world, drop_id);
        }
    }
}

fn add_item_to_inventory(
    pd: &mut PlayerData,
    reg: &dhx_content::ContentRegistry,
    def_id: &str,
    qty: u32,
) -> u32 {
    let Some(def) = reg.item(def_id) else {
        return 0;
    };
    let mut remaining = qty;
    if def.max_stack > 1 {
        for inst in pd.inventory.iter_mut() {
            if remaining == 0 {
                break;
            }
            if inst.def_id == def_id && inst.quantity < def.max_stack {
                let space = def.max_stack - inst.quantity;
                let add = space.min(remaining);
                inst.quantity += add;
                remaining -= add;
            }
        }
    }
    while remaining > 0 && pd.inventory.len() < MAX_INVENTORY_SLOTS {
        let add = remaining.min(def.max_stack);
        let id = pd.next_item_id;
        pd.next_item_id += 1;
        pd.inventory.push(ItemInstance {
            id,
            def_id: def_id.to_string(),
            quantity: add,
        });
        remaining -= add;
    }
    qty - remaining
}

fn pickup_drop(world: &mut World, drop_id: u64) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(rec) = world
        .resource::<DropRegistry>()
        .drops
        .get(&drop_id)
        .cloned()
    else {
        return;
    };
    let Some(def) = reg.item(&rec.item_def) else {
        return;
    };
    let picked = {
        let mut pd = world.resource_mut::<PlayerData>();
        add_item_to_inventory(&mut pd, &reg, &rec.item_def, rec.quantity)
    };
    if picked == 0 {
        let tick = tick_of(world);
        let mut last = world.resource_mut::<ToastThrottle>();
        if tick.saturating_sub(last.0) >= 120 {
            last.0 = tick;
            toast(world, "背包已满，无法拾取。", "warn");
        }
        return;
    }
    let remaining = rec.quantity - picked;
    if remaining == 0 {
        world.resource_mut::<DropRegistry>().drops.remove(&drop_id);
        let entity: Option<Entity> = {
            let mut q = world.query_filtered::<(Entity, &DomainEntity), With<DropTag>>();
            q.iter(world)
                .find(|(_, id)| id.0 == drop_id)
                .map(|(e, _)| e)
        };
        if let Some(e) = entity {
            world.despawn(e);
        }
    } else if let Some(d) = world.resource_mut::<DropRegistry>().drops.get_mut(&drop_id) {
        d.quantity = remaining;
    }
    emit(
        world,
        EventKind::ItemPicked {
            item: rec.item_def.clone(),
            name: def.name.clone(),
            quantity: picked,
        },
    );
}

// ---------------------------------------------------------------------------
// 9. Inventory / equipment / consumables
// ---------------------------------------------------------------------------

pub fn recompute_player_stats(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let (attrs, eq, inv, combat) = {
        let pd = world.resource::<PlayerData>();
        let active =
            active_technique_def(&reg, pd.active_technique.as_deref(), &pd.learned_techniques);
        (
            pd.attributes,
            pd.equipment.clone(),
            pd.inventory.clone(),
            active.map(|t| {
                let points = pd.technique_proficiency.get(&t.id).copied().unwrap_or(0);
                active_scaled_combat(t, points, reg.proficiency())
            }),
        )
    };
    let bonus = equipment_bonuses(&reg, &eq, &inv);
    let (max_hp, max_mp, stats) = derived_stats_with_technique(attrs, &bonus, combat.as_ref());
    let pe = player_entity(world);
    if let Some(mut v) = world.get_mut::<Vitals>(pe) {
        v.max_hp = max_hp;
        v.max_mp = max_mp;
        v.hp = v.hp.clamp(0, max_hp);
        v.mp = v.mp.clamp(0, max_mp);
    }
    if let Some(mut s) = world.get_mut::<CombatStats>(pe) {
        *s = stats;
    }
}

fn equip_item(world: &mut World, item_id: u64) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let def_id = {
        let pd = world.resource::<PlayerData>();
        pd.inventory
            .iter()
            .find(|i| i.id == item_id)
            .map(|i| i.def_id.clone())
    };
    let Some(def_id) = def_id else {
        error_event(world, "no_such_item", "背包中没有这件物品");
        return;
    };
    let Some(def) = reg.item(&def_id).cloned() else {
        error_event(world, "unknown_item", "未知物品定义");
        return;
    };
    if def.kind != ItemKind::Equipment {
        error_event(world, "not_equipment", "该物品不可装备");
        return;
    }
    let Some(slot_kind) = def.slot else {
        error_event(world, "not_equipment", "该物品没有装备槽");
        return;
    };
    let target_slot = {
        let mut pd = world.resource_mut::<PlayerData>();
        let slot = match slot_kind.default_slot() {
            Some(s) => s,
            None => {
                if pd.equipment.accessory1.is_none() {
                    EquipSlot::Accessory1
                } else if pd.equipment.accessory2.is_none() {
                    EquipSlot::Accessory2
                } else {
                    EquipSlot::Accessory1
                }
            }
        };
        pd.equipment.set(slot, Some(item_id));
        slot
    };
    recompute_player_stats(world);
    emit(
        world,
        EventKind::ItemEquipped {
            slot: target_slot,
            item: def.id.clone(),
            name: def.name.clone(),
        },
    );
    toast(
        world,
        format!("装备了 {}（{}）", def.name, target_slot.label_zh()),
        "info",
    );
}

fn unequip_item(world: &mut World, slot: EquipSlot) {
    let had = {
        let mut pd = world.resource_mut::<PlayerData>();
        let had = pd.equipment.get(slot).is_some();
        pd.equipment.set(slot, None);
        had
    };
    if !had {
        error_event(world, "empty_slot", "该装备槽为空");
        return;
    }
    recompute_player_stats(world);
    emit(world, EventKind::ItemUnequipped { slot });
}

fn use_item(world: &mut World, item_id: u64) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let def_id = {
        let pd = world.resource::<PlayerData>();
        pd.inventory
            .iter()
            .find(|i| i.id == item_id)
            .map(|i| i.def_id.clone())
    };
    let Some(def_id) = def_id else {
        error_event(world, "no_such_item", "背包中没有这件物品");
        return;
    };
    let Some(def) = reg.item(&def_id).cloned() else {
        error_event(world, "unknown_item", "未知物品定义");
        return;
    };
    let Some(effect) = def.use_effect else {
        error_event(world, "not_consumable", "该物品无法使用");
        return;
    };
    let pe = player_entity(world);
    let mut used = false;
    let mut healed = 0;
    let mut mana_gain = 0;
    match effect {
        UseEffect::Heal { hp } => {
            if let Some(mut v) = world.get_mut::<Vitals>(pe)
                && v.hp > 0
                && v.hp < v.max_hp
            {
                let before = v.hp;
                v.hp = (v.hp + hp).min(v.max_hp);
                healed = v.hp - before;
                used = true;
            }
            if used {
                emit(
                    world,
                    EventKind::Heal {
                        target: EntityId::PLAYER.raw(),
                        amount: healed,
                    },
                );
            } else {
                error_event(world, "no_effect", "气血已满，无需服药");
            }
        }
        UseEffect::RestoreMana { mp } => {
            if let Some(mut v) = world.get_mut::<Vitals>(pe)
                && v.hp > 0
                && v.mp < v.max_mp
            {
                let before = v.mp;
                v.mp = (v.mp + mp).min(v.max_mp);
                mana_gain = v.mp - before;
                used = true;
            }
            if used {
                toast(
                    world,
                    format!("服下{}，回复 {} 点灵力。", def.name, mana_gain),
                    "good",
                );
            } else {
                error_event(world, "no_effect", "灵力已满，无需服用");
            }
        }
        UseEffect::RestoreBoth { hp, mp } => {
            if let Some(mut v) = world.get_mut::<Vitals>(pe)
                && v.hp > 0
                && (v.hp < v.max_hp || v.mp < v.max_mp)
            {
                let before_hp = v.hp;
                let before_mp = v.mp;
                v.hp = (v.hp + hp).min(v.max_hp);
                v.mp = (v.mp + mp).min(v.max_mp);
                healed = v.hp - before_hp;
                mana_gain = v.mp - before_mp;
                used = true;
            }
            if used {
                if healed > 0 {
                    emit(
                        world,
                        EventKind::Heal {
                            target: EntityId::PLAYER.raw(),
                            amount: healed,
                        },
                    );
                }
                toast(
                    world,
                    format!(
                        "服下{}，回复 {} 点气血、{} 点灵力。",
                        def.name, healed, mana_gain
                    ),
                    "good",
                );
            } else {
                error_event(world, "no_effect", "气血与灵力已满，无需服用");
            }
        }
    }
    if !used {
        return;
    }
    {
        let mut pd = world.resource_mut::<PlayerData>();
        if let Some(inst) = pd.inventory.iter_mut().find(|i| i.id == item_id) {
            inst.quantity = inst.quantity.saturating_sub(1);
        }
        pd.inventory.retain(|i| i.quantity > 0);
    }
    emit(
        world,
        EventKind::ItemUsed {
            item: def.id.clone(),
            name: def.name.clone(),
        },
    );
}

// ---------------------------------------------------------------------------
// 9b. Shared production executor (v0.6.0): alchemy / forging
// ---------------------------------------------------------------------------

pub(crate) fn count_item(pd: &PlayerData, def_id: &str) -> u32 {
    pd.inventory
        .iter()
        .filter(|i| i.def_id == def_id)
        .fold(0u32, |acc, i| acc.saturating_add(i.quantity))
}

pub(crate) fn consume_item(pd: &mut PlayerData, def_id: &str, mut qty: u32) -> bool {
    if count_item(pd, def_id) < qty {
        return false;
    }
    for inst in pd.inventory.iter_mut().filter(|i| i.def_id == def_id) {
        let take = inst.quantity.min(qty);
        inst.quantity -= take;
        qty -= take;
        if qty == 0 {
            break;
        }
    }
    pd.inventory.retain(|i| i.quantity > 0);
    true
}

/// 将产物尝试加入试算背包；仅当全部数量都能放下才提交。
pub(crate) fn try_add_outputs(
    pd: &mut PlayerData,
    reg: &dhx_content::ContentRegistry,
    outputs: &[RecipeIO],
) -> bool {
    let mut trial = pd.clone();
    for io in outputs {
        if add_item_to_inventory(&mut trial, reg, &io.item, io.qty) != io.qty {
            return false;
        }
    }
    pd.inventory = trial.inventory;
    pd.next_item_id = trial.next_item_id;
    true
}

fn at_station(world: &mut World, station: StationKind) -> bool {
    let pe = player_entity(world);
    let Some(ppos) = world.get::<Position>(pe).map(|p| p.0) else {
        return false;
    };
    let mut q = world.query::<(&Position, &Interactable)>();
    q.iter(world)
        .any(|(p, it)| it.kind == station.id() && ppos.dist(p.0) <= INTERACT_RADIUS)
}

fn start_craft(world: &mut World, recipe_id: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(def) = reg.recipe(recipe_id).cloned() else {
        error_event(world, "unknown_recipe", format!("未知配方：{recipe_id}"));
        return;
    };
    if world.resource::<PlayerData>().craft_job.is_some() {
        error_event(
            world,
            "craft_busy",
            "已有生产任务，请先等待完工或取消当前任务",
        );
        return;
    }
    if !at_station(world, def.station) {
        error_event(
            world,
            "not_at_station",
            format!(
                "需要到{}附近的{}才能开工",
                def.station.label_zh(),
                def.station.label_zh()
            ),
        );
        return;
    }
    {
        let pd = world.resource::<PlayerData>();
        for io in &def.inputs {
            let owned = count_item(pd, &io.item);
            if owned < io.qty {
                let name = reg
                    .item(&io.item)
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| io.item.clone());
                error_event(
                    world,
                    "missing_materials",
                    format!("材料不足：{} 需要 {}，持有 {}", name, io.qty, owned),
                );
                return;
            }
        }
        if pd.copper < def.copper {
            error_event(
                world,
                "insufficient_copper",
                format!(
                    "铜钱不足：{} 需要 {}，持有 {}",
                    def.name, def.copper, pd.copper
                ),
            );
            return;
        }
    }
    let tick = tick_of(world);
    let ready_tick = tick.saturating_add(u64::from(def.duration_ticks));
    {
        let mut pd = world.resource_mut::<PlayerData>();
        for io in &def.inputs {
            if !consume_item(&mut pd, &io.item, io.qty) {
                return;
            }
        }
        pd.copper -= def.copper;
        pd.craft_job = Some(CraftJobSave {
            recipe_id: def.id.clone(),
            started_tick: tick,
            ready_tick,
            ready: false,
        });
    }
    emit(
        world,
        EventKind::CraftStarted {
            recipe: def.id.clone(),
            name: def.name.clone(),
            ready_tick,
        },
    );
    toast(
        world,
        format!(
            "已开工：{}（{}），材料与铜钱已托管。",
            def.name,
            def.station.label_zh()
        ),
        "info",
    );
}

fn cancel_craft(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(job) = world.resource::<PlayerData>().craft_job.clone() else {
        error_event(world, "no_craft", "当前没有进行中的生产任务");
        return;
    };
    let Some(def) = reg.recipe(&job.recipe_id).cloned() else {
        error_event(world, "unknown_recipe", "生产任务对应的配方已不存在");
        return;
    };
    if job.ready || tick_of(world) >= job.ready_tick {
        error_event(
            world,
            "craft_already_ready",
            "成品已完工，不能取消；请领取成品",
        );
        return;
    }
    let ok = {
        let mut pd = world.resource_mut::<PlayerData>();
        let mut trial = pd.clone();
        let mut refunded = true;
        for io in &def.inputs {
            if add_item_to_inventory(&mut trial, &reg, &io.item, io.qty) != io.qty {
                refunded = false;
                break;
            }
        }
        if refunded {
            trial.copper = trial.copper.saturating_add(def.copper);
            trial.craft_job = None;
            pd.inventory = trial.inventory;
            pd.next_item_id = trial.next_item_id;
            pd.copper = trial.copper;
            pd.craft_job = None;
        }
        refunded
    };
    if !ok {
        error_event(world, "refund_failed", "托管材料无法返还，请清理背包后重试");
        return;
    }
    emit(
        world,
        EventKind::CraftCancelled {
            recipe: def.id.clone(),
            name: def.name.clone(),
        },
    );
    toast(
        world,
        format!("已取消{}，托管材料与铜钱全额返还。", def.name),
        "info",
    );
}

fn claim_craft(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(job) = world.resource::<PlayerData>().craft_job.clone() else {
        error_event(world, "no_craft", "当前没有可领取的成品");
        return;
    };
    let Some(def) = reg.recipe(&job.recipe_id).cloned() else {
        error_event(world, "unknown_recipe", "生产任务对应的配方已不存在");
        return;
    };
    if !job.ready {
        error_event(world, "craft_not_ready", "生产尚未完工，请稍候");
        return;
    }
    if !at_station(world, def.station) {
        error_event(
            world,
            "not_at_station",
            format!("请回到{}领取成品", def.station.label_zh()),
        );
        return;
    }
    let delivered = {
        let mut pd = world.resource_mut::<PlayerData>();
        if try_add_outputs(&mut pd, &reg, &def.outputs) {
            pd.craft_job = None;
            true
        } else {
            false
        }
    };
    if !delivered {
        error_event(
            world,
            "inventory_full",
            "背包已满，成品暂存工位，请清理后再领取",
        );
        return;
    }
    emit(
        world,
        EventKind::CraftClaimed {
            recipe: def.id.clone(),
            name: def.name.clone(),
        },
    );
    toast(world, format!("已领取成品：{}", def.name), "good");
}

/// 固定调度：在修炼之后、时钟推进之前结算到期的唯一托管任务。
pub fn sys_production(world: &mut World) {
    let tick = tick_of(world);
    let Some(job) = world.resource::<PlayerData>().craft_job.clone() else {
        return;
    };
    if job.ready || tick < job.ready_tick {
        return;
    }
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(def) = reg.recipe(&job.recipe_id).cloned() else {
        return;
    };
    let delivered = {
        let mut pd = world.resource_mut::<PlayerData>();
        if try_add_outputs(&mut pd, &reg, &def.outputs) {
            pd.craft_job = None;
            true
        } else {
            if let Some(j) = pd.craft_job.as_mut() {
                j.ready = true;
            }
            false
        }
    };
    emit(
        world,
        EventKind::CraftCompleted {
            recipe: def.id.clone(),
            name: def.name.clone(),
            delivered,
        },
    );
    if delivered {
        toast(
            world,
            format!("生产完成：{}，成品已收入行囊。", def.name),
            "good",
        );
    } else {
        toast(
            world,
            format!(
                "{}已完工，但背包已满；成品暂存工位，请清理后领取。",
                def.name
            ),
            "warn",
        );
    }
}

// ---------------------------------------------------------------------------
// 10. Interaction / quests
// ---------------------------------------------------------------------------

pub(crate) struct NearestInteract {
    pub target_kind: String,
    pub target: String,
    pub kind: String,
    pub target_map: Option<String>,
    pub target_pos: Option<[i32; 2]>,
    pub text: String,
}

pub(crate) fn nearest_interactable(world: &mut World) -> Option<NearestInteract> {
    let pe = player_entity(world);
    let ppos = world.get::<Position>(pe).map(|p| p.0)?;
    let mut best: Option<(i64, NearestInteract)> = None;
    {
        let mut q = world.query::<(&Position, &Interactable)>();
        for (p, it) in q.iter(world) {
            let d = ppos.dist(p.0);
            if d <= INTERACT_RADIUS && best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                best = Some((
                    d,
                    NearestInteract {
                        target_kind: "interactable".to_string(),
                        target: it.id.clone(),
                        kind: it.kind.clone(),
                        target_map: it.target_map.clone(),
                        target_pos: it.target_pos,
                        text: it.text.clone(),
                    },
                ));
            }
        }
    }
    {
        let mut q = world.query::<(&Position, &Npc, &DomainEntity)>();
        for (p, npc, id) in q.iter(world) {
            let d = ppos.dist(p.0);
            if d <= INTERACT_RADIUS && best.as_ref().map(|b| d < b.0).unwrap_or(true) {
                let text = if !npc.greeting.is_empty() {
                    npc.greeting.clone()
                } else if npc.dialogue.is_empty() {
                    "……".to_string()
                } else {
                    npc.dialogue.join("\n")
                };
                best = Some((
                    d,
                    NearestInteract {
                        target_kind: "npc".to_string(),
                        target: npc.def_id.clone(),
                        kind: "npc".to_string(),
                        target_map: None,
                        target_pos: None,
                        text,
                    },
                ));
                let _ = id;
            }
        }
    }
    best.map(|(_, item)| item)
}

fn gather(world: &mut World, site: String) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(h) = reg
        .map(&world.resource::<CurrentMap>().id)
        .and_then(|m| m.interactables.iter().find(|it| it.id == site))
        .and_then(|it| it.harvest.as_ref())
    else {
        error_event(world, "unknown_site", "这里没有可采集的资源");
        return;
    };
    let now = world.resource::<ClockRes>().world_minute;
    if let Some(&until) = world.resource::<HarvestTimes>().0.get(&site)
        && until > now
    {
        error_event(
            world,
            "regrowing",
            format!("尚未长成，还需 {} 分钟", until - now),
        );
        return;
    }
    let output = RecipeIO {
        item: h.item.clone(),
        qty: h.qty,
    };
    if !try_add_outputs(&mut world.resource_mut::<PlayerData>(), &reg, &[output]) {
        error_event(world, "inventory_full", "行囊放不下，采集点已保留");
        return;
    }
    let ready_minute = now.saturating_add(u64::from(h.regrow_minutes));
    world
        .resource_mut::<HarvestTimes>()
        .0
        .insert(site.clone(), ready_minute);
    let name = reg
        .item(&h.item)
        .map(|it| it.name.clone())
        .unwrap_or_else(|| h.item.clone());
    emit(
        world,
        EventKind::Gathered {
            site,
            item: h.item.clone(),
            name,
            quantity: h.qty,
            ready_minute,
        },
    );
}

fn handle_interact(world: &mut World) {
    let Some(NearestInteract {
        target_kind,
        target,
        kind,
        target_map: tmap,
        target_pos: tpos,
        text,
        ..
    }) = nearest_interactable(world)
    else {
        error_event(world, "nothing_to_interact", "附近没有可交互的目标");
        return;
    };
    if kind == "gather" {
        gather(world, target);
        return;
    }
    if target_kind == "interactable"
        && (kind == "portal" || kind == "door")
        && let (Some(map), Some(pos)) = (tmap, tpos)
    {
        if let Err(e) = travel_to(world, &map, pos) {
            error_event(world, e.code(), e.to_string());
        }
        return;
    }
    emit(
        world,
        EventKind::Interacted {
            target_kind: if target_kind == "npc" {
                "npc".to_string()
            } else {
                kind
            },
            target,
            text,
        },
    );
}

fn near_board(world: &mut World) -> bool {
    let pe = player_entity(world);
    let Some(ppos) = world.get::<Position>(pe).map(|p| p.0) else {
        return false;
    };
    let mut q = world.query::<(&Position, &Interactable)>();
    q.iter(world)
        .any(|(p, it)| it.kind == "bounty_board" && ppos.dist(p.0) <= INTERACT_RADIUS)
}

fn accept_quest(world: &mut World, quest_id: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(def) = reg.quest(quest_id).cloned() else {
        error_event(world, "unknown_quest", format!("未知悬赏：{quest_id}"));
        return;
    };
    if !near_board(world) {
        error_event(world, "not_near_board", "需要到石灯渡悬赏板前接取悬赏");
        return;
    }
    let mut accepted = false;
    {
        let mut ql = world.resource_mut::<QuestLog>();
        if let Some(q) = ql.quests.iter_mut().find(|q| q.id == quest_id)
            && q.state == QuestState::Available
        {
            q.state = QuestState::Active;
            accepted = true;
        }
    }
    if accepted {
        emit(
            world,
            EventKind::QuestAccepted {
                quest: def.id.clone(),
                name: def.name.clone(),
            },
        );
        toast(world, format!("已接取悬赏：{}", def.name), "good");
    } else {
        error_event(world, "invalid_state", "该悬赏当前不可接取");
    }
}

fn claim_quest(world: &mut World, quest_id: &str) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(def) = reg.quest(quest_id).cloned() else {
        error_event(world, "unknown_quest", format!("未知悬赏：{quest_id}"));
        return;
    };
    if !near_board(world) {
        error_event(world, "not_near_board", "需要回到石灯渡悬赏板前领奖");
        return;
    }
    let completed = {
        let ql = world.resource::<QuestLog>();
        ql.quests
            .iter()
            .any(|q| q.id == quest_id && q.state == QuestState::Completed)
    };
    if !completed {
        error_event(world, "not_completed", "悬赏目标尚未完成");
        return;
    }
    // Pre-check inventory space for every reward stack before granting anything.
    let space_ok = {
        let mut trial = world.resource::<PlayerData>().clone();
        def.reward.items.iter().all(|stack| {
            add_item_to_inventory(&mut trial, &reg, &stack.item, stack.quantity) == stack.quantity
        })
    };
    if !space_ok {
        error_event(world, "inventory_full", "背包已满，无法领取奖励");
        return;
    }
    {
        let mut pd = world.resource_mut::<PlayerData>();
        for stack in &def.reward.items {
            add_item_to_inventory(&mut pd, &reg, &stack.item, stack.quantity);
        }
    }
    if def.reward.copper > 0 {
        let total = {
            let mut pd = world.resource_mut::<PlayerData>();
            pd.copper = pd.copper.saturating_add(def.reward.copper);
            pd.copper
        };
        emit(
            world,
            EventKind::CopperGained {
                amount: def.reward.copper,
                total,
            },
        );
    }
    if def.reward.karma > 0 {
        let reason = format!("完成悬赏：{}", def.name);
        let total = {
            let mut pd = world.resource_mut::<PlayerData>();
            pd.karma += def.reward.karma;
            pd.karma
        };
        let wm = world.resource::<ClockRes>().world_minute;
        let tick = tick_of(world);
        world.resource_mut::<KarmaLog>().ledger.push(KarmaEntry {
            tick,
            world_minute: wm,
            kind: "merit".to_string(),
            amount: def.reward.karma,
            reason: reason.clone(),
            total_after: total,
        });
        emit(
            world,
            EventKind::KarmaGained {
                amount: def.reward.karma,
                reason,
                total,
            },
        );
    }
    {
        let mut ql = world.resource_mut::<QuestLog>();
        if let Some(q) = ql.quests.iter_mut().find(|q| q.id == quest_id) {
            q.state = QuestState::Claimed;
        }
    }
    let reward = reward_text(&reg, &def);
    emit(
        world,
        EventKind::QuestClaimed {
            quest: def.id.clone(),
            name: def.name.clone(),
            reward: reward.clone(),
        },
    );
    toast(
        world,
        format!("悬赏结算：{}，获得 {}。", def.name, reward),
        "good",
    );
}

// ---------------------------------------------------------------------------
// 11. Meditation regeneration, clock, revision
// ---------------------------------------------------------------------------

pub fn sys_meditate(world: &mut World) {
    let tick = tick_of(world);
    let pe = player_entity(world);
    let meditating = world.resource::<PlayerData>().meditating;
    if !meditating || tick == 0 || !tick.is_multiple_of(60) {
        return;
    }
    let Some(mut v) = world.get_mut::<Vitals>(pe) else {
        return;
    };
    if v.hp <= 0 {
        return;
    }
    let hp_gain = (v.max_hp / 50).max(1).min(v.max_hp - v.hp);
    let mp_gain = (v.max_mp / 20).max(1).min(v.max_mp - v.mp);
    v.hp += hp_gain;
    v.mp += mp_gain;
    if hp_gain > 0 {
        emit(
            world,
            EventKind::Heal {
                target: EntityId::PLAYER.raw(),
                amount: hp_gain,
            },
        );
    }
    // v0.7.0：打坐满1秒同时温养当前主修功法；即使血蓝已满也可积累熟练度。
    let gain = world
        .resource::<RegistryRes>()
        .0
        .proficiency()
        .meditation_gain;
    let active = world.resource::<PlayerData>().active_technique.clone();
    if let Some(id) = active {
        grant_technique_proficiency(world, &id, gain);
    }
}

pub fn sys_clock(world: &mut World) {
    let mut c = world.resource_mut::<ClockRes>();
    c.tick += 1;
    // 闭关只增加整数分钟，普通时钟的余量可以直接从持久化 tick 恢复。
    if c.tick.is_multiple_of(60)
        && !world
            .resource::<PlayerData>()
            .cultivation
            .lifespan_death_fired
    {
        crate::cultivation::advance_world_minutes(world, 1);
    }
}

pub fn sys_revision(world: &mut World) {
    let mut r = world.resource_mut::<Revision>();
    r.0 += 1;
}

pub fn spawn_summon_for_test(_world: &mut World) {}
