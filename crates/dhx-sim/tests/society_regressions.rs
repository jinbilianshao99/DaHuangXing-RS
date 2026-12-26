//! v0.9.x 宗门风云审查回归：值守递补、战争推进与存读档一致性。

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::realm::{Realm, Stage};
use dhx_model::save::{Duty, ItemInstance};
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
    data.player.pos = dhx_model::Pos::new(10 * 1000 + 500, 8 * 1000 + 500);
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
    data.player.pos = dhx_model::Pos::new(10 * 1000 + 500, 8 * 1000 + 500);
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

#[test]
fn every_hall_can_win_the_vein_and_receive_recruits() {
    for (key, name) in [
        ("jianhe", "青玄剑宗"),
        ("tiangong", "天工阁"),
        ("bailu", "百草灵谷"),
        ("wanshou", "万兽山"),
    ] {
        let site = format!("sect.{key}");
        let mut save = valley(10, 8).snapshot();
        save.sects.society.war_days = 1;
        save.sects.halls.get_mut(&site).unwrap().herbs = 24;
        let smith = save.sects.society.people.get_mut("npc.blacksmith").unwrap();
        smith.realm = Realm::QiRefining;
        smith.stage = Stage::Qi { layer: 1 };
        smith.manual = Some("tech.yinqi".into());
        let mut game = Game::from_save(registry(), &save).unwrap();
        rest_day(&mut game);
        let s = game.sect_view().society;
        assert_eq!(s.vein.as_ref(), Some(&site));
        assert_eq!(s.people["npc.blacksmith"].sect.as_ref(), Some(&site));
        assert!(s.news.iter().any(|n| n.contains(&format!("{name}夺得"))));
        assert!(
            s.people
                .values()
                .any(|p| p.death_cause == Some(dhx_model::save::DeathCause::War))
        );
        let mut save = game.snapshot();
        save.player.map = format!("map.{key}");
        save.player.pos = dhx_model::Pos::new(22500, 28500);
        let mut game = Game::from_save(registry(), &save).unwrap();
        for _ in 0..3 {
            rest_day(&mut game);
        }
        assert_eq!(
            game.sect_view().society.people["npc.blacksmith"].manual,
            Some(format!("tech.{key}"))
        );
        // 入门弟子按当日差事出勤：在家的差事必能看到其值守牌，出使日则离山。
        let mut saw_at_home = false;
        for _ in 0..8 {
            let day = game.sect_view().society.day;
            let duty = game.sect_view().society.duties["npc.blacksmith"];
            let visible = game
                .view()
                .entities
                .iter()
                .any(|e| e.def_id == "disciple.npc.blacksmith");
            if duty == Duty::Envoy {
                assert!(!visible, "day {day}: 出使弟子不应在本山门出勤");
            } else if matches!(
                duty,
                Duty::Train
                    | Duty::Study
                    | Duty::Settle
                    | Duty::Gather
                    | Duty::Guard
                    | Duty::Haul
                    | Duty::Tend
            ) {
                assert!(visible, "day {day}: 差事 {duty:?} 应在山门出勤");
                saw_at_home = true;
            }
            rest_day(&mut game);
        }
        assert!(saw_at_home, "入门弟子应在山门出勤");
    }
}

#[test]
fn two_hall_save_migrates_without_losing_membership() {
    let mut save = valley(10, 8).snapshot();
    save.game_version = "0.9.0".into();
    save.content_digest = "2559cf7d0eba74e743de4a61ed640fe5b742f795c939332c5d7e4b19cc2bcf04".into();
    for key in ["tiangong", "wanshou"] {
        save.sects.halls.remove(&format!("sect.{key}"));
        save.sects.society.people.remove(&format!("adept.{key}"));
    }
    save.sects.member = Some("sect.bailu".into());
    save.sects.contribution = 12;
    let g = Game::from_save(registry(), &save).unwrap();
    let s = g.sect_view();
    assert_eq!(s.halls.len(), 4);
    assert_eq!(s.society.people.len(), 12);
    assert_eq!(s.member, save.sects.member);
    assert_eq!(s.contribution, 12);
    let mut bad = g.snapshot();
    bad.sects.member_rank = 4;
    assert!(Game::from_save(registry(), &bad).is_err());
}

#[test]
fn diplomacy_respects_truces_and_resumes_identically_after_reload() {
    let mut g = valley(28, 8);
    let mut resumed = Game::from_save(g.registry().clone(), &g.snapshot()).unwrap();
    let mut saw_peace = false;
    let mut saw_mission = false;
    let mut saw_change = false;
    let mut realignments = Vec::new();
    let mut missions = 0;
    for _ in 0..360 {
        let before = g.sect_view().society;
        rest_day(&mut g);
        rest_day(&mut resumed);
        assert_eq!(g.sect_view(), resumed.sect_view());
        let now = g.sect_view().society;
        assert_eq!(now.day, before.day + 1);
        assert!((-100..=100).contains(&now.relations));
        assert!(now.truce_days <= 30);
        assert!(
            now.assignments
                .iter()
                .all(|(id, task)| now.people[id].died.is_none() && !task.trim().is_empty())
        );
        let sides = |s: &dhx_model::save::Society, site: &str| {
            s.alliances
                .get(site)
                .copied()
                .unwrap_or(u8::from(matches!(site, "sect.bailu" | "sect.wanshou")))
        };
        if g.sect_view()
            .halls
            .keys()
            .any(|k| sides(&now, k) != sides(&before, k))
        {
            assert_eq!(
                (before.war_days, before.truce_days, before.tension),
                (0, 0, 0)
            );
            assert!(before.wars > 0);
            assert_eq!(now.alliances.values().filter(|&&a| a == 0).count(), 2);
            assert!(before.talks_due);
            realignments.push(now.day);
        }
        assert_eq!(
            now.envoy_targets.len(),
            now.duties.values().filter(|&&d| d == Duty::Envoy).count()
        );
        for (id, target) in &now.envoy_targets {
            assert_eq!(now.duties[id], Duty::Envoy);
            let home = now.people[id].sect.as_deref().unwrap();
            assert_ne!(sides(&now, home), sides(&now, target));
            assert!(now.people[id].died.is_none());
            missions += 1;
        }
        assert_eq!(now.talks_due, before.truce_days == 1);
        assert!(now.affinity.values().all(|f| (-100..=100).contains(f)));
        saw_mission |= !now.assignments.is_empty();
        saw_change |= now.relations != before.relations;
        if now.wars > before.wars {
            assert!(now.truce_days > 0);
            saw_peace = true;
        }
        if before.truce_days > 0 {
            assert_eq!(now.war_days, 0);
            assert_eq!(now.wars, before.wars);
        }
        if now.day.is_multiple_of(9) || now.wars > before.wars {
            let data = g.snapshot();
            let bytes = serde_json::to_vec(&data).unwrap();
            resumed = Game::from_save(
                g.registry().clone(),
                &serde_json::from_slice(&bytes).unwrap(),
            )
            .unwrap();
            assert_eq!(g.sect_view(), resumed.sect_view());
        }
    }
    eprintln!(
        "wars={} missions={missions} realignments={realignments:?}",
        g.sect_view().society.wars
    );
    assert!(!realignments.is_empty() && missions > 0);
    assert!(saw_peace && saw_mission && saw_change);
    assert!(g.sect_view().society.wars >= 2);
}

#[test]
fn corrupt_diplomacy_is_rejected_and_missing_fields_default_to_neutral() {
    let game = valley(28, 8);
    let data = game.snapshot();
    let mut json = serde_json::to_value(&data).unwrap();
    let society = json["sects"]["society"].as_object_mut().unwrap();
    for key in [
        "relations",
        "truce_days",
        "assignments",
        "alliances",
        "affinity",
        "envoy_targets",
    ] {
        society.remove(key);
    }
    let old = Game::from_save(
        game.registry().clone(),
        &serde_json::from_value(json).unwrap(),
    )
    .unwrap();
    assert_eq!(old.sect_view(), game.sect_view());
    for value in [-101, 101] {
        let mut bad = data.clone();
        bad.sects.society.relations = value;
        assert!(Game::from_save(game.registry().clone(), &bad).is_err());
    }
    let mut bad = data.clone();
    bad.sects.society.truce_days = 31;
    assert!(Game::from_save(game.registry().clone(), &bad).is_err());
    let mut bad = data;
    bad.sects
        .society
        .assignments
        .insert("npc.unknown".into(), "出使".into());
    assert!(Game::from_save(game.registry().clone(), &bad).is_err());
}

#[test]
fn surplus_moves_between_allies_without_creating_extra_herbs() {
    let mut save = valley(28, 8).snapshot();
    save.sects.halls.get_mut("sect.jianhe").unwrap().herbs = 0;
    save.sects.halls.get_mut("sect.tiangong").unwrap().herbs = 18;
    let mut g = Game::from_save(registry(), &save).unwrap();
    rest_day(&mut g);
    let ledger = g.sect_view();
    // 剑宗采三株，天工耗两株修行，余下的变化来自同盟调拨。
    assert_eq!(ledger.halls["sect.jianhe"].herbs, 6);
    assert_eq!(ledger.halls["sect.tiangong"].herbs, 13);
    assert_eq!(ledger.halls["sect.jianhe"].training_days, 0);
    assert_eq!(ledger.halls["sect.tiangong"].training_days, 1);
    assert!(ledger.society.news.iter().any(|n| n.contains("援药")));
}

#[test]
fn wartime_jobs_replace_training_and_relations_determine_ceasefire() {
    let mut save = valley(28, 8).snapshot();
    save.sects.society.war_days = 1;
    for hall in save.sects.halls.values_mut() {
        hall.herbs = 18;
    }
    for (relations, expected_days) in [(-80, 4), (100, 10)] {
        save.sects.society.relations = relations;
        let mut g = Game::from_save(registry(), &save).unwrap();
        rest_day(&mut g);
        let ledger = g.sect_view();
        assert_eq!(ledger.society.truce_days, expected_days);
        assert!(ledger.halls.values().all(|h| h.training_days == 0));
        for key in ["jianhe", "tiangong", "bailu", "wanshou"] {
            let id = format!("adept.{key}");
            assert_eq!(ledger.society.people[&id].progress, 0);
            assert!(ledger.society.people[&id].died.is_none());
            let task = &ledger.society.assignments[&id];
            assert!(task.contains("守山") || task.contains("运粮"));
        }
    }
    save.sects.society.truce_days = 1;
    assert!(Game::from_save(registry(), &save).is_err());
}

#[test]
fn full_stores_do_not_lock_out_apprentices_or_create_free_credit() {
    use dhx_model::command::SectAction;
    let mut data = valley(38, 8).snapshot();
    data.sects.member = Some("sect.bailu".into());
    data.player.inventory = vec![ItemInstance {
        id: data.player.next_item_id,
        def_id: "item.spirit_herb".into(),
        quantity: 3,
    }];
    data.player.next_item_id += 1;
    let order = |game: &mut Game, action| {
        game.submit(Command::Sect {
            site: "sect.bailu".into(),
            action,
        })
        .unwrap();
        game.step();
    };
    for initial in [22, 24] {
        data.sects.halls.get_mut("sect.bailu").unwrap().herbs = initial;
        data.sects.society.news = std::iter::repeat_n("旧闻".into(), 24).collect();
        let mut g = Game::from_save(registry(), &data).unwrap();
        order(&mut g, SectAction::Donate);
        let ledger = g.sect_view();
        assert_eq!(ledger.contribution, 3);
        assert_eq!(ledger.halls["sect.bailu"].herbs, 24);
        assert!(g.snapshot().player.inventory.is_empty());
        assert_eq!(ledger.society.news.len(), 24);
        assert!(
            ledger
                .society
                .news
                .back()
                .unwrap()
                .contains(&format!("{}株", initial + 3 - 24))
        );
        order(&mut g, SectAction::Donate);
        assert_eq!(g.sect_view(), ledger);
        order(&mut g, SectAction::Study);
        assert_eq!(g.sect_view().contribution, 0);
        assert_eq!(g.snapshot().player.inventory[0].def_id, "item.manual_bailu");
    }
    data.player.inventory[0].quantity = 2;
    let mut g = Game::from_save(registry(), &data).unwrap();
    order(&mut g, SectAction::Donate);
    assert_eq!(g.sect_view(), data.sects);
    assert_eq!(g.snapshot().player.inventory, data.player.inventory);
}

/// 取当前地图上指定 def_id 的可交互实体。
fn entity(g: &mut Game, def_id: &str) -> Option<dhx_model::view::EntityView> {
    g.view().entities.into_iter().find(|e| e.def_id == def_id)
}

fn on_map(mut data: dhx_model::save::SaveData, map: &str, tile: [i32; 2]) -> Game {
    data.player.map = map.into();
    data.player.pos = dhx_model::Pos::new(tile[0] * 1000 + 500, tile[1] * 1000 + 500);
    Game::from_save(registry(), &data).unwrap()
}

#[test]
fn daily_duties_mirror_assignments_and_round_trip() {
    let mut g = valley(28, 8);
    for _ in 0..8 {
        rest_day(&mut g);
        let s = g.sect_view().society;
        assert!(!s.duties.is_empty());
        assert!(s.duties.keys().eq(s.assignments.keys()));
        assert!(s.assignments.values().all(|t| !t.trim().is_empty()));
    }
    let data = g.snapshot();
    let bytes = serde_json::to_vec(&data).unwrap();
    let restored = Game::from_save(registry(), &serde_json::from_slice(&bytes).unwrap()).unwrap();
    assert_eq!(restored.sect_view(), g.sect_view());
    // 有摘要却缺差事类型、或差事指向不存在的人，都属于不一致的存档。
    let mut bad = data.clone();
    let key = bad.sects.society.duties.keys().next().unwrap().clone();
    bad.sects.society.duties.remove(&key);
    assert!(Game::from_save(registry(), &bad).is_err());
    let mut bad = data;
    bad.sects
        .society
        .duties
        .insert("npc.unknown".into(), Duty::Envoy);
    assert!(Game::from_save(registry(), &bad).is_err());
}

#[test]
fn duties_place_disciples_at_posts_and_envoys_visit_the_rival_alliance() {
    let mut g = valley(28, 8);
    rest_day(&mut g);
    rest_day(&mut g); // 第二日：山门停招，值守弟子在本山门出勤。
    let mut base = g.snapshot();
    assert!(!(g.sect_view().society.day % 6 < 2));
    let plan = [
        ("adept.jianhe", Duty::Gather, "入山采药，为青玄剑宗补入灵草"),
        ("adept.tiangong", Duty::Envoy, "出使邻盟，携灵草修好"),
        ("adept.bailu", Duty::Guard, "战时守山，护卫百草灵谷山门"),
        ("adept.wanshou", Duty::Haul, "战时运粮，为万兽山押送粮草"),
    ];
    base.sects.society.envoy_targets.clear();
    for (id, duty, text) in plan {
        base.sects.society.duties.insert(id.into(), duty);
        base.sects
            .society
            .assignments
            .insert(id.into(), text.into());
    }
    // 采药者站在药田旁。
    let mut jianhe = on_map(base.clone(), "map.jianhe", [22, 28]);
    let gather = entity(&mut jianhe, "adept.jianhe").expect("采药弟子应在药田出勤");
    assert_eq!((gather.pos.x / 1000, gather.pos.y / 1000), (8, 15));
    assert!(gather.name.starts_with("采药 · 顾照川"), "{}", gather.name);
    // 出使者离开本山门，在本盟地图不出现。
    let mut tiangong = on_map(base.clone(), "map.tiangong", [22, 28]);
    assert!(entity(&mut tiangong, "adept.tiangong").is_none());
    assert!(entity(&mut tiangong, "envoy.adept.tiangong").is_none());
    assert!(entity(&mut jianhe, "envoy.adept.tiangong").is_none());
    // 守山者在山门，运粮者在仓廪。
    let mut bailu = on_map(base.clone(), "map.bailu", [22, 28]);
    let guard = entity(&mut bailu, "adept.bailu").expect("守山弟子应在山门");
    assert_eq!((guard.pos.x / 1000, guard.pos.y / 1000), (20, 28));
    assert!(guard.name.starts_with("守山 · 林双叶"), "{}", guard.name);
    let mut wanshou = on_map(base.clone(), "map.wanshou", [22, 28]);
    let haul = entity(&mut wanshou, "adept.wanshou").expect("运粮弟子应在仓廪");
    assert_eq!((haul.pos.x / 1000, haul.pos.y / 1000), (19, 22));
    assert!(haul.name.starts_with("运粮 · 陆青梧"), "{}", haul.name);
    // 无目标的旧档也只能在一座山门见到使者；明确派往任一宗时严格按目标出勤。
    for target in [None, Some("bailu"), Some("wanshou")] {
        let mut save = base.clone();
        if let Some(key) = target {
            save.sects
                .society
                .envoy_targets
                .insert("adept.tiangong".into(), format!("sect.{key}"));
        }
        let mut visits = Vec::new();
        for key in ["bailu", "wanshou"] {
            let mut game = on_map(save.clone(), &format!("map.{key}"), [22, 28]);
            if let Some(guest) = entity(&mut game, "envoy.adept.tiangong") {
                assert!(guest.name.starts_with("使者 · 秦墨白"), "{}", guest.name);
                visits.push(key);
            }
        }
        assert_eq!(visits.len(), 1);
        if let Some(key) = target {
            assert_eq!(visits, [key]);
        }
    }
    // 同一存档换成停招日之外的日期后，值守弟子在雾汀谷接引，不在本山门出勤。
    let mut open_day = base.clone();
    open_day.sects.society.day = 6;
    open_day.world_minute = 6 * 24 * 60;
    let mut jianhe_open = on_map(open_day, "map.jianhe", [22, 28]);
    assert!(entity(&mut jianhe_open, "adept.jianhe").is_none());
}

#[test]
fn midnight_refresh_keeps_visible_disciples_consistent_with_new_duties() {
    let mut g = valley(28, 8);
    rest_day(&mut g);
    rest_day(&mut g);
    let mut base = g.snapshot();
    base.player.map = "map.jianhe".into();
    base.player.pos = dhx_model::Pos::new(22 * 1000 + 500, 28 * 1000 + 500);
    base.sects.society.envoy_targets.remove("adept.jianhe");
    base.sects
        .society
        .duties
        .insert("adept.jianhe".into(), Duty::Gather);
    base.sects
        .society
        .assignments
        .insert("adept.jianhe".into(), "入山采药，为青玄剑宗补入灵草".into());
    let mut g = Game::from_save(registry(), &base).unwrap();
    assert_eq!(
        entity(&mut g, "adept.jianhe").map(|e| (e.pos.x / 1000, e.pos.y / 1000)),
        Some((8, 15))
    );
    for _ in 0..6 {
        rest_day(&mut g);
        let s = g.sect_view().society;
        let duty = s.duties["adept.jianhe"];
        let visible = g.view().entities.iter().any(|e| e.def_id == "adept.jianhe");
        if (s.day % 6 < 2) || duty == Duty::Envoy {
            assert!(!visible, "day {} duty {:?}", s.day, duty);
            continue;
        }
        let e = entity(&mut g, "adept.jianhe").expect("停招日在山门出勤");
        let expected = match duty {
            Duty::Gather => "采药",
            Duty::Train | Duty::Study | Duty::Settle => "行功",
            Duty::Guard => "守山",
            Duty::Haul => "运粮",
            Duty::Tend => "值守",
            other => panic!("unexpected duty {other:?}"),
        };
        assert!(
            e.name.starts_with(expected),
            "day {} duty {:?} name {}",
            s.day,
            duty,
            e.name
        );
    }
}

fn new_pact() -> std::collections::BTreeMap<String, u8> {
    [
        ("sect.jianhe", 0),
        ("sect.bailu", 0),
        ("sect.tiangong", 1),
        ("sect.wanshou", 1),
    ]
    .into_iter()
    .map(|(k, v)| (k.into(), v))
    .collect()
}

#[test]
fn negotiations_wait_for_peace_and_follow_bilateral_trust() {
    let game = valley(28, 8);
    let mut data = game.snapshot();
    let s = &mut data.sects.society;
    s.wars = 1;
    s.vein = Some("sect.tiangong".into());
    s.truce_days = 1;
    for (pair, score) in [
        ("sect.bailu|sect.jianhe", 90),
        ("sect.tiangong|sect.wanshou", 90),
        ("sect.jianhe|sect.tiangong", -80),
        ("sect.bailu|sect.wanshou", -80),
    ] {
        s.affinity.insert(pair.into(), score);
    }
    let mut g = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut g);
    assert_eq!(g.sect_view().society.truce_days, 0);
    assert_eq!(
        g.sect_view()
            .society
            .alliances
            .get("sect.bailu")
            .copied()
            .unwrap_or(1),
        1
    );
    let mut resumed = Game::from_save(game.registry().clone(), &g.snapshot()).unwrap();
    rest_day(&mut g);
    rest_day(&mut resumed);
    assert_eq!(g.sect_view(), resumed.sect_view());
    let s = g.sect_view().society;
    assert_eq!(s.alliances, new_pact());
    assert_eq!(s.vein.as_deref(), Some("sect.tiangong"));
    assert!(
        s.news.iter().any(|line| line.contains("盟")
            && line.contains("百草灵谷")
            && line.contains("青玄剑宗"))
    );
    assert!(!s.talks_due);
    // 无兵源时争端可以一直为零，不应把普通和平日视作停战期满。即便好感充足也不重议。
    data.sects.society.truce_days = 0;
    let mut ordinary = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut ordinary);
    assert!(ordinary.sect_view().society.alliances.is_empty());
    data.sects.society.war_days = 2;
    let mut war = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut war);
    assert_eq!(war.sect_view().society.war_days, 1);
    assert_eq!(
        war.sect_view()
            .society
            .alliances
            .get("sect.bailu")
            .copied()
            .unwrap_or(1),
        1
    );
}

#[test]
fn new_allies_share_herbs_and_the_war_follows_their_new_sides() {
    let game = valley(28, 8);
    let mut data = game.snapshot();
    data.sects.society.alliances = new_pact();
    data.sects.halls.get_mut("sect.jianhe").unwrap().herbs = 0;
    data.sects.halls.get_mut("sect.bailu").unwrap().herbs = 18;
    let mut g = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut g);
    let ledger = g.sect_view();
    assert_eq!(ledger.halls["sect.jianhe"].herbs, 6);
    assert_eq!(ledger.halls["sect.bailu"].herbs, 13);
    assert_eq!(ledger.halls["sect.tiangong"].herbs, 4);
    assert!(ledger.society.affinity["sect.bailu|sect.jianhe"] > 0);
    // 新甲盟两院协力抵御灵脉守军。按旧盟归属，天工会和剑宗联手获胜。
    for (k, n) in [
        ("sect.jianhe", 17),
        ("sect.bailu", 18),
        ("sect.tiangong", 24),
        ("sect.wanshou", 1),
    ] {
        data.sects.halls.get_mut(k).unwrap().herbs = n;
    }
    data.sects.society.war_days = 1;
    data.sects.society.vein = Some("sect.tiangong".into());
    let mut g = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut g);
    let s = g.sect_view().society;
    assert_eq!(s.vein.as_deref(), Some("sect.bailu"));
    assert_eq!(s.alliances, new_pact());
    assert_eq!(s.affinity["sect.bailu|sect.tiangong"], -10);
    // 天工转投乙盟。长老玩家只为新乙盟出力，足以补齐守矿造成的缺口。
    data.sects.member = Some("sect.tiangong".into());
    data.sects.member_rank = 3;
    let c = data.player.cultivation.as_mut().unwrap();
    c.realm = Realm::GoldenCore;
    c.stage = Stage::Early;
    let mut player = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut player);
    assert_eq!(
        player.sect_view().society.vein.as_deref(),
        Some("sect.tiangong")
    );
}

#[test]
fn malformed_pacts_affinities_and_envoy_destinations_are_rejected() {
    let game = valley(28, 8);
    let data = game.snapshot();
    let rejects = |bad| assert!(Game::from_save(game.registry().clone(), &bad).is_err());
    for (key, side) in [("sect.unknown", 0), ("sect.bailu", 1), ("sect.wanshou", 2)] {
        let mut bad = data.clone();
        bad.sects.society.alliances = new_pact();
        bad.sects.society.alliances.insert(key.into(), side);
        rejects(bad);
    }
    let mut bad = data.clone();
    bad.sects.society.talks_due = true;
    rejects(bad.clone());
    bad.sects.society.wars = 1;
    bad.sects.society.truce_days = 2;
    rejects(bad);
    let mut partial = data.clone();
    partial
        .sects
        .society
        .alliances
        .insert("sect.jianhe".into(), 0);
    rejects(partial);
    for (key, value) in [
        ("sect.bailu|sect.jianhe", 101),
        ("sect.bailu|sect.jianhe", -101),
        ("sect.jianhe|sect.bailu", 1),
        ("sect.bailu|sect.unknown", 1),
        ("sect.bailu|sect.bailu", 1),
        ("sect.bailu", 1),
    ] {
        let mut bad = data.clone();
        bad.sects.society.affinity.insert(key.into(), value);
        rejects(bad);
    }
    for (target, job) in [
        ("sect.jianhe", Duty::Envoy),
        ("sect.tiangong", Duty::Envoy),
        ("sect.unknown", Duty::Envoy),
        ("sect.bailu", Duty::Train),
    ] {
        let mut bad = data.clone();
        let s = &mut bad.sects.society;
        let id = "adept.jianhe";
        s.duties.insert(id.into(), job);
        s.assignments.insert(id.into(), "奉命办事".into());
        s.envoy_targets.insert(id.into(), target.into());
        rejects(bad);
    }
}

#[test]
fn envoy_improves_only_the_visited_relationship_and_returns_after_one_day() {
    let game = valley(28, 8);
    let mut data = game.snapshot();
    // 第三次过日轮到万兽山遣使，偏好天工。另一个潜在目标与其好感保持不变。
    data.world_minute = 2 * 24 * 60;
    let s = &mut data.sects.society;
    s.day = 2;
    s.affinity.insert("sect.tiangong|sect.wanshou".into(), 98);
    let mut g = Game::from_save(game.registry().clone(), &data).unwrap();
    rest_day(&mut g);
    let id = "adept.wanshou";
    let today = g.sect_view().society;
    assert_eq!(today.envoy_targets[id], "sect.tiangong");
    assert!(today.assignments[id].contains("天工阁"));
    assert_eq!(today.affinity["sect.tiangong|sect.wanshou"], 100);
    assert!(!today.affinity.contains_key("sect.jianhe|sect.wanshou"));
    let mut old = g.snapshot();
    old.sects.society.envoy_targets.clear();
    old.sects
        .society
        .assignments
        .insert(id.into(), "出使邻盟，携灵草修好".into());
    let mut restored = Game::from_save(game.registry().clone(), &old).unwrap();
    let migrated = restored.sect_view().society;
    assert_eq!(migrated.envoy_targets, today.envoy_targets);
    assert!(migrated.assignments[id].contains("天工阁"));
    rest_day(&mut restored);
    assert!(!restored.sect_view().society.envoy_targets.contains_key(id));
}
