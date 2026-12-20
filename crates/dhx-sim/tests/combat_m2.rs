//! M2 战斗扩展集成测试：直线剑气贯穿、回春、寒滞减速、五行灵印与相生/相克连携。
//! 全部通过公开命令/视图/存档 DTO 驱动，不直接改写 ECS 内部状态。

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::element::Element;
use dhx_model::event::{DomainEvent, EventKind};
use dhx_model::geometry::Pos;
use dhx_sim::Game;

const QINGYUAN: &str = "skill.sword.qingyuan";
const FIREBALL: &str = "skill.fire.fireball";
const GENGJIN: &str = "skill.metal.gengjin";
const XUANBING: &str = "skill.water.xuanbing";
const REJUVENATION: &str = "skill.wood.rejuvenation";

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

fn tile_center(tile: [i32; 2]) -> Pos {
    Pos::new(tile[0] * 1000 + 500, tile[1] * 1000 + 500)
}

/// 借助公开存档 DTO 把角色放到黑风林指定格；等价于玩家从入口走到该处后的合法局面。
fn forest_at(tile: [i32; 2]) -> Game {
    let reg = registry();
    let game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    let mut data = game.snapshot();
    data.player.map = "map.heifenglin".to_string();
    data.player.pos = tile_center(tile);
    Game::from_save(reg, &data).unwrap()
}

fn cast(game: &mut Game, skill: &str) {
    game.submit(Command::Cast {
        skill: skill.to_string(),
    })
    .unwrap();
}

fn aim(game: &mut Game, dx: i32, dy: i32) {
    game.submit(Command::Aim { dx, dy }).unwrap();
}

fn has_mark(game: &mut Game, entity_id: u64, element: &str) -> bool {
    game.view()
        .entities
        .iter()
        .any(|e| e.id == entity_id && e.mark.as_ref().is_some_and(|m| m.element == element))
}

fn enemy_state(game: &mut Game, entity_id: u64) -> String {
    game.view()
        .entities
        .iter()
        .find(|e| e.id == entity_id)
        .map(|e| e.state.clone())
        .unwrap_or_default()
}

fn error_codes(game: &mut Game) -> Vec<String> {
    game.drain_events(4096)
        .into_iter()
        .filter_map(|e| match e.kind {
            EventKind::Error { code, .. } => Some(code),
            _ => None,
        })
        .collect()
}

#[test]
fn gengjin_beam_pierces_multiple_enemies_and_marks_them() {
    let mut game = forest_at([34, 30]);
    aim(&mut game, 1000, 0);
    cast(&mut game, GENGJIN);
    game.advance(20);
    let events: Vec<DomainEvent> = game.drain_events(4096);
    let beam = events.iter().find_map(|e| match &e.kind {
        EventKind::BeamFired {
            from,
            to,
            element,
            width,
            ..
        } => Some((*from, *to, element.clone(), *width)),
        _ => None,
    });
    let (from, to, element, width) = beam.expect("庚金剑气应发出 BeamFired 事件");
    assert_eq!(element.as_deref(), Some("metal"));
    assert_eq!(width, 420);
    assert!(
        to.x > from.x + 4000,
        "剑气应向东延伸数格: {from:?} -> {to:?}"
    );
    let hit_ids: Vec<u64> = events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Damage {
                target, element, ..
            } if element.as_deref() == Some("metal") => Some(*target),
            _ => None,
        })
        .collect();
    assert!(
        hit_ids.contains(&1006) && hit_ids.contains(&1007),
        "一道剑气应同时贯穿影魅(1006)与黑风狼(1007)，实际命中 {hit_ids:?}"
    );
    let view = game.view();
    for id in [1006, 1007] {
        let ent = view.entities.iter().find(|e| e.id == id).unwrap();
        assert!(ent.hp > 0, "测试前提：两只敌人均应存活以携带灵印 (id={id})");
        assert_eq!(
            ent.mark.as_ref().map(|m| m.element.as_str()),
            Some("metal"),
            "剑气命中后应留下金灵印 (id={id})"
        );
    }
}

#[test]
fn wood_then_fire_triggers_resonance_bonus_and_mana_refund() {
    let mut game = forest_at([72, 31]);
    aim(&mut game, 1000, 0);
    cast(&mut game, QINGYUAN);
    let mut marked = false;
    for _ in 0..160 {
        game.step();
        if has_mark(&mut game, 2001, "wood") {
            marked = true;
            break;
        }
    }
    assert!(marked, "青元剑气命中狼王后应留下木灵印");
    let mp_before = game.view().player.mp;
    cast(&mut game, FIREBALL);
    let mut reacted = false;
    for _ in 0..140 {
        game.step();
        if game.view().player.mp != mp_before - 18 {
            reacted = true;
            break;
        }
    }
    assert!(reacted, "火球命中后应返还灵力（至少 1 点）");
    game.advance(20);
    let events = game.drain_events(4096);
    let reaction = events.iter().find_map(|e| match &e.kind {
        EventKind::ElementReaction {
            target,
            previous,
            incoming,
            reaction,
            bonus_damage,
            mana_restored,
            interrupted,
        } => Some((
            *target,
            previous.clone(),
            incoming.clone(),
            reaction.clone(),
            *bonus_damage,
            *mana_restored,
            *interrupted,
        )),
        _ => None,
    });
    let (target, previous, incoming, reaction, bonus, mana, interrupted) =
        reaction.expect("木印遇火应触发 ElementReaction");
    assert_eq!(target, 2001);
    assert_eq!(previous, "wood");
    assert_eq!(incoming, "fire");
    assert_eq!(reaction, "resonance");
    assert!(bonus > 0, "相生共鸣应提供额外伤害，实际 {bonus}");
    assert!(mana > 0, "相生共鸣应返还灵力，实际 {mana}");
    assert!(!interrupted, "相生共鸣不产生打断");
    let view = game.view();
    assert_eq!(
        view.player.mp,
        mp_before - 18 + mana,
        "灵力应为施放消耗后加返还"
    );
    let boss = view.entities.iter().find(|e| e.id == 2001).unwrap();
    assert!(boss.mark.is_none(), "连携后旧灵印应被消耗");
}

#[test]
fn metal_overcomes_wood_mark_and_interrupts_non_boss_windup() {
    let mut game = forest_at([8, 30]);
    aim(&mut game, 1000, 0);
    cast(&mut game, QINGYUAN);
    let mut marked = false;
    for _ in 0..140 {
        game.step();
        if has_mark(&mut game, 1001, "wood") {
            marked = true;
            break;
        }
    }
    assert!(marked, "青元剑气应先给黑风狼留下木灵印");
    let mut winding = false;
    for _ in 0..240 {
        if enemy_state(&mut game, 1001) == "windup" {
            winding = true;
            break;
        }
        game.step();
    }
    assert!(winding, "黑风狼应进入攻击前摇");
    cast(&mut game, GENGJIN);
    game.advance(16);
    let events = game.drain_events(4096);
    let reaction = events.iter().find_map(|e| match &e.kind {
        EventKind::ElementReaction {
            target,
            previous,
            incoming,
            reaction,
            interrupted,
            ..
        } if *target == 1001 => Some((
            previous.clone(),
            incoming.clone(),
            reaction.clone(),
            *interrupted,
        )),
        _ => None,
    });
    assert_eq!(
        reaction,
        Some((
            "wood".to_string(),
            "metal".to_string(),
            "overcome".to_string(),
            true
        )),
        "金克木应破招并打断非首领前摇"
    );
    assert_eq!(
        enemy_state(&mut game, 1001),
        "recover",
        "被打断的敌人应进入失衡恢复"
    );
    let damage_to_player = events
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Damage { target: 1, .. }))
        .count();
    assert_eq!(damage_to_player, 0, "打断后本次前摇不应再命中玩家");
}

#[test]
fn overcome_does_not_stagger_a_boss_but_still_deals_bonus_damage() {
    let mut game = forest_at([72, 31]);
    aim(&mut game, 1000, 0);
    cast(&mut game, QINGYUAN);
    let mut marked = false;
    for _ in 0..180 {
        game.step();
        if has_mark(&mut game, 2001, "wood") {
            marked = true;
            break;
        }
    }
    assert!(marked);
    let mut winding = false;
    for _ in 0..360 {
        if enemy_state(&mut game, 2001) == "windup" {
            winding = true;
            break;
        }
        game.step();
    }
    assert!(winding, "狼王应进入前摇");
    cast(&mut game, GENGJIN);
    game.advance(16);
    let events = game.drain_events(4096);
    let found = events.iter().find_map(|e| match &e.kind {
        EventKind::ElementReaction {
            target,
            reaction,
            bonus_damage,
            interrupted,
            ..
        } if *target == 2001 => Some((reaction.clone(), *bonus_damage, *interrupted)),
        _ => None,
    });
    let (reaction, bonus, interrupted) = found.expect("金克木应对狼王触发相克");
    assert_eq!(reaction, "overcome");
    assert!(bonus > 0, "对首领仍应结算破招增伤");
    assert!(!interrupted, "首领免疫失衡打断");
}

#[test]
fn xuanbing_applies_chill_and_slows_enemy_chase() {
    let mut game = forest_at([7, 30]);
    aim(&mut game, 1000, 0);
    cast(&mut game, XUANBING);
    let mut chilled = false;
    for _ in 0..200 {
        game.step();
        let has_chill = game
            .view()
            .entities
            .iter()
            .any(|e| e.id == 1001 && e.statuses.iter().any(|s| s.kind == "chill"));
        if has_chill {
            chilled = true;
            break;
        }
    }
    assert!(chilled, "玄水寒潮命中后应施加寒滞");
    assert!(has_mark(&mut game, 1001, "water"), "寒潮命中应留下水灵印");
    let before = game
        .view()
        .entities
        .iter()
        .find(|e| e.id == 1001)
        .unwrap()
        .pos;
    game.advance(20);
    let view = game.view();
    let wolf = view.entities.iter().find(|e| e.id == 1001).unwrap();
    let moved = before.dist(wolf.pos);
    assert_eq!(wolf.state, "chase", "减速期间狼仍在追击");
    assert!(
        (400..=560).contains(&moved),
        "寒滞下 20 tick 追击位移应约为 27×20=540（未减速为 840），实际 {moved}"
    );
}

#[test]
fn rejuvenation_cleanses_poison_even_at_full_health() {
    let mut game = forest_at([24, 26]);
    let mut poisoned = false;
    for _ in 0..900 {
        game.step();
        if game
            .view()
            .player
            .statuses
            .iter()
            .any(|s| s.kind == "poison")
        {
            poisoned = true;
            break;
        }
    }
    assert!(poisoned, "毒藤妖的毒雾应使玩家中毒（用于验证祛毒）");
    let mp_before = game.view().player.mp;
    cast(&mut game, REJUVENATION);
    game.advance(12);
    let view = game.view();
    assert!(
        !view.player.statuses.iter().any(|s| s.kind == "poison"),
        "回春诀应驱散中毒，剩余 {:?}",
        view.player.statuses
    );
    assert_eq!(view.player.mp, mp_before - 22, "回春诀消耗 22 灵力");
    assert!(view.player.hp > 0);
}

#[test]
fn rejuvenation_heals_wood_affinity_amount_and_refuses_full_health() {
    let reg = registry();
    let base = Game::new(reg.clone(), 2026, &profile()).unwrap();
    let mut full = Game::from_save(reg.clone(), &base.snapshot()).unwrap();
    let mp_full = full.view().player.mp;
    cast(&mut full, REJUVENATION);
    full.advance(3);
    assert!(
        error_codes(&mut full).iter().any(|c| c == "full_health"),
        "满血且无异常时回春应被拒绝"
    );
    assert_eq!(full.view().player.mp, mp_full, "被拒绝不应扣除灵力");

    let mut data = base.snapshot();
    data.player.hp = 100;
    let mut wounded = Game::from_save(reg, &data).unwrap();
    cast(&mut wounded, REJUVENATION);
    wounded.advance(14);
    let view = wounded.view();
    // 45 + 神识53×1.2 = 108；木灵根亲和 ×1.1 → 119。
    assert_eq!(view.player.hp, 100 + 119, "回春量应含神识与木灵根亲和");
    let events = wounded.drain_events(4096);
    assert!(
        events.iter().any(|e| matches!(
            &e.kind,
            EventKind::Heal {
                target: 1,
                amount: 119
            }
        )),
        "应发出实际治疗量的 Heal 事件"
    );
}
