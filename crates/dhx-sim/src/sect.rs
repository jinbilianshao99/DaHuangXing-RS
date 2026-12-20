//! 雾汀谷分院。日结与地图加载无关，敌对时由实时战斗处理死亡与掉落。
use crate::{
    components::*,
    error::SimError,
    systems::{consume_item, count_item, nearest_interactable, try_add_outputs},
    util::{error_event, toast},
};
use bevy_ecs::prelude::*;
use dhx_content::types::RecipeIO;
use dhx_model::{
    Pos,
    command::SectAction,
    event::EventKind,
    realm::Realm,
    save::{Hall, SectLedger},
};

pub(crate) struct HallDef {
    pub site: &'static str,
    pub id: u64,
    pub key: &'static str,
    pub alliance: usize,
}

pub(crate) const HALLS: [HallDef; 4] = [
    HallDef {
        site: "sect.jianhe",
        id: 3101,
        key: "jianhe",
        alliance: 0,
    },
    HallDef {
        site: "sect.tiangong",
        id: 3103,
        key: "tiangong",
        alliance: 0,
    },
    HallDef {
        site: "sect.bailu",
        id: 3102,
        key: "bailu",
        alliance: 1,
    },
    HallDef {
        site: "sect.wanshou",
        id: 3104,
        key: "wanshou",
        alliance: 1,
    },
];
pub(crate) const NAMES: [&str; 4] = ["青玄剑宗", "天工阁", "百草灵谷", "万兽山"];

pub(crate) fn alliance_of(site: &str) -> usize {
    HALLS
        .iter()
        .find(|h| h.site == site)
        .map(|h| h.alliance)
        .unwrap_or(0)
}

pub(crate) fn name_of(site: &str) -> &'static str {
    HALLS
        .iter()
        .position(|h| h.site == site)
        .map(|index| NAMES[index])
        .unwrap_or("山门")
}
pub(crate) const RANK_LABELS: [&str; 4] = ["外门", "内门", "真传", "长老"];
/// 晋升到下一职级所需门贡：外门→内门15、内门→真传45、真传→长老90。
pub(crate) const RANK_CONTRIBUTION: [u32; 3] = [15, 45, 90];
/// 晋升到下一职级所需的最低大境界索引。
pub(crate) const RANK_REALM: [u8; 3] = [
    Realm::QiRefining.index(),
    Realm::Foundation.index(),
    Realm::GoldenCore.index(),
];
/// 各职级单次捐药数量与门贡（内门以上可大额捐药）。
pub(crate) const RANK_DONATION: [u32; 4] = [3, 6, 9, 12];
/// 各职级请授本门功法所需门贡（真传及以上减免）。
pub(crate) const RANK_STUDY_COST: [u32; 4] = [3, 2, 1, 1];

/// 玩家本门职级对宗门战兵力的贡献：境界基础 + 职级加成。
pub(crate) fn player_power(realm_index: u8, rank: u8) -> u32 {
    1 + u32::from(realm_index) * 3 + u32::from(rank) * 2
}
#[derive(Resource)]
pub(crate) struct Sects(pub SectLedger);
impl Sects {
    pub fn restore(
        mut ledger: SectLedger,
        reg: &dhx_content::ContentRegistry,
        day: u64,
    ) -> Result<Self, SimError> {
        if ledger == SectLedger::default() {
            for h in HALLS {
                ledger.halls.insert(
                    h.site.into(),
                    Hall {
                        herbs: 6,
                        ..Default::default()
                    },
                );
            }
        }
        if usize::from(ledger.member_rank) >= RANK_LABELS.len()
            || ledger.halls.len() != HALLS.len()
            || HALLS
                .iter()
                .any(|h| ledger.halls.get(h.site).is_none_or(|h| h.herbs > 24))
            || ledger
                .member
                .as_ref()
                .map_or(ledger.contribution != 0 || ledger.member_rank != 0, |id| {
                    ledger.halls.get(id).is_none_or(|h| h.hostile)
                })
        {
            return Err(SimError::InvalidSave("分院或师承记录不一致".into()));
        }
        crate::society::restore(&mut ledger.society, reg, day)?;
        Ok(Self(ledger))
    }
}

pub fn spawn_hostile(world: &mut World, site: &str, pos: Pos) -> bool {
    let Some(h) = HALLS.iter().find(|h| h.site == site) else {
        return false;
    };
    if !world.resource::<Sects>().0.halls[site].hostile {
        return false;
    }
    if !world.resource::<DeadEnemies>().ids.contains(&h.id) {
        let reg = world.resource::<RegistryRes>().0.clone();
        crate::spawn::spawn_enemy(
            world,
            &reg,
            h.id,
            &format!("enemy.disciple_{}", h.key),
            pos,
            false,
        );
    }
    true
}

pub fn act(world: &mut World, site: &str, action: SectAction) {
    match execute(world, site, action) {
        Ok(msg) => toast(world, msg.to_owned(), "good"),
        Err(msg) => error_event(world, "sect_denied", msg),
    }
}
fn execute(
    world: &mut World,
    site: &str,
    action: SectAction,
) -> Result<&'static str, &'static str> {
    use SectAction::*;
    let nearby = nearest_interactable(world).ok_or("请靠近传功弟子或遗刻")?;
    let home =
        nearby.target.starts_with("hall.") && nearby.target.replacen("hall.", "sect.", 1) == site;
    if nearby.target != site && !home {
        return Err("请靠近传功弟子或遗刻");
    }
    let reg = world.resource::<RegistryRes>().0.clone();
    let pd = world.resource::<PlayerData>();
    let realm = pd.cultivation.realm.index();
    let ledger = &world.resource::<Sects>().0;
    let member = ledger.member.as_deref() == Some(site);
    let carving = matches!(action, Inscribe | TraceSword);
    let stones = if action == TraceSword { 5 } else { 3 };
    let key = if carving && site == "stele.wuting" {
        if action == TraceSword {
            "jianhe"
        } else {
            "guixu"
        }
    } else {
        if carving || ledger.halls.get(site).is_none_or(|h| h.hostile) {
            return Err("此处不可传功");
        }
        HALLS.iter().find(|h| h.site == site).ok_or("未知山门")?.key
    };
    match action {
        Join => {
            if home || !crate::society::open(ledger.society.day) {
                return Err("仅在开山日由雾汀谷接引弟子收徒");
            }
            if ledger.member.is_some() {
                return Err("已有师承，需先退出原门派");
            }
            if realm < Realm::QiRefining.index() {
                return Err("先修至炼气一层，方可入门");
            }
            world.resource_mut::<Sects>().0.member = Some(site.into());
            Ok("已入外门。交三株灵草可得三点门贡。")
        }
        Attack => {
            if member {
                return Err("同门不可相残，须先出师");
            }
            let (e, pos) = world
                .query::<(Entity, &Position, &Interactable)>()
                .iter(world)
                .find(|(_, _, i)| i.id == site)
                .map(|(e, p, _)| (e, p.0))
                .ok_or("弟子已离开")?;
            if reg.enemy(&format!("enemy.disciple_{key}")).is_none() {
                return Err("弟子战斗配置缺失");
            }
            world
                .resource_mut::<Sects>()
                .0
                .halls
                .get_mut(site)
                .ok_or("分院已关闭")?
                .hostile = true;
            world.despawn(e);
            spawn_hostile(world, site, pos);
            Ok("分院已与你为敌，击杀后可拾取功法。")
        }
        Leave if member => {
            let mut s = world.resource_mut::<Sects>();
            s.0.member = None;
            s.0.contribution = 0;
            s.0.member_rank = 0;
            Ok("已离开师门，保留所学，门贡清零。")
        }
        Donate if member => {
            let amount = RANK_DONATION[ledger.member_rank as usize];
            if !consume_item(
                &mut world.resource_mut::<PlayerData>(),
                crate::cultivation::HERB,
                amount,
            ) {
                return Err("灵草不足");
            }
            let mut s = world.resource_mut::<Sects>();
            let hall = s.0.halls.get_mut(site).ok_or("分院已关闭")?;
            let stored = amount.min(24u32.saturating_sub(hall.herbs));
            let relief = amount - stored;
            hall.herbs += stored;
            s.0.contribution = s.0.contribution.saturating_add(amount);
            if relief > 0 {
                let day = s.0.society.day + 1;
                let news = &mut s.0.society.news;
                if news.len() == crate::society::HISTORY {
                    news.pop_front();
                }
                news.push_back(format!(
                    "第{}日　{}施药救济过路伤者，义诊消耗灵草{}株",
                    day,
                    name_of(site),
                    relief
                ));
            }
            Ok("灵草已入药库。")
        }
        Promote if member => {
            if ledger.member_rank >= 3 {
                return Err("已是长老，职级已满");
            }
            let need = RANK_CONTRIBUTION[ledger.member_rank as usize];
            if ledger.contribution < need {
                return Err("门贡不足，暂不能晋升");
            }
            if realm < RANK_REALM[ledger.member_rank as usize] {
                return Err("境界不足，暂不能晋升");
            }
            let rank = ledger.member_rank + 1;
            let label = RANK_LABELS[rank as usize];
            {
                let mut s = world.resource_mut::<Sects>();
                s.0.contribution -= need;
                s.0.member_rank = rank;
            }
            crate::util::emit(
                world,
                EventKind::SectRankUp {
                    sect: site.into(),
                    rank,
                    label: label.to_string(),
                },
            );
            Ok("晋升成功，已耗门贡。")
        }
        Study | Inscribe | TraceSword => {
            let manual = format!("item.manual_{key}");
            if count_item(pd, &manual) > 0 || pd.learned_techniques.contains(&format!("tech.{key}"))
            {
                return Err("已持有或习得此传承");
            }
            let study_cost = RANK_STUDY_COST[ledger.member_rank as usize];
            if action == Study && (!member || ledger.contribution < study_cost) {
                return Err("需本门弟子及足够门贡");
            }
            if action == Inscribe && realm < Realm::GoldenCore.index() {
                return Err("结丹后方能参透道卷");
            }
            if action == TraceSword && realm < Realm::QiRefining.index() {
                return Err("炼气后方能追摹剑痕");
            }
            if carving && count_item(pd, "item.spirit_stone") < stones {
                return Err("灵石不足，可到谷中东滩或黑风林古脉采集");
            }
            if !try_add_outputs(
                &mut world.resource_mut::<PlayerData>(),
                &reg,
                &[RecipeIO {
                    item: manual,
                    qty: 1,
                }],
            ) {
                return Err("行囊已满，无法收卷");
            }
            if action == Study {
                world.resource_mut::<Sects>().0.contribution -= study_cost;
            } else {
                consume_item(
                    &mut world.resource_mut::<PlayerData>(),
                    "item.spirit_stone",
                    stones,
                );
            }
            Ok("秘籍已收入行囊，按 I 研习并切换主修。")
        }
        _ => Err("你尚未拜入此门"),
    }
}
