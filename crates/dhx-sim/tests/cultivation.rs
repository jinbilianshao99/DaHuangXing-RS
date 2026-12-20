//! M3 cultivation integration tests: points, minor-stage auto advance, breakthrough,
//! retreat, lifespan, and save round-trip.

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::event::EventKind;
use dhx_model::realm::{Realm, Stage};
use dhx_model::save::{DAYS_PER_YEAR, ItemInstance, MINUTES_PER_DAY};
use dhx_sim::Game;

fn registry() -> Arc<ContentRegistry> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    Arc::new(ContentRegistry::load_dir(&dir).expect("content must load"))
}

fn profile() -> CharacterProfile {
    let mut attributes = Attributes::balanced();
    attributes.constitution = 60;
    CharacterProfile {
        name: "林青".to_string(),
        origin: Origin::CultivationClan,
        age: 18,
        spiritual_root: SpiritualRoot::Single {
            element: Element::Wood,
        },
        attributes,
    }
}

fn errors(game: &mut Game) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for ev in game.drain_events(512) {
        if let EventKind::Error { code, message } = ev.kind {
            out.push((code, message));
        }
    }
    out
}

/// 通过公开的存档接口把《引气诀》放进背包（等价于玩家从村长处得到秘籍），
/// 再用 LearnTechnique 命令研习。M4 起：未修习功法则无法引气入体。
fn learn_manual(game: &mut Game, manual_def: &str) {
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    let item_id = data.player.next_item_id.max(1);
    data.player.next_item_id = item_id + 1;
    data.player.inventory.push(ItemInstance {
        id: item_id,
        def_id: manual_def.to_string(),
        quantity: 1,
    });
    let tid = game
        .registry()
        .item(manual_def)
        .and_then(|d| d.teaches.clone())
        .expect("manual must teach a technique");
    let mut g2 = Game::from_save(reg, &data).expect("reload with manual");
    g2.submit(Command::LearnTechnique { item: item_id })
        .unwrap();
    g2.step();
    // 切换为刚习得的功法（学习第二门功法不会自动替换当前功法）
    g2.submit(Command::SetTechnique {
        technique: tid.clone(),
    })
    .unwrap();
    g2.step();
    let v = g2.view();
    assert!(
        v.player.cultivation.has_technique,
        "研习 {manual_def} 应成功"
    );
    assert_eq!(v.player.active_technique.as_deref(), Some(tid.as_str()));
    *game = g2;
}

fn learn_yinqi(game: &mut Game) {
    learn_manual(game, "item.manual_yinqi");
    let mut data = game.snapshot();
    for (id, quantity) in [("item.spirit_herb", 20), ("item.spirit_stone", 1)] {
        data.player.inventory.push(ItemInstance {
            id: data.player.next_item_id,
            def_id: id.into(),
            quantity,
        });
        data.player.next_item_id += 1;
    }
    *game = Game::from_save(game.registry().clone(), &data).unwrap();
    let v = game.view();
    assert_eq!(
        v.player.cultivation.technique_name.as_deref(),
        Some("引气诀")
    );
}

#[test]
fn new_game_starts_as_mortal_with_zero_points() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let v = game.view();
    let c = &v.player.cultivation;
    assert_eq!(c.realm, "mortal");
    assert_eq!(c.label, "凡人");
    assert_eq!(c.points, 0);
    assert_eq!(c.threshold, 30_000);
    assert_eq!(c.age_years, 18);
    assert_eq!(c.lifespan_years, 80);
    assert!(!c.is_full);
    assert!(!c.can_breakthrough);
    assert_eq!(v.player.spirit_stones, [0, 0, 0, 0]);
}

#[test]
fn cannot_cultivate_without_technique() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let v = game.view();
    assert!(!v.player.cultivation.has_technique, "新角色未修习功法");
    assert_eq!(
        v.player.cultivation.rate_per_second, 0,
        "未修习功法时打坐不产修为"
    );
    assert_eq!(
        v.player.cultivation.block_reason.as_deref(),
        Some("尚未修习功法，请向村长请教并在行囊中研习")
    );
    game.submit(Command::Meditate { on: true }).unwrap();
    game.advance(1800);
    let v = game.view();
    assert_eq!(
        v.player.cultivation.points, 0,
        "未修习功法打坐 30 秒修为仍为 0"
    );
    assert_eq!(v.player.cultivation.realm, "mortal");
    // 闭关也会被拒绝并给出 no_technique 错误。
    let mut g2 = Game::new(registry(), 2026, &profile()).unwrap();
    g2.submit(Command::AdvanceWorld { days: 10 }).unwrap();
    g2.step();
    let errs = errors(&mut g2);
    assert!(
        errs.iter().any(|(c, _)| c == "no_technique"),
        "expected no_technique, got {errs:?}"
    );
}

#[test]
fn only_refinement_spends_herbs_and_advances_realm() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    learn_yinqi(&mut game);
    game.submit(Command::Meditate { on: true }).unwrap();
    game.advance(2400);
    assert_eq!(game.view().player.cultivation.points, 0);
    assert_eq!(game.view().player.cultivation.herb_count, 20);
    game.submit(Command::AdvanceWorld { days: 1 }).unwrap();
    game.step();
    assert_eq!(game.view().player.cultivation.herb_count, 19);
    let v = game.view();
    let c = &v.player.cultivation;
    assert_eq!(
        c.realm, "qi_refining",
        "after one day of refinement player should advance to 炼气 (got {})",
        c.label
    );
    assert!(
        c.points > 0 || c.is_full,
        "points should carry over into next stage"
    );
    // The auto-advance event was emitted.
    let events = game.drain_events(512);
    let mut advanced = false;
    for ev in events {
        if let EventKind::RealmAdvanced { .. } = ev.kind {
            advanced = true;
        }
    }
    assert!(advanced, "RealmAdvanced event expected");
}

#[test]
fn breakthrough_requires_full_and_major_step() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    game.submit(Command::Breakthrough).unwrap();
    game.step();
    let errs = errors(&mut game);
    assert!(
        errs.iter().any(|(c, _)| c == "cultivation_not_full"),
        "expected cultivation_not_full, got {errs:?}"
    );
}

#[test]
fn retreat_advances_world_time_and_cultivation() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    learn_yinqi(&mut game);
    let wm0 = game.world_minute();
    game.submit(Command::AdvanceWorld { days: 10 }).unwrap();
    game.step();
    let v = game.view();
    // The retreat stops early at "breakthrough_ready" (a major-realm step reached its full threshold),
    // so it advances at most 10 days and at least until the first major step is reached.
    assert!(game.world_minute() > wm0);
    assert!(game.world_minute() <= wm0 + 10 * MINUTES_PER_DAY);
    assert!(v.player.cultivation.points > 0 || v.player.cultivation.realm == "qi_refining");
    assert!(v.player.cultivation.age_minutes > 0 || v.player.cultivation.age_years > 18);
}

#[test]
fn retreat_stops_when_breakthrough_ready() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    learn_yinqi(&mut game);
    // 100 days is enough to reach 炼气九层圆满 (thresholds: mortal 30k, qi 8×40k, qi9 120k = 470k points).
    game.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    game.step();
    let v = game.view();
    let c = &v.player.cultivation;
    assert_eq!(c.realm, "qi_refining");
    assert!(
        c.is_full,
        "should be full at major step, got {} {}",
        c.label, c.points
    );
    assert!(c.needs_breakthrough);
    // 引气诀只能修到炼气：冲关被功法品阶拦住
    assert!(!c.can_breakthrough);
    assert!(
        c.block_reason.as_deref().unwrap_or("").contains("引气诀"),
        "block={:?}",
        c.block_reason
    );
    assert!(
        c.breakthrough_chance_bp >= 500 && c.breakthrough_chance_bp <= 9500,
        "chance {}",
        c.breakthrough_chance_bp
    );
    // 闭关在「修为圆满可冲关」时提前结束（事件在换功法/重载前读取）
    let events = game.drain_events(512);
    let stopped = events.iter().any(|e| matches!(&e.kind, EventKind::RetreatFinished { reason, .. } if reason == "breakthrough_ready"));
    assert!(stopped, "retreat should stop early when breakthrough ready");
    // 换修《长春功》（木灵根、炼气境可修，最高筑基）后即可冲关
    learn_manual(&mut game, "item.manual_changchun");
    let v = game.view();
    let c = &v.player.cultivation;
    assert!(
        c.can_breakthrough,
        "can_breakthrough should be true (block={:?})",
        c.block_reason
    );
}

#[test]
fn breakthrough_attempt_resolves_and_advances_time() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    learn_yinqi(&mut game);
    game.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    game.step();
    learn_manual(&mut game, "item.manual_changchun");
    game.drain_events(512);
    let wm_before = game.world_minute();
    let before = game.view().player.cultivation.clone();
    assert!(before.can_breakthrough, "block={:?}", before.block_reason);
    game.submit(Command::Breakthrough).unwrap();
    game.step();
    let after = game.view().player.cultivation.clone();
    assert_eq!(
        after.realm, "foundation",
        "success should move to 筑基前期 (got {})",
        after.label
    );
    assert_eq!(after.stage_label, "前期");
    assert!(
        game.world_minute() >= wm_before + 14 * MINUTES_PER_DAY,
        "14 days should be consumed"
    );
    assert_eq!(after.lifespan_years, 250);
}

#[test]
fn save_roundtrip_preserves_cultivation() {
    let reg = registry();
    let mut game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    learn_yinqi(&mut game);
    game.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    game.step();
    learn_manual(&mut game, "item.manual_changchun");
    game.submit(Command::Breakthrough).unwrap();
    game.step();
    let hash = game.state_hash();
    let data = game.snapshot();
    assert_eq!(data.save_schema, 3);
    let mut restored = Game::from_save(reg, &data).unwrap();
    assert_eq!(restored.state_hash(), hash, "roundtrip hash must match");
    let v = restored.view();
    assert_eq!(v.player.cultivation.realm, "foundation");
    assert_eq!(v.player.cultivation.lifespan_years, 250);
    assert_eq!(
        data.player.cultivation.as_ref().unwrap().realm,
        Realm::Foundation
    );
    assert_eq!(
        data.player.cultivation.as_ref().unwrap().stage,
        Stage::Early
    );
}

#[test]
fn lifespan_death_fires_once_when_age_reaches_limit() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    learn_yinqi(&mut game);
    // 凡人寿元 80；start 18 → 62 years needed; retreat 70 years.
    game.submit(Command::AdvanceWorld {
        days: 70 * DAYS_PER_YEAR,
    })
    .unwrap();
    game.step();
    let mut died = 0;
    for ev in game.drain_events(1024) {
        if let EventKind::PlayerDied { reason } = ev.kind
            && reason == "寿元耗尽"
        {
            died += 1;
        }
    }
    let v = game.view();
    // The player may have advanced to 炼气 (lifespan 120) during the retreat, so accept either outcome:
    // if still mortal, lifespan death must have fired exactly once; if advanced, no lifespan death.
    if v.player.cultivation.realm == "mortal" {
        assert_eq!(died, 1, "lifespan death must fire exactly once");
    } else {
        assert_eq!(died, 0);
    }
}

fn valley(x: i32, y: i32) -> Game {
    let mut g = Game::new(registry(), 2026, &profile()).unwrap();
    learn_yinqi(&mut g);
    let mut data = g.snapshot();
    data.player.map = "map.wuting".into();
    data.player.pos = dhx_model::Pos::new(x * 1000 + 500, y * 1000 + 500);
    data.player.cultivation.as_mut().unwrap().realm = Realm::QiRefining;
    data.player.cultivation.as_mut().unwrap().stage = Stage::Qi { layer: 1 };
    Game::from_save(g.registry().clone(), &data).unwrap()
}
fn order(g: &mut Game, c: Command) {
    g.submit(c).unwrap();
    g.step();
}
fn sect(g: &mut Game, a: dhx_model::command::SectAction) {
    order(
        g,
        Command::Sect {
            site: "sect.jianhe".into(),
            action: a,
        },
    );
}

#[test]
fn apprenticeship_requires_presence_and_resources_and_preserves_learning() {
    use dhx_model::command::SectAction::*;
    let mut g = valley(10, 8);
    sect(&mut g, Join);
    sect(&mut g, Study);
    assert!(errors(&mut g).iter().any(|e| e.0 == "sect_denied"));
    sect(&mut g, Donate);
    assert_eq!(g.sect_view().contribution, 3);
    sect(&mut g, Study);
    let book = g
        .snapshot()
        .player
        .inventory
        .into_iter()
        .find(|i| i.def_id == "item.manual_jianhe")
        .unwrap();
    order(&mut g, Command::LearnTechnique { item: book.id });
    sect(&mut g, Leave);
    assert_eq!(g.sect_view().member, None);
    assert!(
        g.snapshot()
            .player
            .learned_techniques
            .contains(&"tech.jianhe".to_string())
    );
    let mut g = valley(20, 8);
    sect(&mut g, Join);
    assert_eq!(g.sect_view().member, None);
}

#[test]
fn gathering_cooldown_and_off_map_training_survive_reload() {
    let mut g = valley(18, 27);
    order(&mut g, Command::Interact);
    let data = g.snapshot();
    assert!(data.harvest_until.contains_key("gather.south"));
    let mut g = Game::from_save(registry(), &data).unwrap();
    order(&mut g, Command::Interact);
    assert_eq!(data.player.inventory, g.snapshot().player.inventory);
    let mut data = g.snapshot();
    data.player.map = "map.shidengdu".into();
    data.player.pos = dhx_model::Pos::new(36500, 26500);
    let mut g = Game::from_save(registry(), &data).unwrap();
    order(&mut g, Command::AdvanceWorld { days: 3 });
    assert_eq!(g.sect_view().halls["sect.jianhe"].training_days, 3);
    assert!(g.snapshot().harvest_until.is_empty());
    assert_eq!(
        Game::from_save(registry(), &g.snapshot())
            .unwrap()
            .sect_view(),
        g.sect_view()
    );
}

#[test]
fn obsolete_technique_cannot_consume_herbs_or_time() {
    let mut d = valley(28, 12).snapshot();
    d.player.cultivation.as_mut().unwrap().realm = Realm::Foundation;
    d.player.cultivation.as_mut().unwrap().stage = Stage::Early;
    let mut g = Game::from_save(registry(), &d).unwrap();
    order(&mut g, Command::AdvanceWorld { days: 3 });
    assert_eq!(g.world_minute(), d.world_minute);
    assert_eq!(g.snapshot().player.inventory, d.player.inventory);
    assert_eq!(g.view().player.cultivation.daily_gain, 0);
    assert!(errors(&mut g).iter().any(|e| e.0 == "technique_cap"));
}

#[test]
fn attack_is_persistent_and_does_not_give_an_unearned_book() {
    let mut g = valley(10, 8);
    sect(&mut g, dhx_model::command::SectAction::Attack);
    let mut g = Game::from_save(registry(), &g.snapshot()).unwrap();
    assert!(g.sect_view().halls["sect.jianhe"].hostile);
    assert!(
        g.view()
            .entities
            .iter()
            .any(|e| e.def_id == "enemy.disciple_jianhe")
    );
    assert!(
        !g.snapshot()
            .player
            .inventory
            .iter()
            .any(|i| i.def_id == "item.manual_jianhe")
    );
}

#[test]
fn real_duel_grants_one_manual_and_records_sin_only_once() {
    let mut g = valley(10, 9);
    sect(&mut g, dhx_model::command::SectAction::Attack);
    {
        let reg = g.registry().clone();
        let mut data = g.snapshot();
        data.player.attributes.constitution = 1000;
        data.player.hp = 100000;
        data.player.mp = 100000;
        g = Game::from_save(reg, &data).unwrap();
    }
    order(&mut g, Command::Aim { dx: 0, dy: -1000 });
    for _ in 0..120 {
        order(
            &mut g,
            Command::Cast {
                skill: "skill.attack.basic".into(),
            },
        );
        g.advance(30);
        if g.snapshot().dead_enemies.contains(&3101) {
            break;
        }
    }
    let d = g.snapshot();
    assert!(
        d.dead_enemies.contains(&3101),
        "hp {} map {}",
        g.player_hp(),
        g.current_map()
    );
    assert_eq!(d.player.sin, 30);
    let mut g = Game::from_save(registry(), &d).unwrap();
    assert!(
        !g.view()
            .entities
            .iter()
            .any(|e| e.def_id == "enemy.disciple_jianhe")
    );
    let books: Vec<_> = d
        .drops
        .iter()
        .filter(|i| i.item_def == "item.manual_jianhe")
        .collect();
    assert_eq!(books.len(), 1);
    order(&mut g, Command::Pickup { drop: books[0].id });
    assert!(
        g.snapshot()
            .player
            .inventory
            .iter()
            .any(|i| i.def_id == "item.manual_jianhe")
    );
    assert_eq!(g.snapshot().player.sin, 30);
}

#[test]
fn pill_and_spirit_vein_scale_with_the_active_manual() {
    let mut g = valley(28, 12);
    let mut d = g.snapshot();
    let normal = valley(28, 20).view().player.cultivation.daily_gain;
    assert_eq!(g.view().player.cultivation.daily_gain, normal * 2);
    d.player.inventory.clear();
    d.player.inventory.push(ItemInstance {
        id: d.player.next_item_id,
        def_id: "item.potion_mana".into(),
        quantity: 1,
    });
    d.player.next_item_id += 1;
    let mut g = Game::from_save(registry(), &d).unwrap();
    order(&mut g, Command::RefinePill);
    let c = g.snapshot().player.cultivation.unwrap();
    let Stage::Qi { layer } = c.stage else {
        panic!("unexpected realm")
    };
    assert_eq!(i64::from(layer - 1) * 40000 + c.points, normal * 6);
    assert!(g.snapshot().player.inventory.is_empty());
    let before = g.world_minute();
    order(&mut g, Command::RefinePill);
    assert_eq!(g.world_minute(), before);
}

#[test]
fn independent_carving_costs_stones_and_rest_only_advances_the_world() {
    use dhx_model::command::SectAction;
    let mut d = valley(28, 8).snapshot();
    d.player.inventory.clear();
    d.player.inventory.push(ItemInstance {
        id: d.player.next_item_id,
        def_id: "item.spirit_stone".into(),
        quantity: 5,
    });
    d.player.next_item_id += 1;
    let mut g = Game::from_save(registry(), &d).unwrap();
    let carve = |action| Command::Sect {
        site: "stele.wuting".into(),
        action,
    };
    order(&mut g, carve(SectAction::Inscribe));
    assert_eq!(g.snapshot().player.inventory, d.player.inventory);
    order(&mut g, carve(SectAction::TraceSword));
    assert_eq!(g.snapshot().player.inventory.len(), 1);
    assert_eq!(
        g.snapshot().player.inventory[0].def_id,
        "item.manual_jianhe"
    );
    assert_eq!(g.sect_view().member, None);
    let before = g.snapshot();
    order(&mut g, Command::RestDay);
    assert_eq!(g.world_minute(), before.world_minute + MINUTES_PER_DAY);
    assert_eq!(
        g.snapshot().player.cultivation.unwrap().points,
        before.player.cultivation.unwrap().points
    );
    assert_eq!(g.sect_view().halls["sect.bailu"].training_days, 1);
}

#[test]
fn golden_core_can_take_the_final_volume_only_once() {
    use dhx_model::command::SectAction;
    let mut d = valley(28, 8).snapshot();
    let c = d.player.cultivation.as_mut().unwrap();
    c.realm = Realm::GoldenCore;
    c.stage = Stage::Early;
    d.player.inventory.clear();
    d.player.inventory.push(ItemInstance {
        id: d.player.next_item_id,
        def_id: "item.spirit_stone".into(),
        quantity: 6,
    });
    d.player.next_item_id += 1;
    let mut g = Game::from_save(registry(), &d).unwrap();
    for _ in 0..2 {
        order(
            &mut g,
            Command::Sect {
                site: "stele.wuting".into(),
                action: SectAction::Inscribe,
            },
        );
    }
    let d = g.snapshot();
    assert_eq!(d.player.inventory.len(), 2);
    assert_eq!(d.player.inventory[0].quantity, 3);
    assert_eq!(d.player.inventory[1].def_id, "item.manual_guixu");
}

fn visible(g: &mut Game, id: &str) -> bool {
    g.view().entities.iter().any(|e| e.def_id == id)
}

#[test]
fn recruitment_closes_in_place_and_reopens_after_reload() {
    use dhx_model::command::SectAction::Join;
    let mut g = valley(10, 8);
    assert!(visible(&mut g, "sect.jianhe"));
    order(&mut g, Command::RestDay);
    assert!(visible(&mut g, "sect.jianhe"));
    order(&mut g, Command::RestDay);
    assert!(!visible(&mut g, "sect.jianhe"));
    sect(&mut g, Join);
    assert!(g.sect_view().member.is_none());
    let mut g = Game::from_save(registry(), &g.snapshot()).unwrap();
    for _ in 0..4 {
        assert!(!visible(&mut g, "sect.jianhe"));
        order(&mut g, Command::RestDay);
    }
    assert!(visible(&mut g, "sect.jianhe"));
    sect(&mut g, Join);
    assert_eq!(g.sect_view().member.as_deref(), Some("sect.jianhe"));
}

#[test]
fn mountain_round_trips_and_duty_changes() {
    for (x, key) in [
        (8, "jianhe"),
        (20, "tiangong"),
        (36, "bailu"),
        (48, "wanshou"),
    ] {
        let mut g = valley(x, 8);
        order(&mut g, Command::Interact);
        assert_eq!(g.current_map(), format!("map.{key}"));
        let id = format!("adept.{key}");
        assert!(!visible(&mut g, &id));
        for _ in 0..2 {
            order(&mut g, Command::RestDay);
        }
        assert!(visible(&mut g, &id));
        let mut g = Game::from_save(registry(), &g.snapshot()).unwrap();
        assert!(visible(&mut g, &id));
        order(&mut g, Command::Interact);
        assert_eq!(g.current_map(), "map.wuting");
        order(&mut g, Command::Interact);
        assert_eq!(g.current_map(), format!("map.{key}"), "闭门期间仍能进山");
    }
}

#[test]
fn unattended_villagers_and_wars_survive_save_and_progress() {
    let mut save = Game::new(registry(), 2026, &profile()).unwrap().snapshot();
    save.sects
        .society
        .people
        .get_mut("npc.cen_po")
        .unwrap()
        .age_days = 80 * u64::from(DAYS_PER_YEAR) - 3;
    let mut g = Game::from_save(registry(), &save).unwrap();
    assert!(visible(&mut g, "npc.cen_po"));
    for _ in 0..3 {
        order(&mut g, Command::RestDay);
    }
    assert!(!visible(&mut g, "npc.cen_po"));
    let frozen = g.snapshot().village.unwrap().people["npc.cen_po"].clone();
    assert!(frozen.deceased);
    for _ in 0..12 {
        if g.sect_view().society.war_days > 0 {
            break;
        }
        order(&mut g, Command::RestDay);
    }
    assert!(g.sect_view().society.war_days > 0);
    let mut resumed = Game::from_save(registry(), &g.snapshot()).unwrap();
    for _ in 0..400 {
        order(&mut g, Command::RestDay);
        order(&mut resumed, Command::RestDay);
    }
    assert_eq!(g.sect_view(), resumed.sect_view());
    assert_eq!(g.snapshot().village.unwrap().people["npc.cen_po"], frozen);
    let s = g.sect_view().society;
    assert!(s.wars > 2 && s.vein.is_some() && s.news.len() <= 24);
    assert!(s.people.iter().any(|(id, p)| id.starts_with("npc.")
        && p.realm.index() >= Realm::Foundation.index()
        && p.sect.is_some()
        && matches!(p.manual.as_deref(), Some("tech.jianhe" | "tech.bailu"))));
    let mut bad = g.snapshot();
    bad.sects.society.war_days = 4;
    assert!(Game::from_save(registry(), &bad).is_err());
}

#[test]
fn old_save_initializes_roster_at_current_day() {
    let mut data = valley(8, 7).snapshot();
    data.world_minute += MINUTES_PER_DAY * 5;
    data.game_version = "0.9.0".into();
    data.content_digest = registry().digest.clone();
    data.sects.society = Default::default();
    let mut g = Game::from_save(registry(), &data).unwrap();
    assert_eq!(g.sect_view().society.day, 5);
    assert!(!visible(&mut g, "sect.jianhe"));
}

#[test]
fn midnight_without_input_advances_society_once() {
    let mut data = valley(8, 7).snapshot();
    data.world_minute = MINUTES_PER_DAY - 1;
    let mut idle = Game::from_save(registry(), &data).unwrap();
    idle.advance(60);
    let society = idle.sect_view().society;
    assert_eq!(society.day, 1);
    assert!(
        society
            .people
            .iter()
            .any(|(k, p)| k.starts_with("npc.") && p.manual.as_deref() == Some("tech.yinqi"))
    );
    idle.advance(60);
    assert_eq!(idle.sect_view().society, society);
}

#[test]
fn closed_archive_allows_donation_but_no_recruitment() {
    use dhx_model::command::SectAction::*;
    let mut g = valley(10, 8);
    sect(&mut g, Join);
    for _ in 0..2 {
        order(&mut g, Command::RestDay);
    }
    let mut data = g.snapshot();
    data.player.map = "map.jianhe".into();
    data.player.pos = dhx_model::Pos::new(22500, 6500);
    let mut g = Game::from_save(registry(), &data).unwrap();
    sect(&mut g, Donate);
    assert_eq!(g.sect_view().contribution, 3);
    sect(&mut g, Study);
    assert!(
        g.snapshot()
            .player
            .inventory
            .iter()
            .any(|item| item.def_id == "item.manual_jianhe")
    );
    sect(&mut g, Leave);
    sect(&mut g, Join);
    assert!(g.sect_view().member.is_none());
}
