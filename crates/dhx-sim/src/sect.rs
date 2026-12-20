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
    realm::Realm,
    save::{Hall, SectLedger},
};

const HALLS: [(&str, u64, &str); 2] = [
    ("sect.jianhe", 3101, "jianhe"),
    ("sect.bailu", 3102, "bailu"),
];
#[derive(Resource)]
pub(crate) struct Sects(pub SectLedger);
impl Sects {
    pub fn restore(mut ledger: SectLedger) -> Result<Self, SimError> {
        if ledger == SectLedger::default() {
            for (id, _, _) in HALLS {
                ledger.halls.insert(
                    id.into(),
                    Hall {
                        herbs: 6,
                        ..Default::default()
                    },
                );
            }
        }
        if ledger.halls.len() != 2
            || HALLS
                .iter()
                .any(|(id, _, _)| ledger.halls.get(*id).is_none_or(|h| h.herbs > 24))
            || ledger
                .member
                .as_ref()
                .map_or(ledger.contribution != 0, |id| {
                    ledger.halls.get(id).is_none_or(|h| h.hostile)
                })
        {
            return Err(SimError::InvalidSave("分院或师承记录不一致".into()));
        }
        Ok(Self(ledger))
    }
    pub fn advance(&mut self, start: u64, end: u64) {
        for day in start + 1..=end {
            for (id, h) in &mut self.0.halls {
                // 药谷两日一收，剑宗三日一收。每日可供一名弟子行功。
                if day.is_multiple_of(if id == "sect.bailu" { 2 } else { 3 }) {
                    h.herbs = (h.herbs + 5).min(24);
                }
                if h.herbs >= 2 {
                    h.herbs -= 2;
                    h.training_days = h.training_days.saturating_add(1);
                }
            }
        }
    }
}

pub fn spawn_hostile(world: &mut World, site: &str, pos: Pos) -> bool {
    let Some(&(_, id, key)) = HALLS.iter().find(|h| h.0 == site) else {
        return false;
    };
    if !world.resource::<Sects>().0.halls[site].hostile {
        return false;
    }
    if !world.resource::<DeadEnemies>().ids.contains(&id) {
        let reg = world.resource::<RegistryRes>().0.clone();
        crate::spawn::spawn_enemy(
            world,
            &reg,
            id,
            &format!("enemy.disciple_{key}"),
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
    if nearest_interactable(world).is_none_or(|it| it.target != site) {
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
        let Some(&(_, _, key)) = HALLS.iter().find(|h| h.0 == site) else {
            return Err("此处没有传功弟子");
        };
        if ledger.halls[site].hostile || carving {
            return Err("无法在此传功");
        }
        key
    };
    match action {
        Join => {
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
            Ok("已离开师门，保留所学，门贡清零。")
        }
        Donate if member => {
            if ledger.halls[site].herbs > 21 {
                return Err("药库已满，请待弟子行功后再来");
            }
            if !consume_item(
                &mut world.resource_mut::<PlayerData>(),
                crate::cultivation::HERB,
                3,
            ) {
                return Err("需要三株灵草");
            }
            let mut s = world.resource_mut::<Sects>();
            s.0.halls.get_mut(site).ok_or("分院已关闭")?.herbs += 3;
            s.0.contribution = s.0.contribution.saturating_add(3);
            Ok("灵草已入药库，门贡 +3。")
        }
        Study | Inscribe | TraceSword => {
            let manual = format!("item.manual_{key}");
            if count_item(pd, &manual) > 0 || pd.learned_techniques.contains(&format!("tech.{key}"))
            {
                return Err("已持有或习得此传承");
            }
            if action == Study && (!member || ledger.contribution < 3) {
                return Err("需本门弟子及三点门贡");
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
                world.resource_mut::<Sects>().0.contribution -= 3;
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
