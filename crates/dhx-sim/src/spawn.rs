//! Map spawning and map travel. Non-player entities are rebuilt from the registry
//! and persistent state (dead enemies, ground drops) on every map change.

use std::collections::HashSet;

use bevy_ecs::prelude::*;
use dhx_content::ContentRegistry;
use dhx_content::types::EnemyKind;
use dhx_model::event::EventKind;
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::save::{DropSave, Duty};

use crate::components::*;
use crate::error::SimError;
use crate::util::{emit, tile_center};

pub fn spawn_enemy(
    world: &mut World,
    registry: &ContentRegistry,
    id: u64,
    def_id: &str,
    pos: Pos,
    summoned: bool,
) -> Option<Entity> {
    let def = registry.enemy(def_id)?;
    let entity = world
        .spawn((
            DomainEntity(id),
            Position(pos),
            Facing(Vec2::new(0, 1000)),
            Vitals {
                hp: def.max_hp,
                max_hp: def.max_hp,
                mp: 0,
                max_mp: 0,
                shield: 0,
                shield_expires_tick: 0,
            },
            CombatStats {
                attack: def.attack,
                defense: def.defense,
                crit_bp: 0,
                move_speed: def.move_speed,
            },
            Enemy {
                def_id: def_id.to_string(),
                kind: def.kind,
                state: AiState::Idle,
                aggro: false,
                hidden: def.kind == EnemyKind::Ambusher && !summoned,
                next_attack_tick: 0,
                recovery_end_tick: 0,
                pending: None,
                charge_dir: Vec2::zero(),
                charge_until_tick: 0,
                charge_hit: false,
                charge_mult_bp: 10_000,
                next_slam_tick: 0,
                next_charge_tick: 0,
                phase: 1,
                summoned,
                statuses: Vec::new(),
                mark: None,
            },
        ))
        .id();
    Some(entity)
}

/// Spawn NPCs, interactables, living enemies and ground drops of the current map.
pub fn spawn_map_entities(world: &mut World, map_id: &str) {
    let registry = world.resource::<RegistryRes>().0.clone();
    let Some(map) = registry.map(map_id) else {
        return;
    };
    // Static map objects use a reserved id range so they never consume the
    // persistent entity allocator (which would make save/load hashes drift).
    let cached: Vec<dhx_model::save::NpcStateSave> = world
        .resource::<NpcStatesCache>()
        .states
        .iter()
        .filter(|((m, _), _)| m == map_id)
        .map(|(_, s)| s.clone())
        .collect();
    for (index, n) in map.npcs.iter().enumerate() {
        let person = world.resource::<crate::sect::Sects>().0.society.people[&n.id].clone();
        if person.died.is_some()
            || person
                .home_map
                .as_deref()
                .is_some_and(|home| home != map.id)
        {
            continue;
        }
        let id = 1_000_000_000 + index as u64;
        let saved = cached.iter().find(|s| s.def_id == n.id);
        let pos = saved.map(|s| s.pos).unwrap_or_else(|| tile_center(n.pos));
        let current_stop = saved.map(|s| s.current_stop).unwrap_or(0);
        let wait_until_tick = saved.map(|s| s.wait_until_tick).unwrap_or(0);
        let activity = saved.map(|s| s.activity.clone()).unwrap_or_else(|| {
            n.routine
                .first()
                .map(|r| r.activity.clone())
                .unwrap_or_default()
        });
        world.spawn((
            DomainEntity(id),
            Position(pos),
            Npc {
                def_id: n.id.clone(),
                name: n.name.clone(),
                dialogue: n.dialogue.clone(),
                sprite: n.sprite.clone(),
                greeting: n.greeting.clone(),
                routine: n.routine.clone(),
                topics: n.topics.clone(),
                current_stop,
                wait_until_tick,
                activity,
            },
        ));
    }
    sites(world, map, false);
    spawn_duty(world, &map.id);
    let dead: HashSet<u64> = world.resource::<DeadEnemies>().ids.clone();
    for e in &map.enemies {
        if dead.contains(&e.id) {
            continue;
        }
        spawn_enemy(world, &registry, e.id, &e.enemy, tile_center(e.pos), false);
    }
    let drops: Vec<DropSave> = world
        .resource::<DropRegistry>()
        .drops
        .values()
        .filter(|d| d.map == map_id)
        .cloned()
        .collect();
    for d in drops {
        world.spawn((DomainEntity(d.id), Position(d.pos), DropTag));
    }
}

/// Remove every non-player entity from the ECS world (persistent records stay in resources).
pub fn despawn_non_player(world: &mut World) {
    let mut q = world.query_filtered::<Entity, (With<DomainEntity>, Without<PlayerTag>)>();
    let list: Vec<Entity> = q.iter(world).collect();
    for e in list {
        world.despawn(e);
    }
}

/// 行程只在切图或快照时复制；当前地图始终以 ECS 位置为准。
pub(crate) fn active_routes(world: &World) -> Vec<dhx_model::save::NpcStateSave> {
    let map = &world.resource::<CurrentMap>().id;
    let Some(mut q) = world.try_query::<(&Position, &Npc)>() else {
        return Vec::new();
    };
    q.iter(world)
        .map(|(p, n)| dhx_model::save::NpcStateSave {
            def_id: n.def_id.clone(),
            map: map.clone(),
            pos: p.0,
            current_stop: n.current_stop,
            wait_until_tick: n.wait_until_tick,
            activity: n.activity.clone(),
        })
        .collect()
}

/// Teleport the player to `tile` on `map_id`, rebuilding the map entities.
pub fn travel_to(world: &mut World, map_id: &str, tile: [i32; 2]) -> Result<(), SimError> {
    let registry = world.resource::<RegistryRes>().0.clone();
    let Some(map) = registry.map(map_id) else {
        return Err(SimError::UnknownMap(map_id.to_string()));
    };
    let rows = active_routes(world);
    let mut cache = world.resource_mut::<NpcStatesCache>();
    for row in rows {
        cache
            .states
            .insert((row.map.clone(), row.def_id.clone()), row);
    }
    despawn_non_player(world);
    {
        let grid = ContentRegistry::map_grid(map);
        let mut cm = world.resource_mut::<CurrentMap>();
        cm.id = map_id.to_string();
        cm.width = map.width as i32;
        cm.height = map.height as i32;
        cm.grid = grid;
    }
    let pe = world.resource::<PlayerEntity>().0;
    let in_bounds =
        tile[0] >= 0 && tile[1] >= 0 && tile[0] < map.width as i32 && tile[1] < map.height as i32;
    let target_tile = if in_bounds { tile } else { map.spawn };
    let pos = tile_center(target_tile);
    if let Some(mut p) = world.get_mut::<Position>(pe) {
        p.0 = pos;
    }
    if let Some(mut f) = world.get_mut::<Facing>(pe) {
        f.0 = Vec2::new(0, 1000);
    }
    {
        let mut pd = world.resource_mut::<PlayerData>();
        pd.cast = None;
        pd.dash = None;
        pd.statuses.clear();
        pd.meditating = false;
    }
    spawn_map_entities(world, map_id);
    emit(
        world,
        EventKind::MapChanged {
            map: map.id.clone(),
            name: map.name.clone(),
        },
    );
    Ok(())
}

fn sites(world: &mut World, map: &dhx_content::types::MapDef, refresh: bool) {
    for (index, it) in map.interactables.iter().enumerate() {
        let sects = &world.resource::<crate::sect::Sects>().0;
        if refresh && sects.halls.get(&it.id).is_none_or(|h| h.hostile) {
            continue;
        }
        if sects.halls.get(&it.id).is_some_and(|h| !h.hostile)
            && !crate::society::open(sects.society.day)
        {
            continue;
        }
        if crate::sect::spawn_hostile(world, it.id.as_str(), tile_center(it.pos)) {
            continue;
        }
        let id = 1_100_000_000 + index as u64;
        world.spawn((
            DomainEntity(id),
            Position(tile_center(it.pos)),
            Interactable {
                id: it.id.clone(),
                kind: it.kind.clone(),
                label: it.label.clone(),
                text: it.text.clone(),
                target_map: it.target_map.clone(),
                target_pos: it.target_pos,
            },
        ));
    }
}

pub(crate) fn refresh_envoys(world: &mut World) {
    let reg = world.resource::<RegistryRes>().0.clone();
    let Some(map) = reg.map(&world.resource::<CurrentMap>().id) else {
        return;
    };
    if map
        .id
        .strip_prefix("map.")
        .is_some_and(|key| crate::sect::HALLS.iter().any(|hall| hall.key == key))
    {
        let old: Vec<_> = world
            .query::<(Entity, &Interactable)>()
            .iter(world)
            .filter(|(_, it)| {
                it.id.starts_with("adept.")
                    || it.id.starts_with("disciple.")
                    || it.id.starts_with("envoy.")
            })
            .map(|(e, _)| e)
            .collect();
        for e in old {
            world.despawn(e);
        }
        spawn_duty(world, &map.id);
        return;
    }
    if map.id != "map.wuting" {
        return;
    }
    let old: Vec<_> = world
        .query::<(Entity, &Interactable)>()
        .iter(world)
        .filter(|(_, it)| it.id.starts_with("sect."))
        .map(|(e, _)| e)
        .collect();
    for e in old {
        world.despawn(e);
    }
    sites(world, map, true);
}

/// 各差事的出勤点位（瓦片坐标）：领药研读在藏经阁前，守山在山门，运粮在仓廪，值守在环山道。
const HALL_POSTS: [[i32; 2]; 6] = [[21, 8], [23, 8], [21, 9], [23, 9], [21, 10], [23, 10]];
const GATE_POSTS: [[i32; 2]; 6] = [[20, 28], [24, 28], [20, 27], [24, 27], [19, 28], [25, 28]];
const STORE_POSTS: [[i32; 2]; 6] = [[19, 22], [25, 22], [19, 23], [25, 23], [18, 24], [25, 24]];
const COURT_POSTS: [[i32; 2]; 9] = [
    [19, 16],
    [25, 16],
    [15, 16],
    [29, 16],
    [11, 16],
    [33, 16],
    [21, 13],
    [22, 19],
    [21, 26],
];
/// 对盟使者作客的位置：环山道两侧，远离藏经阁、药田与山门，免得抢了交互目标。
const GUEST_POSTS: [[i32; 2]; 6] = [[14, 16], [30, 16], [16, 17], [28, 17], [12, 16], [32, 16]];

/// 已迁居门人按当日差事出勤：采药在药田，领药在藏经阁前，守山在山门，运粮在仓廪，值守在环山道。
/// 出使者离山，转而出现在对盟山门作客；开山收徒日值守弟子在雾汀谷接引，不列本山门。
fn spawn_duty(world: &mut World, map: &str) {
    let Some(key) = map.strip_prefix("map.") else {
        return;
    };
    let Some(home) = crate::sect::HALLS.iter().find(|h| h.key == key) else {
        return;
    };
    let reg = &world.resource::<RegistryRes>().0;
    let map_name = reg.map(map).map_or("山门", |m| m.name.as_str());
    let gather = reg
        .map(map)
        .and_then(|m| {
            m.interactables
                .iter()
                .find(|it| it.id == format!("gather.{key}"))
        })
        .map_or([6, 15], |it| it.pos);
    let s = &world.resource::<crate::sect::Sects>().0.society;
    let mut rows = Vec::new();
    let mut used: Vec<[i32; 2]> = Vec::new();
    for (index, (id, p)) in s.people.iter().enumerate() {
        if p.died.is_some() || p.home_map.is_none() {
            continue;
        }
        let Some(site) = p.sect.as_deref() else {
            continue;
        };
        if !crate::sect::HALLS.iter().any(|h| h.site == site) {
            continue;
        }
        let Some(duty) = s.duties.get(id).copied() else {
            continue;
        };
        let envoy_target = if duty == Duty::Envoy {
            crate::society::diplomacy::resolve_envoy_target(s, id, site)
        } else {
            None
        };
        let manual = p
            .manual
            .as_ref()
            .and_then(|m| reg.technique(m))
            .map_or("未择心法", |t| t.name.as_str());
        let stage = p.stage.label_with_realm(p.realm);
        if p.home_map.as_deref() == Some(map) {
            if id.starts_with("adept.") && crate::society::open(s.day) {
                continue;
            }
            // 采药者站在药田旁，其余差事用固定点位；同一差事多人时依次换位。
            let gather_posts = [
                [gather[0] + 2, gather[1]],
                [gather[0] + 3, gather[1]],
                [gather[0] + 2, gather[1] + 1],
                [gather[0] + 3, gather[1] + 1],
                [gather[0] + 4, gather[1]],
                [gather[0] + 4, gather[1] + 1],
            ];
            let (prefix, posts): (&str, &[[i32; 2]]) = match duty {
                Duty::Gather => ("采药", &gather_posts),
                Duty::Train | Duty::Study | Duty::Settle => ("行功", &HALL_POSTS),
                Duty::Guard => ("守山", &GATE_POSTS),
                Duty::Haul => ("运粮", &STORE_POSTS),
                Duty::Tend => ("值守", &COURT_POSTS),
                Duty::Envoy | Duty::Toil | Duty::Rest | Duty::Cultivate => continue,
            };
            let pos = posts
                .iter()
                .copied()
                .find(|p| !used.contains(p))
                .unwrap_or(posts[index % posts.len()]);
            used.push(pos);
            let task = s.assignments.get(id).map(String::as_str).unwrap_or("");
            let flavor = match duty {
                Duty::Gather => "正把新采的灵草整理入篓。",
                Duty::Train | Duty::Study | Duty::Settle => "在药库领药行功，今日功课尚未做完。",
                Duty::Guard => "雾汀战事未平，奉命守山。",
                Duty::Haul => "正往药库押送粮草，脚不沾地。",
                _ => "整理药圃、洒扫山门，等候轮值。",
            };
            let recruit_hint = if id.starts_with("adept.") && s.war_days == 0 {
                "本门弟子可往北面藏经阁换卷，拜师请等开山后去雾汀谷。"
            } else {
                ""
            };
            let text = format!(
                "{} · {}，主修《{}》。今日差事：{}。{}{}",
                p.name, stage, manual, task, flavor, recruit_hint
            );
            rows.push((
                DomainEntity(1_200_000_000 + index as u64),
                Position(tile_center(pos)),
                Interactable {
                    id: if id.starts_with("adept.") {
                        id.clone()
                    } else {
                        format!("disciple.{id}")
                    },
                    kind: "sign".into(),
                    label: format!("{} · {}", prefix, p.name),
                    text,
                    target_map: None,
                    target_pos: None,
                },
            ));
        } else if envoy_target == Some(home.site) {
            let pos = GUEST_POSTS
                .iter()
                .copied()
                .find(|p| !used.contains(p))
                .unwrap_or(GUEST_POSTS[index % GUEST_POSTS.len()]);
            used.push(pos);
            let text = format!(
                "{} · {}，主修《{}》。奉{}之命出使{}，携灵草修好。{}",
                p.name,
                stage,
                manual,
                crate::sect::name_of(site),
                map_name,
                if s.war_days > 0 {
                    "两盟交战，使者暂居馆舍，静候消息。"
                } else {
                    "使者往来，两盟关系渐暖。"
                }
            );
            rows.push((
                DomainEntity(1_200_000_000 + index as u64),
                Position(tile_center(pos)),
                Interactable {
                    id: format!("envoy.{id}"),
                    kind: "sign".into(),
                    label: format!("使者 · {}", p.name),
                    text,
                    target_map: None,
                    target_pos: None,
                },
            ));
        }
    }
    for row in rows {
        world.spawn(row);
    }
}
