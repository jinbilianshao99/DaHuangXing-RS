//! 按世界日结算，不读取玩家位置或指令。按稳定 ID 排序，保证批量闭关与逐日推进一致。
pub(crate) mod diplomacy;

use std::collections::BTreeMap;

use crate::{
    SimError,
    cultivation::lifespan_of,
    sect::{HALLS, Sects, name_of, player_power},
};
use dhx_content::ContentRegistry;
use dhx_model::{
    Realm, Stage,
    save::{DAYS_PER_YEAR, DeathCause, Duty, Hall, Practitioner, Society},
};

const YEAR: u64 = DAYS_PER_YEAR as u64;
pub(crate) const HISTORY: usize = 24;
/// 每次出使耗费一株灵草，换来两盟关系回暖。
const ENVOY_RELATION_GAIN: i16 = 6;
/// 开战与战后结算各自对两盟关系的打击，单日使者收益不足以抵消。
const WAR_DECLARE_RELATION_DROP: i16 = 40;
const WAR_SETTLE_RELATION_DROP: i16 = 30;
/// 采药者入山一日补入药库的灵草。
const GATHER_HERBS: u32 = 3;
/// 守山者直接投入战力的贡献；运粮者则以等量粮草入库，由药库折算战力。
const WAR_GUARD_BONUS: u32 = 2;
const WAR_HAUL_HERBS: u32 = 2;
/// 败方两院余粮低于此数才会折损门人；粮草充足则伤员得以保全。
const CASUALTY_PROVISION_FLOOR: u32 = 16;
/// 盟内援药：缺药院补到此数，富余院至少自留这么多，实拨灵草一增一减。
const AID_THRESHOLD: u32 = 6;
const AID_KEEP: u32 = 8;

pub fn open(day: u64) -> bool {
    day % 6 < 2
}

pub(crate) fn roster(reg: &ContentRegistry, day: u64) -> Society {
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
    for h in HALLS.iter() {
        s.people.insert(
            format!("adept.{}", h.key),
            Practitioner {
                name: match h.site {
                    "sect.jianhe" => "顾照川",
                    "sect.tiangong" => "秦墨白",
                    "sect.bailu" => "林双叶",
                    _ => "陆青梧",
                }
                .into(),
                age_days: 24 * YEAR,
                sect: Some(h.site.to_string()),
                home_map: Some(format!("map.{}", h.key)),
                realm: Realm::QiRefining,
                stage: Stage::Qi { layer: 1 },
                manual: Some(format!("tech.{}", h.key)),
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
    let bad_site = |id: &String| !HALLS.iter().any(|h| h.site == id);
    let bad_home = |id: &Option<String>| {
        id.as_ref()
            .is_some_and(|m| !HALLS.iter().any(|h| m == &format!("map.{}", h.key)))
    };
    if s.day != day
        || s.war_days > 3
        || s.tension > 11
        || s.news.len() > HISTORY
        || s.vein.as_ref().is_some_and(bad_site)
        || !(-100..=100).contains(&s.relations)
        || s.truce_days > 30
        || (s.war_days > 0 && s.truce_days > 0)
        || s.talks_due && (s.wars == 0 || s.truce_days != 0 || s.war_days != 0 || s.tension != 0)
        || s.assignments.iter().any(|(id, task)| {
            task.trim().is_empty() || s.people.get(id).is_none_or(|p| p.died.is_some())
        })
        || s.duties.keys().ne(s.assignments.keys())
        || s.duties.iter().any(|(id, duty)| {
            s.people
                .get(id)
                .is_none_or(|p| p.died.is_some() || (*duty == Duty::Envoy && p.sect.is_none()))
        })
        || !diplomacy::valid(s)
        || !s.people.keys().eq(initial.people.keys())
        || s.people.values().any(|p| {
            !p.realm.accepts(p.stage)
                || p.realm == Realm::Ascended
                || p.sect.as_ref().is_some_and(bad_site)
                || p.died.is_some_and(|d| d > day || p.sect.is_some())
                || (p.died.is_none() && p.death_cause.is_some())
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
    // 旧档只有出使职责而无目标：校验通过后补选唯一对盟并回填，同时让当日摘要写明目的地。
    let mut backfill = Vec::new();
    for (id, duty) in &s.duties {
        if *duty != Duty::Envoy || s.envoy_targets.contains_key(id) {
            continue;
        }
        let Some(origin) = s.people.get(id).and_then(|p| p.sect.as_deref()) else {
            continue;
        };
        if let Some(target) = diplomacy::envoy_target(s, origin) {
            backfill.push((id.clone(), target.to_owned()));
        }
    }
    for (id, target) in backfill {
        s.assignments
            .insert(id.clone(), format!("出使{}，携灵草修好", name_of(&target)));
        s.envoy_targets.insert(id, target);
    }
    Ok(())
}

/// 记录一名在世者的当日差事：中文摘要供名册显示，类型供地图出勤与对话读取。
fn assign(
    assignments: &mut BTreeMap<String, String>,
    duties: &mut BTreeMap<String, Duty>,
    id: &str,
    duty: Duty,
    text: String,
) {
    assignments.insert(id.to_owned(), text);
    duties.insert(id.to_owned(), duty);
}

/// 遣使：选定唯一对盟目的地，耗一株灵草，同时增进全局两盟关系与两宗好感。
fn dispatch_envoy(
    s: &mut Society,
    halls: &mut BTreeMap<String, Hall>,
    assignments: &mut BTreeMap<String, String>,
    duties: &mut BTreeMap<String, Duty>,
    envoy_targets: &mut BTreeMap<String, String>,
    id: &str,
    site: &str,
) -> bool {
    let Some(target) = diplomacy::envoy_target(s, site) else {
        return false;
    };
    let Some(hall) = halls.get_mut(site) else {
        return false;
    };
    if hall.herbs == 0 {
        return false;
    }
    hall.herbs -= 1;
    shift_relations(s, ENVOY_RELATION_GAIN);
    diplomacy::shift_affinity(s, site, target, diplomacy::ENVOY_AFFINITY_GAIN);
    assign(
        assignments,
        duties,
        id,
        Duty::Envoy,
        format!("出使{}，携灵草修好", name_of(target)),
    );
    envoy_targets.insert(id.to_owned(), target.to_owned());
    true
}

fn record(s: &mut Society, text: String) {
    if s.news.len() == HISTORY {
        s.news.pop_front();
    }
    s.news.push_back(format!("第{}日　{text}", s.day + 1));
}

fn shift_relations(s: &mut Society, delta: i16) {
    let value = (i32::from(s.relations) + i32::from(delta)).clamp(-100, 100);
    s.relations = value as i16;
}

/// 结算时两盟关系越好，停战越长（4～10 日）；期满后争端重新累积。
fn truce_for(relations: i16) -> u8 {
    match relations {
        r if r >= 60 => 10,
        r if r >= 20 => 8,
        r if r >= -20 => 6,
        _ => 4,
    }
}

fn can_train(p: &Practitioner, reg: &ContentRegistry) -> bool {
    let Some(t) = p.manual.as_ref().and_then(|id| reg.technique(id)) else {
        return false;
    };
    let Some((r, _)) = p.realm.next_breakthrough(p.stage) else {
        return false;
    };
    r.index() <= t.max_realm.index() && p.realm.index() >= t.required_realm.index()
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
        // 停战刚结束的次日先消费待议盟标记并评估同盟，再按新同盟派差；固定收药周期仍按宗门既定历法。
        let talks_due = std::mem::take(&mut s.talks_due);
        if talks_due && let Some(news) = diplomacy::maybe_realign(s, &self.0.halls) {
            record(s, news);
        }
        let mut notes = Vec::new();
        let mut strength = player_power;
        let mut members = [0i32; HALLS.len()];
        let mut contribution = [0u32; HALLS.len()];
        let mut assignments: BTreeMap<String, String> = BTreeMap::new();
        let mut duties: BTreeMap<String, Duty> = BTreeMap::new();
        let mut envoy_targets: BTreeMap<String, String> = BTreeMap::new();
        for h in &HALLS {
            let Some(hall) = self.0.halls.get_mut(h.site) else {
                continue;
            };
            if day.is_multiple_of([3, 2][h.alliance]) {
                hall.herbs = (hall.herbs + 5).min(24);
            }
            if s.vein.as_deref() == Some(h.site) {
                hall.herbs = (hall.herbs + 1).min(24);
            }
        }
        // 先完成所有寿限结算，避免按 ID 排序靠后的老弟子被漏算。
        for p in s.people.values_mut().filter(|p| p.died.is_none()) {
            p.age_days = p.age_days.saturating_add(1);
            if p.age_days / YEAR >= u64::from(lifespan_of(reg.cultivation(), p.realm)) {
                notes.push(format!("{}寿尽坐化，享年{}岁", p.name, p.age_days / YEAR));
                p.died = Some(day);
                p.death_cause = Some(DeathCause::Age);
                p.sect = None;
            } else if let Some(i) = HALLS.iter().position(|h| Some(h.site) == p.sect.as_deref()) {
                members[i] += 1;
            }
        }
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
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Settle,
                        "接替值守，正在熟悉山门事务".into(),
                    );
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
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Study,
                        "初得《引气诀》，正在研读".into(),
                    );
                } else {
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Toil,
                        "尚未引气入体，在渡口劳作谋生".into(),
                    );
                }
                continue;
            }
            if p.sect.is_none() && open(day) && p.realm == Realm::QiRefining {
                // 递补值守的游修回到自己空缺的分院；普通村民才按库存与人数择师。
                let preferred = idx % HALLS.len();
                let i = id
                    .strip_prefix("adept.")
                    .and_then(|key| HALLS.iter().position(|h| h.key == key))
                    .unwrap_or_else(|| {
                        // 各院分别配药，错开同分时的首选，防止同盟首院垄断新弟子。
                        (0..HALLS.len())
                            .max_by_key(|&i| {
                                let supply = self.0.halls[HALLS[i].site].herbs as i32;
                                (
                                    supply - members[i] * 3 + i32::from(i == preferred) * 2,
                                    (i + HALLS.len() - preferred) % HALLS.len(),
                                )
                            })
                            .unwrap_or(preferred)
                    });
                let site = HALLS[i].site;
                members[i] += 1;
                p.sect = Some(site.into());
                p.home_map = Some(format!("map.{}", HALLS[i].key));
                notes.push(format!("{}拜入{}，迁居山门", p.name, name_of(site)));
            }
            let Some(i) = HALLS.iter().position(|h| p.sect.as_deref() == Some(h.site)) else {
                train(p, reg, &mut notes);
                assign(
                    &mut assignments,
                    &mut duties,
                    id,
                    Duty::Cultivate,
                    "静心修炼，吐纳行气".into(),
                );
                continue;
            };
            contribution[i] += 1 + u32::from(p.realm.index()) * 3;
            p.duty = p.duty.saturating_add(1);
            if p.duty >= 3 && p.manual.as_deref() == Some("tech.yinqi") {
                let key = format!("tech.{}", HALLS[i].key);
                if let Some(t) = reg.technique(&key)
                    && p.realm.index() >= t.required_realm.index()
                {
                    notes.push(format!("{}以门贡换得《{}》", p.name, t.name));
                    p.manual = Some(key);
                    p.duty -= 3;
                }
            }
        }

        let mut hall_members: [Vec<String>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for (id, p) in &s.people {
            if p.died.is_none()
                && let Some(site) = p.sect.as_deref()
                && let Some(i) = HALLS.iter().position(|h| h.site == site)
            {
                hall_members[i].push(id.clone());
            }
        }
        let at_war = s.war_days > 0;
        // 战端将启时不再遣使，保证外交日与开战/停战日的关系变化方向清晰。
        let diplomacy_open = s.truce_days > 0 || s.tension < 10;
        let mut envoys: u32 = 0;
        for (i, list) in hall_members.iter().enumerate() {
            let site = HALLS[i].site;
            let hall_name = name_of(site);
            let n = list.len();
            if n == 0 {
                continue;
            }
            if at_war {
                // 战时弟子一律放下修行：或守山直接出力，或运粮补入药库，两者不兼领。
                for (k, id) in list.iter().enumerate() {
                    let Some(hall) = self.0.halls.get_mut(site) else {
                        continue;
                    };
                    if (day as usize + i + k) % 2 == 1 && hall.herbs <= 22 {
                        hall.herbs += WAR_HAUL_HERBS;
                        assign(
                            &mut assignments,
                            &mut duties,
                            id,
                            Duty::Haul,
                            format!("战时运粮，为{}押送粮草", hall_name),
                        );
                    } else {
                        contribution[i] += WAR_GUARD_BONUS;
                        assign(
                            &mut assignments,
                            &mut duties,
                            id,
                            Duty::Guard,
                            format!("战时守山，护卫{}山门", hall_name),
                        );
                    }
                }
                continue;
            }
            if n == 1 {
                let id = &list[0];
                let slot = (day as usize + i) % 6;
                let herbs = self.0.halls.get(site).map_or(0, |h| h.herbs);
                let trainable = s.people.get(id).is_some_and(|p| can_train(p, reg));
                if slot == 0 && diplomacy_open && s.relations < 100 && herbs >= 1 {
                    if dispatch_envoy(
                        s,
                        &mut self.0.halls,
                        &mut assignments,
                        &mut duties,
                        &mut envoy_targets,
                        id,
                        site,
                    ) {
                        envoys += 1;
                    }
                } else if herbs >= 2 && trainable {
                    if let Some(hall) = self.0.halls.get_mut(site) {
                        hall.herbs -= 2;
                        hall.training_days = hall.training_days.saturating_add(1);
                    }
                    if let Some(p) = s.people.get_mut(id) {
                        train(p, reg, &mut notes);
                    }
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Train,
                        format!("在{}药库领药修炼，吐纳行功", hall_name),
                    );
                } else if herbs < 24 {
                    if let Some(hall) = self.0.halls.get_mut(site) {
                        hall.herbs = (hall.herbs + GATHER_HERBS).min(24);
                    }
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Gather,
                        format!("入山采药，为{}补入灵草", hall_name),
                    );
                } else if diplomacy_open && s.relations < 100 && herbs >= 1 {
                    if dispatch_envoy(
                        s,
                        &mut self.0.halls,
                        &mut assignments,
                        &mut duties,
                        &mut envoy_targets,
                        id,
                        site,
                    ) {
                        envoys += 1;
                    }
                } else {
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Tend,
                        format!("值守{}山门，整理药圃", hall_name),
                    );
                }
                continue;
            }
            // 多人同院：每日只开一炉例药，由轮值弟子领取，其余人采药或出使。
            let herbs = self.0.halls.get(site).map_or(0, |h| h.herbs);
            let mut trainable: Vec<String> = list
                .iter()
                .filter(|id| {
                    s.people
                        .get((*id).as_str())
                        .is_some_and(|p| can_train(p, reg))
                })
                .cloned()
                .collect();
            let mut trainee: Option<String> = None;
            if herbs >= 2 && !trainable.is_empty() {
                let pick = {
                    let Some(hall) = self.0.halls.get_mut(site) else {
                        continue;
                    };
                    let pick = (hall.training_days as usize) % trainable.len();
                    hall.training_days = hall.training_days.saturating_add(1);
                    hall.herbs -= 2;
                    pick
                };
                let id = trainable.remove(pick);
                if let Some(p) = s.people.get_mut(&id) {
                    train(p, reg, &mut notes);
                }
                assign(
                    &mut assignments,
                    &mut duties,
                    &id,
                    Duty::Train,
                    format!("在{}药库领药修炼，吐纳行功", hall_name),
                );
                trainee = Some(id);
            }
            for (k, id) in list.iter().enumerate() {
                if trainee.as_deref() == Some(id.as_str()) {
                    continue;
                }
                let slot = (day as usize + i + k) % 6;
                let herbs = self.0.halls.get(site).map_or(0, |h| h.herbs);
                if slot == 0 && diplomacy_open && s.relations < 100 && herbs >= 1 {
                    if dispatch_envoy(
                        s,
                        &mut self.0.halls,
                        &mut assignments,
                        &mut duties,
                        &mut envoy_targets,
                        id,
                        site,
                    ) {
                        envoys += 1;
                    }
                } else if herbs < 24 {
                    if let Some(hall) = self.0.halls.get_mut(site) {
                        hall.herbs = (hall.herbs + GATHER_HERBS).min(24);
                    }
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Gather,
                        format!("入山采药，为{}补入灵草", hall_name),
                    );
                } else {
                    assign(
                        &mut assignments,
                        &mut duties,
                        id,
                        Duty::Tend,
                        format!("值守{}山门，整理药圃", hall_name),
                    );
                }
            }
        }
        // 盟内援药：按当日同盟，富余分院向缺药分院实拨灵草，两院库存一增一减，不凭空生成。
        for pair in diplomacy::blocs(s) {
            if pair.len() != 2 {
                continue;
            }
            for (needy, donor) in [(pair[0], pair[1]), (pair[1], pair[0])] {
                let needy_herbs = self.0.halls.get(needy).map_or(0, |h| h.herbs);
                let donor_herbs = self.0.halls.get(donor).map_or(0, |h| h.herbs);
                if needy_herbs < AID_THRESHOLD && donor_herbs > AID_KEEP {
                    let amount = (AID_THRESHOLD - needy_herbs)
                        .min(donor_herbs - AID_KEEP)
                        .min(24 - needy_herbs);
                    if amount > 0 {
                        if let Some(hall) = self.0.halls.get_mut(donor) {
                            hall.herbs -= amount;
                        }
                        if let Some(hall) = self.0.halls.get_mut(needy) {
                            hall.herbs += amount;
                        }
                        diplomacy::on_aid(s, donor, needy, amount);
                        notes.push(format!(
                            "{}援药{}株与{}，同盟共守药库",
                            name_of(donor),
                            amount,
                            name_of(needy)
                        ));
                    }
                }
            }
        }
        for note in notes.drain(..) {
            record(s, note);
        }
        for (index, h) in HALLS.iter().enumerate() {
            let Some(hall) = self.0.halls.get(h.site) else {
                continue;
            };
            if !hall_members[index].is_empty() {
                contribution[index] += hall.herbs;
                let bloc = diplomacy::alliance_of(s, h.site);
                if let Some(total) = strength.get_mut(bloc) {
                    *total += contribution[index];
                }
            }
        }
        if envoys > 0 {
            let relations_now = s.relations;
            record(
                s,
                format!("两盟使者往来，出使{envoys}次后关系升至{relations_now}"),
            );
        }
        if s.war_days == 0 {
            if s.truce_days > 0 {
                // 停战期只倒数，不在期满当日立刻重启战端；数到零且有过战史才安排次日议盟。
                s.truce_days -= 1;
                if s.truce_days == 0 && s.wars > 0 {
                    s.talks_due = true;
                }
            } else if !strength.contains(&0) {
                // 兵源未齐时暂不升级争端；已经开战的战事则必须逐日结算，不能被空缺席位冻结。
                let scarce = self.0.halls.values().any(|h| h.herbs < 3);
                s.tension = s.tension.saturating_add(if scarce { 2 } else { 1 });
                if s.tension >= 12 {
                    s.tension = 0;
                    s.war_days = 3;
                    shift_relations(s, -WAR_DECLARE_RELATION_DROP);
                    diplomacy::on_war_declared(s);
                    record(s, "四宗为雾汀灵脉开战，征调药库支援前线".into());
                }
            }
        } else {
            for h in self.0.halls.values_mut() {
                h.herbs = h.herbs.saturating_sub(2);
            }
            s.war_days -= 1;
            if s.war_days == 0 {
                // 占领方需分兵守矿，平局由进攻方夺取；两盟皆无人时由原守方保留灵脉。
                let defender = usize::from(
                    s.vein
                        .as_deref()
                        .is_some_and(|site| diplomacy::alliance_of(s, site) == 1),
                );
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
                // 同盟决定胜负，实际出力最大的参战门派取得灵脉。同分时优先上次未占领者。
                let winner_site = HALLS
                    .iter()
                    .enumerate()
                    .filter(|(_, h)| diplomacy::alliance_of(s, h.site) == winner)
                    .max_by_key(|(i, h)| {
                        (
                            contribution[*i],
                            s.vein.as_deref() != Some(h.site),
                            std::cmp::Reverse(*i),
                        )
                    })
                    .map(|(_, h)| h.site)
                    .unwrap_or(HALLS[0].site);
                s.vein = Some(winner_site.into());
                s.wars = s.wars.saturating_add(1);
                record(
                    s,
                    format!("{}夺得雾汀灵脉，每日增收一株灵草", name_of(winner_site)),
                );
                shift_relations(s, -WAR_SETTLE_RELATION_DROP);
                diplomacy::on_war_settled(s);
                let truce = truce_for(s.relations);
                s.truce_days = truce;
                record(s, format!("两盟议和停战{truce}日，期满再争灵脉"));
                // 战时粮草既折算战力，也决定败方能否保住伤员：余粮不足才折损门人。
                let loser = 1 - winner;
                let loser_herbs: u32 = HALLS
                    .iter()
                    .filter(|h| diplomacy::alliance_of(s, h.site) == loser)
                    .filter_map(|h| self.0.halls.get(h.site))
                    .map(|h| h.herbs)
                    .sum();
                let loser_has_members = s.people.values().any(|p| {
                    p.died.is_none()
                        && p.sect
                            .as_deref()
                            .is_some_and(|site| diplomacy::alliance_of(s, site) == loser)
                });
                let victim = if loser_herbs < CASUALTY_PROVISION_FLOOR {
                    // 败方前锋分院先承担伤亡；院内值守弟子先于客卿与村民。
                    HALLS
                        .iter()
                        .filter(|h| diplomacy::alliance_of(s, h.site) == loser)
                        .find(|h| {
                            s.people
                                .values()
                                .any(|p| p.died.is_none() && p.sect.as_deref() == Some(h.site))
                        })
                        .and_then(|h| {
                            s.people
                                .iter()
                                .filter(|(_, p)| {
                                    p.died.is_none() && p.sect.as_deref() == Some(h.site)
                                })
                                .min_by_key(|(id, p)| {
                                    (
                                        u8::from(!id.starts_with("adept.")),
                                        p.realm.index(),
                                        p.progress,
                                        (*id).clone(),
                                    )
                                })
                                .map(|(id, _)| id.clone())
                        })
                } else {
                    None
                };
                if let Some(id) = victim
                    && let Some(p) = s.people.get_mut(&id)
                    && let Some(site) = p.sect.take()
                {
                    p.died = Some(day);
                    p.death_cause = Some(DeathCause::War);
                    let text = format!("{}战殁于雾汀谷外，{}折损一名门人", p.name, name_of(&site));
                    record(s, text);
                } else if loser_has_members && loser_herbs >= CASUALTY_PROVISION_FLOOR {
                    record(s, "败方粮草尚足，伤员得以保全".into());
                }
            }
        }
        for (id, p) in &s.people {
            if p.died.is_none() && !assignments.contains_key(id) {
                let (duty, text) = if id.starts_with("adept.") {
                    (Duty::Settle, "接替值守，正在熟悉山门事务")
                } else if p.manual.is_some() {
                    (Duty::Rest, "静养调息，整理行囊")
                } else {
                    (Duty::Toil, "尚未引气入体，在渡口劳作谋生")
                };
                assign(&mut assignments, &mut duties, id, duty, text.into());
            }
        }
        let living_assignments: BTreeMap<String, String> = assignments
            .into_iter()
            .filter(|(id, _)| s.people.get(id).is_some_and(|p| p.died.is_none()))
            .collect();
        let living_duties: BTreeMap<String, Duty> = duties
            .into_iter()
            .filter(|(id, _)| s.people.get(id).is_some_and(|p| p.died.is_none()))
            .collect();
        let living_envoy_targets: BTreeMap<String, String> = envoy_targets
            .into_iter()
            .filter(|(id, _)| s.people.get(id).is_some_and(|p| p.died.is_none()))
            .collect();
        s.assignments = living_assignments;
        s.duties = living_duties;
        s.envoy_targets = living_envoy_targets;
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
        if let Some(member) = member.as_deref()
            && let Some(site) = HALLS.iter().find(|h| h.site == member).map(|h| h.site)
            && let Some(slot) = out.get_mut(diplomacy::alliance_of(&sects.0.society, site))
        {
            *slot = player_power(pd.cultivation.realm.index(), rank);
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
