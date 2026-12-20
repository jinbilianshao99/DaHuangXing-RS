//! 按世界日结算，不读取玩家位置或指令。按稳定 ID 排序，保证批量闭关与逐日推进一致。
use crate::{
    SimError,
    cultivation::lifespan_of,
    sect::{HALLS, Sects, player_power},
};
use dhx_content::ContentRegistry;
use dhx_model::{
    Realm, Stage,
    save::{DAYS_PER_YEAR, Practitioner, Society},
};

const YEAR: u64 = DAYS_PER_YEAR as u64;
const NAMES: [&str; 2] = ["青玄剑宗", "百草灵谷"];
const HISTORY: usize = 24;
pub fn open(day: u64) -> bool {
    day % 6 < 2
}

fn roster(reg: &ContentRegistry, day: u64) -> Society {
    let mut s = Society {
        day,
        ..Default::default()
    };
    for n in reg.maps().iter().flat_map(|m| &m.npcs) {
        let age_days = match n.id.as_str() {
            "npc.child" => 10 * YEAR,
            "npc.cen_po" => 76 * YEAR,
            "npc.village_head" => 65 * YEAR,
            "npc.herbalist" => 16 * YEAR,
            "npc.blacksmith" => 48 * YEAR,
            _ => 32 * YEAR,
        };
        s.people.insert(
            n.id.clone(),
            Practitioner {
                name: n.name.clone(),
                age_days,
                ..Default::default()
            },
        );
    }
    for (i, (site, _, key)) in HALLS.iter().enumerate() {
        s.people.insert(
            format!("adept.{key}"),
            Practitioner {
                name: ["顾照川", "林双叶"][i].into(),
                age_days: 24 * YEAR,
                sect: Some(site.to_string()),
                home_map: Some(format!("map.{key}")),
                realm: Realm::QiRefining,
                stage: Stage::Qi { layer: 1 },
                manual: Some(format!("tech.{key}")),
                ..Default::default()
            },
        );
    }
    s
}
pub fn restore(s: &mut Society, reg: &ContentRegistry, day: u64) -> Result<(), SimError> {
    let initial = roster(reg, day);
    if *s == Society::default() {
        *s = initial;
        return Ok(());
    }
    let bad_site = |id: &String| !HALLS.iter().any(|h| h.0 == id);
    let bad_home = |id: &Option<String>| {
        id.as_ref()
            .is_some_and(|m| !HALLS.iter().any(|h| m == &format!("map.{}", h.2)))
    };
    if s.day != day
        || s.war_days > 3
        || s.tension > 11
        || s.news.len() > HISTORY
        || s.vein.as_ref().is_some_and(bad_site)
        || !s.people.keys().eq(initial.people.keys())
        || s.people.values().any(|p| {
            !p.realm.accepts(p.stage)
                || p.realm == Realm::Ascended
                || p.sect.as_ref().is_some_and(bad_site)
                || p.died.is_some_and(|d| d > day || p.sect.is_some())
                || p.progress >= 400
                || bad_home(&p.home_map)
                || p.home_map.is_some() && p.sect.is_none() && p.died.is_none()
                || p.manual.as_ref().is_some_and(|id| {
                    reg.technique(id).is_none_or(|t| {
                        t.max_realm.index() < p.realm.index()
                            || t.required_realm.index() > p.realm.index()
                    })
                })
        })
    {
        return Err(SimError::InvalidSave("修士名册或灵脉战况不合法".into()));
    }
    Ok(())
}

fn record(s: &mut Society, text: String) {
    if s.news.len() == HISTORY {
        s.news.pop_front();
    }
    s.news.push_back(format!("第{}日　{text}", s.day + 1));
}
fn train(p: &mut Practitioner, reg: &ContentRegistry, notes: &mut Vec<String>) {
    let Some(t) = p.manual.as_ref().and_then(|id| reg.technique(id)) else {
        return;
    };
    let Some((r, stage)) = p.realm.next_breakthrough(p.stage) else {
        return;
    };
    if r.index() > t.max_realm.index() || p.realm.index() < t.required_realm.index() {
        return;
    }
    let cost = 40 * (1 + u32::from(p.realm.index()));
    p.progress = p
        .progress
        .saturating_add((t.rate_multiplier_bp.max(0) / 1000) as u32);
    if p.progress >= cost {
        p.progress = 0;
        if p.realm != r {
            notes.push(format!("{}突破至{}", p.name, r.label_zh()));
        }
        p.realm = r;
        p.stage = stage;
    }
}
impl Sects {
    pub fn next_day(&mut self, reg: &ContentRegistry, player_power: [u32; 2]) {
        let s = &mut self.0.society;
        s.day += 1;
        let day = s.day;
        let mut notes = Vec::new();
        let mut strength = player_power;
        for (i, (site, _, _)) in HALLS.iter().enumerate() {
            let Some(h) = self.0.halls.get_mut(*site) else {
                continue;
            };
            if day.is_multiple_of([3, 2][i]) {
                h.herbs = (h.herbs + 5).min(24);
            }
            if s.vein.as_deref() == Some(site) {
                h.herbs = (h.herbs + 1).min(24);
            }
        }
        // 入门时权衡门派偏好、库存和轮候人数，同日先入门者会占用后续名额。
        let mut members = HALLS.map(|(site, _, _)| {
            s.people
                .values()
                .filter(|p| p.sect.as_deref() == Some(site))
                .count() as i32
        });
        let herbs = HALLS.map(|(site, _, _)| self.0.halls[site].herbs as i32);
        for (idx, (id, p)) in s.people.iter_mut().enumerate() {
            if let Some(death) = p.died {
                // 山中常驻弟子空缺由新一代散修补位，旧村民不复活。
                if id.starts_with("adept.") && day > death && open(day) {
                    let generation = p.generation.saturating_add(1);
                    let name = format!("游修{}·{generation}", idx + 1);
                    notes.push(format!("{name}接替值守，重新列入名册"));
                    *p = Practitioner {
                        name,
                        generation,
                        age_days: 18 * YEAR,
                        ..Default::default()
                    };
                }
                continue;
            }
            p.age_days = p.age_days.saturating_add(1);
            if p.age_days / YEAR >= u64::from(lifespan_of(reg.cultivation(), p.realm)) {
                notes.push(format!("{}寿尽坐化，享年{}岁", p.name, p.age_days / YEAR));
                // 死者不再占据入门偏好中的在册人数，避免后来者误判该院人手充足。
                if let Some(site) = p.sect.as_deref()
                    && let Some(i) = HALLS.iter().position(|h| h.0 == site)
                {
                    members[i] = (members[i] - 1).max(0);
                }
                p.died = Some(day);
                p.sect = None;
                if p.home_map.is_none() {
                    p.home_map = None;
                }
                continue;
            }
            if p.manual.is_none() {
                if day % 3 == idx as u64 % 3
                    && p.age_days >= 12 * YEAR
                    && reg.technique("tech.yinqi").is_some()
                {
                    p.manual = Some("tech.yinqi".into());
                    notes.push(format!("{}在渡口抄得《引气诀》", p.name));
                }
                continue;
            }
            if p.sect.is_none() && open(day) && p.realm == Realm::QiRefining {
                // 递补值守的游修回到自己空缺的分院；普通村民才按库存与人数择师。
                let preferred = id
                    .strip_prefix("adept.")
                    .and_then(|key| HALLS.iter().position(|h| h.2 == key))
                    .unwrap_or(idx % 2);
                let score = |i: usize| herbs[i] - members[i] * 3;
                let i = if score(preferred) + 4 >= score(1 - preferred) {
                    preferred
                } else {
                    1 - preferred
                };
                members[i] += 1;
                p.sect = Some(HALLS[i].0.into());
                p.home_map = Some(format!("map.{}", HALLS[i].2));
                notes.push(format!("{}拜入{}，迁居山门", p.name, NAMES[i]));
            }
            let Some(i) = HALLS.iter().position(|h| p.sect.as_deref() == Some(h.0)) else {
                train(p, reg, &mut notes);
                continue;
            };
            strength[i] += 1 + u32::from(p.realm.index()) * 3;
            p.duty = p.duty.saturating_add(1);
            if p.duty >= 3 && p.manual.as_deref() == Some("tech.yinqi") {
                let key = format!("tech.{}", HALLS[i].2);
                if let Some(t) = reg.technique(&key)
                    && p.realm.index() >= t.required_realm.index()
                {
                    notes.push(format!("{}以门贡换得《{}》", p.name, t.name));
                    p.manual = Some(key);
                    p.duty -= 3;
                }
            }
        }
        for note in notes.drain(..) {
            record(s, note)
        }
        for (i, (site, _, _)) in HALLS.iter().enumerate() {
            let Some(h) = self.0.halls.get_mut(*site) else {
                continue;
            };
            let mut candidates: Vec<_> = s
                .people
                .values_mut()
                .filter(|p| p.sect.as_deref() == Some(site))
                .collect();
            if !candidates.is_empty() {
                strength[i] += h.herbs;
            }
            // 已触及功法上限的弟子让出药材，仍然参与守山。
            candidates.retain(|p| {
                p.manual
                    .as_ref()
                    .and_then(|id| reg.technique(id))
                    .is_some_and(|t| {
                        p.realm
                            .next_breakthrough(p.stage)
                            .is_some_and(|(r, _)| r.index() <= t.max_realm.index())
                    })
            });
            if h.herbs >= 2 && !candidates.is_empty() {
                let slot = (h.training_days % candidates.len() as u64) as usize;
                h.herbs -= 2;
                h.training_days = h.training_days.saturating_add(1);
                train(candidates[slot], reg, &mut notes);
            }
        }
        for note in notes {
            record(s, note)
        }
        if s.war_days == 0 {
            // 兵源未齐时暂不升级争端；已经开战的战事则必须逐日结算，不能被空缺席位冻结。
            if strength.contains(&0) {
                return;
            }
            let scarce = self.0.halls.values().any(|h| h.herbs < 3);
            s.tension += if scarce { 2 } else { 1 };
            if s.tension >= 12 {
                s.tension = 0;
                s.war_days = 3;
                record(s, "两宗为雾汀灵脉开战，征调药库支援前线".into());
            }
        } else {
            for h in self.0.halls.values_mut() {
                h.herbs = h.herbs.saturating_sub(2);
            }
            s.war_days -= 1;
            if s.war_days == 0 {
                // 占领方需分兵守矿，平局由进攻方夺取；两院皆无人时由原守方保留灵脉。
                let defender = usize::from(s.vein.as_deref() == Some(HALLS[1].0));
                if s.vein.is_some() {
                    strength[defender] = strength[defender].saturating_sub(5);
                }
                let winner = if strength[0] == 0 && strength[1] == 0 {
                    defender
                } else if strength[0] == strength[1] {
                    1 - defender
                } else {
                    usize::from(strength[1] > strength[0])
                };
                s.vein = Some(HALLS[winner].0.into());
                s.wars = s.wars.saturating_add(1);
                record(
                    s,
                    format!("{}夺得雾汀灵脉，每日增收一株灵草", NAMES[winner]),
                );
                // 战略层伤亡：败方折损境界最低的门人（同境界按修为进度、稳定 ID 决胜）。
                // 使用既有 Practitioner.died 与午夜结算，村民会退出村账活动，值守空缺由后继递补。
                let loser = 1 - winner;
                let victim = s
                    .people
                    .iter()
                    .filter(|(_, p)| p.died.is_none() && p.sect.as_deref() == Some(HALLS[loser].0))
                    .min_by_key(|(id, p)| (p.realm.index(), p.progress, (*id).clone()))
                    .map(|(id, _)| id.clone());
                if let Some(id) = victim {
                    let name = s.people.get_mut(&id).map(|p| {
                        p.died = Some(day);
                        p.sect = None;
                        p.name.clone()
                    });
                    if let Some(name) = name {
                        record(
                            s,
                            format!("{name}战殁于雾汀谷外，{}折损一名门人", NAMES[loser]),
                        );
                    }
                    if let Some(p) = s.people.get_mut(&id)
                        && p.home_map.is_none()
                    {
                        p.home_map = None;
                    }
                }
            }
        }
    }
}

pub fn midnight(world: &mut bevy_ecs::world::World) {
    use crate::components::{CurrentMap, Npc, NpcStatesCache, PlayerData, RegistryRes};
    use bevy_ecs::entity::Entity;
    let reg = world.resource::<RegistryRes>().0.clone();
    let player_power = {
        let pd = world.resource::<PlayerData>();
        let sects = world.resource::<Sects>();
        let member = sects.0.member.clone();
        let rank = sects.0.member_rank;
        let mut out = [0u32; 2];
        if let Some(i) = HALLS.iter().position(|h| member.as_deref() == Some(h.0)) {
            out[i] = player_power(pd.cultivation.realm.index(), rank);
        }
        out
    };
    let (moved, day) = {
        let mut sects = world.resource_mut::<Sects>();
        sects.next_day(&reg, player_power);
        let moved: Vec<_> = sects
            .0
            .society
            .people
            .iter()
            .filter(|(_, p)| p.home_map.is_some())
            .map(|(k, _)| k.clone())
            .collect();
        (moved, sects.0.society.day)
    };
    // 拜师迁居者同步退出石灯渡村账；死亡者另在下方处理。
    {
        let mut village = world.resource_mut::<crate::village::Village>();
        for id in &moved {
            if let Some(p) = village.0.people.get_mut(id) {
                p.relocated = true;
                p.plan = dhx_model::village::Plan::Rest;
            }
        }
    }
    // 迁居者离开当前地图与行程缓存，避免原地图残留一个“已迁出”的村民。
    {
        let current = world.resource::<CurrentMap>().id.clone();
        let gone: Vec<_> = moved
            .iter()
            .filter(|_| current == "map.shidengdu")
            .cloned()
            .collect();
        world
            .resource_mut::<NpcStatesCache>()
            .states
            .retain(|(m, k), _| !(m == &current && gone.contains(k)));
        let entities: Vec<_> = world
            .query::<(bevy_ecs::entity::Entity, &Npc)>()
            .iter(world)
            .filter(|(_, n)| gone.contains(&n.def_id))
            .map(|(e, _)| e)
            .collect();
        for e in entities {
            world.despawn(e);
        }
    }
    let deaths: Vec<_> = {
        let s = &world.resource::<Sects>().0.society;
        s.people
            .iter()
            .filter(|(_, p)| p.died == Some(day))
            .map(|(k, _)| k.clone())
            .collect()
    };
    if deaths.is_empty() {
        return;
    }
    for id in &deaths {
        if let Some(p) = world
            .resource_mut::<crate::village::Village>()
            .0
            .people
            .get_mut(id)
        {
            p.deceased = true;
            p.plan = dhx_model::village::Plan::Rest;
        }
    }
    world
        .resource_mut::<NpcStatesCache>()
        .states
        .retain(|(_, k), _| !deaths.contains(k));
    let gone: Vec<_> = world
        .query::<(Entity, &Npc)>()
        .iter(world)
        .filter(|(_, n)| deaths.contains(&n.def_id))
        .map(|(e, _)| e)
        .collect();
    for e in gone {
        world.despawn(e);
    }
}
