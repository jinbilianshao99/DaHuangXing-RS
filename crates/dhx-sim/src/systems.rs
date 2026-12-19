//! Fixed-order authoritative systems (exclusive systems over `&mut World`).
//!
//! Schedule order is declared once in `Game::build_schedule`; every system here
//! assumes that order and never depends on ECS iteration order for outcomes that
//! affect the authoritative state.

use bevy_ecs::prelude::*;
use dhx_content::types::{
    EnemyKind, ItemKind, QuestObjective, SkillEffect, StatusApplication, UseEffect,
};
use dhx_model::command::{Command, EquipSlot};
use dhx_model::event::EventKind;
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::ids::EntityId;
use dhx_model::rng::DetRng;
use dhx_model::save::{DropSave, ItemInstance, KarmaEntry, QuestState};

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

fn breakthrough_block_message(block: &dhx_model::cultivation::AdvanceBlock) -> String {
    use dhx_model::cultivation::AdvanceBlock as B;
    match block {
        B::NotFull => "修为尚未圆满，无法冲关".to_string(),
        B::NeedsBreakthrough => "当前为小境界，修为圆满后自动精进".to_string(),
        B::NeedsRealm(s) => format!("境界不足：需要 {s}"),
        B::NeedsMaterial(m) => format!("缺少冲关材料：{m}"),
        B::NeedsPlace => "此地灵气不足以冲关".to_string(),
        B::LifespanExhausted => "寿元已尽".to_string(),
        B::Dead => "重伤状态下无法冲关".to_string(),
        B::Ascended => "已超脱凡尘".to_string(),
    }
}

/// Whether the player is in combat (any alive, non-hidden enemy is aggroed).
pub fn player_in_combat(world: &mut World) -> bool {
    let mut q = world.query::<(&Enemy, &Vitals)>();
    q.iter(world)
        .any(|(en, v)| v.hp > 0 && !en.hidden && en.aggro)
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
    if vitals.mp < def.mana_cost {
        error_event(world, "insufficient_mana", "灵力不足");
        return;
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
        v.mp -= def.mana_cost;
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
            let amount = base + spirit_sense * spirit_bp / 10_000;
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
                            move_dir.x * def.move_speed / 1000,
                            move_dir.y * def.move_speed / 1000,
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
    let ebp = element_and_affinity_bp(element, Some(def.element), affinity_bp);
    let dmg = compute_damage(attack, multiplier_bp, ebp, crit, def.defense, false);
    if let Some(mut v) = world.get_mut::<Vitals>(entity) {
        v.hp -= dmg;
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
    if player_dead {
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
    let (attrs, eq, inv) = {
        let pd = world.resource::<PlayerData>();
        (pd.attributes, pd.equipment.clone(), pd.inventory.clone())
    };
    let bonus = equipment_bonuses(&reg, &eq, &inv);
    let (max_hp, max_mp, stats) = derived_stats(attrs, &bonus);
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
                let text = if npc.dialogue.is_empty() {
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
    if target_kind == "interactable"
        && kind == "portal"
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
}

pub fn sys_clock(world: &mut World) {
    let mut c = world.resource_mut::<ClockRes>();
    c.tick += 1;
    c.sub_ticks += 1;
    if c.sub_ticks >= 60 {
        c.sub_ticks = 0;
        c.world_minute += 1;
    }
}

pub fn sys_revision(world: &mut World) {
    let mut r = world.resource_mut::<Revision>();
    r.0 += 1;
}

pub fn spawn_summon_for_test(_world: &mut World) {}
