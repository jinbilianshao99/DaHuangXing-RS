//! 四宗动态同盟与宗门间好感。
//!
//! 改盟触发规则：战后停战期把 `truce_days` 从 1 倒数到 0 时置 `talks_due`，
//! 只在次日派差前用 `mem::take` 消费一次并评估三种 2:2 组合；开战中不改盟。
//! 评分 = 两对盟友的好感总分 + 药库互补分（每对库存差 / 4，向下取整）+
//! 同盟失利后求变分（每对跨旧阵营搭档 +6）。只有最佳挑战组合比现同盟高出至少
//! 40 分才改盟；单靠停战计时不会换盟。
use std::collections::BTreeMap;

use dhx_model::save::{Duty, Hall, Society};

use crate::sect::{HALLS, name_of};

/// 遣使一次，遣使方与目的宗门的好感增长；与全局两盟关系各自独立记账。
pub(crate) const ENVOY_AFFINITY_GAIN: i32 = 6;
/// 盟内援药每实拨一株灵草，援受两宗的好感增长。
pub(crate) const AID_AFFINITY_PER_HERB: i32 = 1;
/// 开战与停战结算分别令分属两盟的交战宗门两两交恶。
const WAR_DECLARE_AFFINITY_DROP: i32 = 12;
const WAR_SETTLE_AFFINITY_DROP: i32 = 10;
/// 资源互补权重：每对盟友药库库存差每 4 株折 1 分。
const RESOURCE_GAP_DIVISOR: i32 = 4;
/// 败盟求变：每对由旧阵营双方组成的搭档给挑战组合的加分。
const DEFEAT_RENEWAL_BONUS: i32 = 6;
/// 改盟阈值：挑战组合总分须领先现同盟这么多，防止好感小幅波动就来回换盟。
pub(crate) const REALIGN_MARGIN: i32 = 40;

/// 四宗的全部三种 2:2 分组，索引对应 `HALLS` 顺序（剑宗、天工、百草、万兽）。
const PARTITIONS: [[[usize; 2]; 2]; 3] = [[[0, 1], [2, 3]], [[0, 2], [1, 3]], [[0, 3], [1, 2]]];

/// 无向好感的规范键：两 site 按字典序以 `|` 连接。
pub(crate) fn pair_key(a: &str, b: &str) -> String {
    if a <= b {
        format!("{a}|{b}")
    } else {
        format!("{b}|{a}")
    }
}

pub(crate) fn affinity_between(s: &Society, a: &str, b: &str) -> i16 {
    if a == b {
        return 0;
    }
    s.affinity.get(&pair_key(a, b)).copied().unwrap_or(0)
}

/// 好感有符号饱和加减：始终落在 -100..=100，归零时移除稀疏项。
pub(crate) fn shift_affinity(s: &mut Society, a: &str, b: &str, delta: i32) {
    if a == b {
        return;
    }
    let key = pair_key(a, b);
    let current = i32::from(s.affinity.get(&key).copied().unwrap_or(0));
    let next = (i64::from(current) + i64::from(delta)).clamp(-100, 100) as i16;
    if next == 0 {
        s.affinity.remove(&key);
    } else {
        s.affinity.insert(key, next);
    }
}

/// 当日同盟：`alliances` 为空时沿用 `HALLS` 的既定两盟。
pub(crate) fn alliance_of(s: &Society, site: &str) -> usize {
    if let Some(&alliance) = s.alliances.get(site) {
        return usize::from(alliance);
    }
    HALLS
        .iter()
        .find(|h| h.site == site)
        .map_or(0, |h| h.alliance)
}

/// 当日同盟的两个阵营，各按 `HALLS` 顺序列出宗门 site。
pub(crate) fn blocs(s: &Society) -> [Vec<&'static str>; 2] {
    let mut out: [Vec<&'static str>; 2] = [Vec::new(), Vec::new()];
    for h in &HALLS {
        if let Some(bloc) = out.get_mut(alliance_of(s, h.site)) {
            bloc.push(h.site);
        }
    }
    out
}

/// 为出使宗门挑选唯一目的宗门：在当日对盟中选好感最高者；
/// 同分时按 `HALLS` 顺序轮位（起点为出发宗门的序号），使各宗结伴倾向稳定而可复现。
pub(crate) fn envoy_target(s: &Society, origin: &str) -> Option<&'static str> {
    let origin_index = HALLS.iter().position(|h| h.site == origin)?;
    let origin_bloc = alliance_of(s, origin);
    let candidates: Vec<&'static str> = HALLS
        .iter()
        .filter(|h| alliance_of(s, h.site) != origin_bloc)
        .map(|h| h.site)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let mut best = candidates[origin_index % candidates.len()];
    for &site in &candidates {
        if affinity_between(s, origin, site) > affinity_between(s, origin, best) {
            best = site;
        }
    }
    Some(best)
}

/// 地图与对话读取的出使目的地：优先用当日保存的目标；旧档缺目标时也选出唯一对盟。
pub(crate) fn resolve_envoy_target(s: &Society, id: &str, origin: &str) -> Option<&'static str> {
    let origin_bloc = alliance_of(s, origin);
    if let Some(saved) = s.envoy_targets.get(id)
        && let Some(hall) = HALLS.iter().find(|h| h.site == saved.as_str())
        && alliance_of(s, hall.site) != origin_bloc
    {
        return Some(hall.site);
    }
    envoy_target(s, origin)
}

/// 盟内实拨灵草后，援受两宗按实拨株数增进好感。
pub(crate) fn on_aid(s: &mut Society, donor: &str, needy: &str, amount: u32) {
    let delta = AID_AFFINITY_PER_HERB.saturating_mul(amount.min(24) as i32);
    shift_affinity(s, donor, needy, delta);
}

pub(crate) fn on_war_declared(s: &mut Society) {
    shift_cross_affinity(s, -WAR_DECLARE_AFFINITY_DROP);
}

pub(crate) fn on_war_settled(s: &mut Society) {
    shift_cross_affinity(s, -WAR_SETTLE_AFFINITY_DROP);
}

/// 战争只恶化当日分属两盟的宗门对；同阵营内部好感不受战事直接冲击。
fn shift_cross_affinity(s: &mut Society, delta: i32) {
    for (index, a) in HALLS.iter().enumerate() {
        for b in &HALLS[index + 1..] {
            if alliance_of(s, a.site) != alliance_of(s, b.site) {
                shift_affinity(s, a.site, b.site, delta);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct Proposal {
    affinity: i32,
    resources: i32,
    renewal: i32,
    total: i32,
}

fn score_partition(
    s: &Society,
    halls: &BTreeMap<String, Hall>,
    partition: &[[usize; 2]; 2],
) -> Proposal {
    let has_winner = s.vein.is_some();
    let mut affinity = 0i32;
    let mut resources = 0i32;
    let mut renewal = 0i32;
    for pair in partition {
        let a = HALLS[pair[0]].site;
        let b = HALLS[pair[1]].site;
        affinity += i32::from(affinity_between(s, a, b));
        let herbs_a = halls.get(a).map_or(0, |hall| hall.herbs.min(24) as i32);
        let herbs_b = halls.get(b).map_or(0, |hall| hall.herbs.min(24) as i32);
        resources += (herbs_a - herbs_b).abs() / RESOURCE_GAP_DIVISOR;
        let bloc_a = alliance_of(s, a);
        let bloc_b = alliance_of(s, b);
        // 胜盟必属旧两盟之一，跨旧盟的搭档必然包含胜盟。
        if has_winner && bloc_a != bloc_b {
            renewal += DEFEAT_RENEWAL_BONUS;
        }
    }
    Proposal {
        affinity,
        resources,
        renewal,
        total: affinity + resources + renewal,
    }
}

/// 仅在停战期满标记待议盟的次日、派差前评估三种 2:2 组合；改盟时返回大事记正文。
pub(crate) fn maybe_realign(s: &mut Society, halls: &BTreeMap<String, Hall>) -> Option<String> {
    if s.wars == 0 || s.war_days > 0 || s.truce_days > 0 || s.tension != 0 {
        return None;
    }
    let same_bloc = |partition: &[[usize; 2]; 2]| {
        partition
            .iter()
            .all(|pair| alliance_of(s, HALLS[pair[0]].site) == alliance_of(s, HALLS[pair[1]].site))
    };
    let current = PARTITIONS.iter().position(same_bloc)?;
    let current_score = score_partition(s, halls, &PARTITIONS[current]);
    let mut best: Option<(usize, Proposal)> = None;
    for (index, partition) in PARTITIONS.iter().enumerate() {
        if index == current {
            continue;
        }
        let proposal = score_partition(s, halls, partition);
        if best.is_none_or(|(_, previous)| proposal.total > previous.total) {
            best = Some((index, proposal));
        }
    }
    let (index, challenger) = best?;
    if challenger.total - current_score.total < REALIGN_MARGIN {
        return None;
    }
    let mut next = BTreeMap::new();
    for (label, pair) in PARTITIONS[index].iter().enumerate() {
        for &hall in pair {
            next.insert(HALLS[hall].site.to_owned(), label as u8);
        }
    }
    s.alliances = next;
    let pair_name = |pair: &[usize; 2]| {
        format!(
            "{}与{}",
            name_of(HALLS[pair[0]].site),
            name_of(HALLS[pair[1]].site)
        )
    };
    let mut reasons = Vec::new();
    if challenger.affinity > current_score.affinity {
        reasons.push("两宗交好");
    }
    if challenger.resources > current_score.resources {
        reasons.push("药库互补");
    }
    let mut cause = reasons.join("、");
    let without_renewal =
        (challenger.total - challenger.renewal) - (current_score.total - current_score.renewal);
    if challenger.renewal > current_score.renewal && without_renewal < REALIGN_MARGIN {
        if !cause.is_empty() {
            cause.push_str("，兼旧盟失利后思变");
        } else {
            cause.push_str("旧盟失利后思变");
        }
    }
    if cause.is_empty() {
        cause.push_str("新盟更合四宗之利");
    }
    Some(format!(
        "雾汀战后改盟，甲盟{}，乙盟{}。因{}。",
        pair_name(&PARTITIONS[index][0]),
        pair_name(&PARTITIONS[index][1]),
        cause
    ))
}

fn valid_alliances(alliances: &BTreeMap<String, u8>) -> bool {
    if alliances.is_empty() {
        return true;
    }
    if alliances.len() != HALLS.len() {
        return false;
    }
    let mut counts = [0usize; 2];
    for hall in &HALLS {
        match alliances.get(hall.site).copied() {
            Some(0) => counts[0] += 1,
            Some(1) => counts[1] += 1,
            _ => return false,
        }
    }
    counts == [2, 2]
}

fn canonical_affinity_key(key: &str) -> bool {
    let Some((a, b)) = key.split_once('|') else {
        return false;
    };
    let Some(a) = HALLS
        .iter()
        .find(|hall| hall.site == a)
        .map(|hall| hall.site)
    else {
        return false;
    };
    let Some(b) = HALLS
        .iter()
        .find(|hall| hall.site == b)
        .map(|hall| hall.site)
    else {
        return false;
    };
    a < b
}

/// 读档校验：同盟须空或四宗齐全且 2:2；好感键须规范且值在 -100..=100；
/// 出使目标只能指向在世且当日确实出使的门人，目的地须为其当日对盟山门。
pub(crate) fn valid(s: &Society) -> bool {
    if !valid_alliances(&s.alliances) {
        return false;
    }
    if s.affinity
        .iter()
        .any(|(key, value)| !(-100..=100).contains(value) || !canonical_affinity_key(key))
    {
        return false;
    }
    s.envoy_targets.iter().all(|(id, target)| {
        let Some(person) = s.people.get(id) else {
            return false;
        };
        if person.died.is_some() || s.duties.get(id) != Some(&Duty::Envoy) {
            return false;
        }
        let Some(origin) = person.sect.as_deref() else {
            return false;
        };
        let Some(hall) = HALLS.iter().find(|hall| hall.site == target.as_str()) else {
            return false;
        };
        alliance_of(s, hall.site) != alliance_of(s, origin)
    })
}
