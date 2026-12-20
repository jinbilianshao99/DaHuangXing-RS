//! v0.9.x 宗门风云审查回归：值守递补、战争推进与存读档一致性。

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::realm::{Realm, Stage};
use dhx_model::save::ItemInstance;
use dhx_sim::Game;

fn registry() -> Arc<ContentRegistry> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    Arc::new(ContentRegistry::load_dir(&dir).expect("content must load"))
}

fn profile() -> CharacterProfile {
    CharacterProfile {
        name: "林青".to_string(),
        origin: Origin::CultivationClan,
        age: 18,
        spiritual_root: SpiritualRoot::Single {
            element: Element::Wood,
        },
        attributes: Attributes::balanced(),
    }
}

/// 引气诀已修、站在雾汀谷北岸安全处的炼气一层角色。
fn valley(x: i32, y: i32) -> Game {
    let mut g = Game::new(registry(), 2026, &profile()).unwrap();
    let mut data = g.snapshot();
    let manual = data.player.next_item_id.max(1);
    data.player.next_item_id = manual + 1;
    data.player.inventory.push(ItemInstance {
        id: manual,
        def_id: "item.manual_yinqi".into(),
        quantity: 1,
    });
    data.player.map = "map.wuting".into();
    data.player.pos = dhx_model::Pos::new(x * 1000 + 500, y * 1000 + 500);
    data.player.cultivation.as_mut().unwrap().realm = Realm::QiRefining;
    data.player.cultivation.as_mut().unwrap().stage = Stage::Qi { layer: 1 };
    g = Game::from_save(g.registry().clone(), &data).unwrap();
    g.submit(Command::LearnTechnique { item: manual }).unwrap();
    g.step();
    g
}

fn rest_day(g: &mut Game) {
    g.submit(Command::RestDay).unwrap();
    g.step();
}

#[test]
fn fallen_adept_successor_returns_to_the_vacant_hall() {
    let mut g = valley(8, 7);
    {
        let reg = g.registry().clone();
        let mut data = g.snapshot();
        let p = data.sects.society.people.get_mut("adept.bailu").unwrap();
        p.died = Some(0);
        p.sect = None;
        p.home_map = None;
        g = Game::from_save(reg, &data).unwrap();
    }
    let mut joined = None;
    for _ in 0..30 {
        rest_day(&mut g);
        let s = g.sect_view().society;
        let p = &s.people["adept.bailu"];
        if p.died.is_none() && p.sect.is_some() {
            joined = Some((s.day, p.sect.clone().unwrap(), p.name.clone()));
            break;
        }
    }
    let (day, sect, name) = joined.expect("a successor should eventually take a hall post");
    assert_eq!(
        sect, "sect.bailu",
        "day {day}: {name} replaced adept.bailu but joined {sect}"
    );
}

#[test]
fn active_war_still_counts_down_when_one_hall_is_vacant() {
    let mut g = valley(8, 7);
    {
        let reg = g.registry().clone();
        let mut data = g.snapshot();
        data.sects.society.war_days = 1;
        data.sects.society.vein = Some("sect.jianhe".into());
        let p = data.sects.society.people.get_mut("adept.jianhe").unwrap();
        p.died = Some(0);
        p.sect = None;
        p.home_map = None;
        g = Game::from_save(reg, &data).unwrap();
    }
    rest_day(&mut g);
    let s = g.sect_view().society;
    assert_eq!(s.day, 1);
    assert_eq!(
        s.war_days, 0,
        "war day must be consumed even while a hall has no defender"
    );
    assert_eq!(s.wars, 1);
    assert_eq!(s.vein.as_deref(), Some("sect.bailu"));
}

#[test]
fn defeated_hall_loses_a_real_member_and_the_village_accounts_for_it() {
    let mut g = valley(8, 7);
    {
        let reg = g.registry().clone();
        let mut data = g.snapshot();
        data.sects.society.war_days = 1;
        data.sects.society.vein = Some("sect.bailu".into());
        // 百草灵谷原有值守已坐化，只剩村民铁匠入了外门并达到炼气一层。
        {
            let adept = data.sects.society.people.get_mut("adept.bailu").unwrap();
            adept.died = Some(0);
            adept.sect = None;
            adept.home_map = None;
        }
        {
            let smith = data.sects.society.people.get_mut("npc.blacksmith").unwrap();
            smith.realm = Realm::QiRefining;
            smith.stage = Stage::Qi { layer: 1 };
            smith.manual = Some("tech.yinqi".into());
            smith.sect = Some("sect.bailu".into());
        }
        g = Game::from_save(reg, &data).unwrap();
    }
    rest_day(&mut g);
    let s = g.sect_view().society;
    assert_eq!(s.day, 1);
    assert_eq!(s.war_days, 0);
    assert_eq!(s.vein.as_deref(), Some("sect.jianhe"), "剑宗兵力占优应夺矿");
    let fallen = &s.people["npc.blacksmith"];
    assert_eq!(fallen.died, Some(1), "败方弟子应战殁并留下死亡日期");
    assert!(fallen.sect.is_none());
    assert!(
        s.news
            .iter()
            .any(|n| n.contains("铁匠") && n.contains("战殁"))
    );
    let village = g.snapshot().village.unwrap();
    let resident = &village.people["npc.blacksmith"];
    assert!(resident.deceased, "战殁者须同步退出村账活动");
    assert_eq!(resident.plan, dhx_model::village::Plan::Rest);
    // 读档时修士名册、村账生死与分院库存必须仍然自洽。
    let reloaded = Game::from_save(g.registry().clone(), &g.snapshot());
    assert!(reloaded.is_ok(), "战后存档应可恢复: {:?}", reloaded.err());
}

#[test]
fn relocated_villager_leaves_village_account_and_reads_back() {
    let g = valley(8, 7);
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.player.map = "map.shidengdu".into();
    data.player.pos = dhx_model::Pos::new(33 * 1000 + 500, 25 * 1000 + 500);
    {
        let p = data.sects.society.people.get_mut("npc.blacksmith").unwrap();
        p.realm = Realm::QiRefining;
        p.stage = Stage::Qi { layer: 1 };
        p.manual = Some("tech.yinqi".into());
        p.sect = Some("sect.bailu".into());
        p.home_map = Some("map.bailu".into());
    }
    data.village
        .as_mut()
        .unwrap()
        .people
        .get_mut("npc.blacksmith")
        .unwrap()
        .relocated = true;
    data.village
        .as_mut()
        .unwrap()
        .people
        .get_mut("npc.blacksmith")
        .unwrap()
        .plan = dhx_model::village::Plan::Rest;
    let mut g = Game::from_save(reg, &data).unwrap();
    assert!(
        !g.view()
            .entities
            .iter()
            .any(|e| e.def_id == "npc.blacksmith"),
        "迁居者应从石灯渡地图消失"
    );
    let village = g.village_view();
    assert!(
        !village.residents.iter().any(|r| r.id == "npc.blacksmith"),
        "迁居者应从石灯渡村账活动名单移除"
    );
    assert_eq!(village.residents.len(), 6, "其余村民仍在村账");

    let mut reloaded = Game::from_save(g.registry().clone(), &g.snapshot()).unwrap();
    assert!(
        !reloaded
            .view()
            .entities
            .iter()
            .any(|e| e.def_id == "npc.blacksmith"),
        "读档后迁居者不应回到石灯渡"
    );
    assert!(
        reloaded
            .village_view()
            .residents
            .iter()
            .all(|r| r.id != "npc.blacksmith")
    );
}

#[test]
fn sect_assignment_records_the_sect_home_map() {
    let mut g = valley(8, 7);
    for _ in 0..60 {
        rest_day(&mut g);
    }
    let s = g.sect_view().society;
    let assigned: Vec<_> = s
        .people
        .iter()
        .filter(|(id, p)| id.starts_with("npc.") && p.sect.is_some())
        .collect();
    assert!(!assigned.is_empty(), "应有村民拜入宗门");
    for (id, p) in &s.people {
        if p.sect.is_some() {
            let key = p.sect.as_deref().unwrap().strip_prefix("sect.").unwrap();
            assert_eq!(
                p.home_map.as_deref(),
                Some(format!("map.{key}").as_str()),
                "{id} 的迁居地图应与师承分院对应"
            );
        } else if p.died.is_none() && p.manual.is_some() && p.realm != Realm::Mortal {
            // 未拜师的在世修士仍在石灯渡修习。
            assert!(p.home_map.is_none(), "{id} 未拜师不应迁居");
        }
    }
    // 拜师村民的石灯渡村账应同步标记迁出。
    let village = g.snapshot().village.unwrap();
    for (id, p) in &s.people {
        if id.starts_with("npc.") && p.sect.is_some() {
            assert!(village.people[id].relocated, "{id} 拜师后村账应标记迁出");
        }
    }
}

#[test]
fn promotion_requires_contribution_and_realm_and_persists() {
    use dhx_model::command::SectAction;
    let mut g = valley(8, 7);
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.player.map = "map.wuting".into();
    data.player.pos = dhx_model::Pos::new(8 * 1000 + 500, 7 * 1000 + 500);
    data.sects.member = Some("sect.jianhe".into());
    data.sects.contribution = 15;
    data.sects.member_rank = 0;
    g = Game::from_save(reg, &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Promote,
    })
    .unwrap();
    g.step();
    let s = g.sect_view();
    assert_eq!(s.member_rank, 1, "外门应晋升内门");
    assert_eq!(s.contribution, 0, "晋升应扣除15点门贡");

    // 境界不足不能晋升。
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.player.cultivation.as_mut().unwrap().realm = Realm::Mortal;
    let mut g = Game::from_save(reg, &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Promote,
    })
    .unwrap();
    g.step();
    assert_eq!(g.sect_view().member_rank, 1);
    assert_eq!(g.sect_view().contribution, 0);

    // 门贡不足不能晋升。
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.player.cultivation.as_mut().unwrap().realm = Realm::QiRefining;
    data.player.cultivation.as_mut().unwrap().realm = Realm::Foundation;
    data.sects.contribution = 14;
    let mut g = Game::from_save(reg, &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Promote,
    })
    .unwrap();
    g.step();
    assert_eq!(g.sect_view().member_rank, 1);

    // 到长老后不可继续晋升。
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.sects.member_rank = 3;
    data.sects.contribution = 999;
    let mut g = Game::from_save(reg, &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Promote,
    })
    .unwrap();
    g.step();
    assert_eq!(g.sect_view().member_rank, 3);

    // 辞门清空职级。
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.sects.member_rank = 2;
    let mut g = Game::from_save(reg, &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Leave,
    })
    .unwrap();
    g.step();
    let s = g.sect_view();
    assert_eq!(s.member, None);
    assert_eq!(s.member_rank, 0, "辞门应清空职级");

    // 晋升后的存档可往返。
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.sects.member = Some("sect.jianhe".into());
    data.sects.contribution = 45;
    data.sects.member_rank = 1;
    data.player.cultivation.as_mut().unwrap().realm = Realm::Foundation;
    let mut g = Game::from_save(reg, &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Promote,
    })
    .unwrap();
    g.step();
    let saved = g.snapshot();
    assert_eq!(saved.sects.member_rank, 2);
    let restored = Game::from_save(g.registry().clone(), &saved).unwrap();
    assert_eq!(restored.sect_view().member_rank, 2);
    assert_eq!(restored.sect_view().contribution, 0);
}

#[test]
fn rank_unlocks_larger_donation_and_cheaper_study() {
    use dhx_model::command::SectAction;
    let g = valley(8, 7);
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.player.map = "map.wuting".into();
    data.player.pos = dhx_model::Pos::new(8 * 1000 + 500, 7 * 1000 + 500);
    data.sects.member = Some("sect.jianhe".into());
    data.player.inventory.push(ItemInstance {
        id: data.player.next_item_id,
        def_id: "item.spirit_herb".into(),
        quantity: 12,
    });
    data.player.next_item_id += 1;
    // 外门捐3株得3贡。
    data.sects.member_rank = 0;
    let mut g = Game::from_save(reg.clone(), &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Donate,
    })
    .unwrap();
    g.step();
    let s = g.sect_view();
    assert_eq!(s.halls["sect.jianhe"].herbs, 9);
    assert_eq!(s.contribution, 3);

    // 内门捐6株得6贡。
    let mut data = g.snapshot();
    data.sects.member_rank = 1;
    let mut g = Game::from_save(reg.clone(), &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Donate,
    })
    .unwrap();
    g.step();
    let s = g.sect_view();
    assert_eq!(s.halls["sect.jianhe"].herbs, 15);
    assert_eq!(s.contribution, 9);

    // 真传请授本门功法只需1点门贡。
    let mut data = g.snapshot();
    data.sects.member_rank = 2;
    data.sects.contribution = 1;
    let mut g = Game::from_save(reg.clone(), &data).unwrap();
    g.submit(Command::Sect {
        site: "sect.jianhe".into(),
        action: SectAction::Study,
    })
    .unwrap();
    g.step();
    let s = g.sect_view();
    assert_eq!(s.contribution, 0);
    assert!(
        g.snapshot()
            .player
            .inventory
            .iter()
            .any(|i| i.def_id == "item.manual_jianhe")
    );
}

#[test]
fn player_rank_contributes_to_sect_war_strength() {
    let g = valley(8, 7);
    let reg = g.registry().clone();
    let mut data = g.snapshot();
    data.sects.member = Some("sect.jianhe".into());
    data.sects.member_rank = 3;
    data.sects.society.war_days = 1;
    data.sects.society.vein = Some("sect.bailu".into());
    // 只保留玩家兵力，另一院无人。
    for p in data.sects.society.people.values_mut() {
        p.sect = None;
        p.manual = None;
        p.home_map = None;
    }
    let c = data.player.cultivation.as_mut().unwrap();
    c.realm = Realm::GoldenCore;
    c.stage = Stage::Early;
    let mut g = Game::from_save(reg, &data).unwrap();
    rest_day(&mut g);
    let s = g.sect_view().society;
    assert_eq!(s.war_days, 0);
    assert_eq!(
        s.vein.as_deref(),
        Some("sect.jianhe"),
        "结丹长老玩家应显著增强本宗兵力并夺得灵脉"
    );
    assert_eq!(s.wars, 1);
}
