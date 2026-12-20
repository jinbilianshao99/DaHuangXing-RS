//! v0.7.0 功法熟练度：五档成长、打坐/实战积累、被动缩放、耗蓝减免、封顶与存读档。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::event::{DomainEvent, EventKind};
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

fn new_game() -> Game {
    Game::new(registry(), 2026, &profile()).unwrap()
}

fn arrange(game: &mut Game, learned: &[&str], active: Option<&str>, points: &[(&str, u64)]) {
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.learned_techniques = learned.iter().map(|s| (*s).to_string()).collect();
    data.player.active_technique = active.map(str::to_string);
    data.player.technique_proficiency = points
        .iter()
        .map(|(id, p)| ((*id).to_string(), *p))
        .collect::<BTreeMap<_, _>>();
    *game = Game::from_save(reg, &data).expect("arranged save accepted");
}

fn tech(game: &mut Game, id: &str) -> dhx_model::view::TechniqueView {
    game.view()
        .player
        .techniques
        .into_iter()
        .find(|t| t.id == id)
        .expect("technique view")
}

fn skill_cost(game: &mut Game, id: &str) -> i32 {
    game.view()
        .skills
        .iter()
        .find(|s| s.id == id)
        .expect("skill view")
        .mana_cost
}

fn rank_ups(events: &[DomainEvent]) -> Vec<(String, u8, String)> {
    events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::TechniqueMasteryUp {
                technique,
                rank,
                label,
                ..
            } => Some((technique.clone(), *rank, label.clone())),
            _ => None,
        })
        .collect()
}

#[test]
fn fresh_character_starts_at_entry_rank_with_base_passive_and_cost() {
    let mut game = new_game();
    let v = game.view();
    assert_eq!(v.player.techniques.len(), 7);
    for t in &v.player.techniques {
        assert_eq!(t.proficiency, 0);
        assert_eq!(t.mastery_rank, 0);
        assert_eq!(t.mastery_label, "入门");
        assert_eq!(t.mastery_next_threshold, Some(60));
        assert_eq!(t.mastery_progress_bp, 0);
        assert_eq!(t.mastery_bonus_bp, 10_000);
        assert_eq!(t.mastery_cost_discount, 0);
        assert!(!t.learned);
    }
    assert_eq!(tech(&mut game, "tech.yinqi").combat_summary, "灵力上限+20");
    assert_eq!(skill_cost(&mut game, "skill.sword.qingyuan"), 12);
    assert_eq!(skill_cost(&mut game, "skill.fire.fireball"), 18);
    assert_eq!(game.view().player.max_mp, 156);
}

#[test]
fn meditation_and_matching_cast_build_mastery_and_unlock_discount_and_scaling() {
    let mut game = new_game();
    arrange(&mut game, &["tech.yinqi"], Some("tech.yinqi"), &[]);
    assert_eq!(game.view().player.max_mp, 176);
    game.submit(Command::Meditate { on: true }).unwrap();
    game.advance(3601);
    let ev = game.drain_events(8192);
    let ups = rank_ups(&ev);
    assert_eq!(ups.len(), 1, "exactly one rank-up from 入门 to 小成");
    assert_eq!(ups[0], ("tech.yinqi".to_string(), 1, "小成".to_string()));
    let t = tech(&mut game, "tech.yinqi");
    assert_eq!(t.proficiency, 60);
    assert_eq!(t.mastery_rank, 1);
    assert_eq!(t.mastery_next_threshold, Some(180));
    assert_eq!(t.mastery_bonus_bp, 11_000);
    assert_eq!(t.mastery_cost_discount, 1);
    assert_eq!(t.combat_summary, "灵力上限+22");
    assert_eq!(game.view().player.max_mp, 178, "20→22 at 110% passive");
    assert_eq!(skill_cost(&mut game, "skill.sword.qingyuan"), 11);
    assert_eq!(skill_cost(&mut game, "skill.fire.fireball"), 17);
    assert_eq!(skill_cost(&mut game, "skill.attack.basic"), 0);

    let mp_before = game.view().player.mp;
    assert!(mp_before >= 11);
    game.submit(Command::Cast {
        skill: "skill.sword.qingyuan".to_string(),
    })
    .unwrap();
    game.step();
    assert_eq!(
        game.view().player.mp,
        mp_before - 11,
        "authoritative deduction uses discounted cost"
    );
    game.advance(30);
    let t = tech(&mut game, "tech.yinqi");
    assert_eq!(t.proficiency, 62, "resolved matching cast grants +2");
    assert_eq!(t.mastery_rank, 1);
    assert_eq!(skill_cost(&mut game, "skill.fire.fireball"), 17);
}

#[test]
fn great_achievement_scales_passive_healing_and_matching_cost_only() {
    let rank0 = {
        let mut g = new_game();
        arrange(&mut g, &["tech.changchun"], Some("tech.changchun"), &[]);
        g.view().player
    };
    let mut game = new_game();
    arrange(
        &mut game,
        &["tech.changchun"],
        Some("tech.changchun"),
        &[("tech.changchun", 180)],
    );
    let t = tech(&mut game, "tech.changchun");
    assert_eq!(t.mastery_rank, 2);
    assert_eq!(t.mastery_label, "大成");
    assert_eq!(t.mastery_next_threshold, Some(420));
    assert_eq!(t.mastery_bonus_bp, 12_000);
    assert_eq!(t.mastery_cost_discount, 2);
    assert_eq!(
        t.combat_summary,
        "气血上限+48 · 木系直接伤害+12% · 回春治疗+36%"
    );
    assert_eq!(game.view().player.max_hp, rank0.max_hp + 8, "40→48 at 120%");
    assert_eq!(skill_cost(&mut game, "skill.sword.qingyuan"), 10);
    assert_eq!(skill_cost(&mut game, "skill.wood.rejuvenation"), 20);
    assert_eq!(
        skill_cost(&mut game, "skill.fire.fireball"),
        18,
        "fire not matched"
    );
    assert_eq!(skill_cost(&mut game, "skill.support.spirit_shield"), 15);
    assert_eq!(skill_cost(&mut game, "skill.metal.gengjin"), 16);
    assert_eq!(skill_cost(&mut game, "skill.movement.dun"), 10);

    // 实战：同一起点 hp100/mp20，仅主修熟练度不同，大成治疗量高于入门且实际耗蓝为20。
    let heal_at = |points: u64| -> i32 {
        let mut g = new_game();
        arrange(
            &mut g,
            &["tech.changchun"],
            Some("tech.changchun"),
            &[("tech.changchun", points)],
        );
        let reg = g.registry().clone();
        let mut data = g.snapshot();
        data.player.hp = 100;
        data.player.mp = 30;
        g = Game::from_save(reg, &data).unwrap();
        g.drain_events(4096);
        let expected_cost = skill_cost(&mut g, "skill.wood.rejuvenation");
        assert_eq!(expected_cost, if points == 0 { 22 } else { 20 });
        g.submit(Command::Cast {
            skill: "skill.wood.rejuvenation".to_string(),
        })
        .unwrap();
        g.step();
        assert_eq!(
            g.view().player.mp,
            30 - expected_cost,
            "authoritative deduction uses discounted cost"
        );
        g.advance(30);
        g.drain_events(4096)
            .iter()
            .find_map(|e| match e.kind {
                EventKind::Heal { target: 1, amount } => Some(amount),
                _ => None,
            })
            .expect("heal event")
    };
    let base = heal_at(0);
    let master = heal_at(180);
    assert!(base > 0);
    assert_eq!(
        master,
        base + 8,
        "rank2 raises heal bonus +30%→+36%: {base}→{master}"
    );
}

#[test]
fn only_matching_element_casts_grant_mastery() {
    let mut fire_game = new_game();
    arrange(
        &mut fire_game,
        &["tech.changchun"],
        Some("tech.changchun"),
        &[],
    );
    fire_game
        .submit(Command::Cast {
            skill: "skill.fire.fireball".to_string(),
        })
        .unwrap();
    fire_game.step();
    fire_game.advance(40);
    let t = tech(&mut fire_game, "tech.changchun");
    assert_eq!(
        t.proficiency, 0,
        "wood technique does not grow from fire spell"
    );

    let mut wood_game = new_game();
    arrange(
        &mut wood_game,
        &["tech.changchun"],
        Some("tech.changchun"),
        &[],
    );
    wood_game
        .submit(Command::Cast {
            skill: "skill.sword.qingyuan".to_string(),
        })
        .unwrap();
    wood_game.step();
    wood_game.advance(30);
    let t = tech(&mut wood_game, "tech.changchun");
    assert_eq!(t.proficiency, 2, "matching wood spell grants cast_gain");
    assert_eq!(t.mastery_rank, 0);
    // 未习得/非主修的功法不获得熟练点。
    let other = tech(&mut wood_game, "tech.yinqi");
    assert_eq!(other.proficiency, 0);
}

#[test]
fn mastery_caps_at_perfection_switching_keeps_each_and_reload_persists() {
    let mut game = new_game();
    arrange(
        &mut game,
        &["tech.yinqi", "tech.changchun"],
        Some("tech.yinqi"),
        &[
            ("tech.yinqi", 839),
            ("tech.changchun", 59),
            ("tech.ghost", 500),
        ],
    );
    let saved = game.snapshot();
    assert!(
        !saved
            .player
            .technique_proficiency
            .contains_key("tech.ghost")
    );
    assert_eq!(saved.player.technique_proficiency["tech.changchun"], 59);

    game.submit(Command::Meditate { on: true }).unwrap();
    game.advance(61);
    let ev = game.drain_events(8192);
    assert_eq!(
        rank_ups(&ev),
        vec![("tech.yinqi".to_string(), 4, "化境".to_string())]
    );
    let y = tech(&mut game, "tech.yinqi");
    assert_eq!(y.proficiency, 840);
    assert_eq!(y.mastery_rank, 4);
    assert_eq!(y.mastery_next_threshold, None);
    assert_eq!(y.mastery_progress_bp, 10_000);
    assert_eq!(y.mastery_bonus_bp, 15_000);
    assert_eq!(y.mastery_cost_discount, 4);
    assert_eq!(y.combat_summary, "灵力上限+30");
    assert_eq!(game.view().player.max_mp, 186);
    assert_eq!(skill_cost(&mut game, "skill.fire.fireball"), 14);
    assert_eq!(skill_cost(&mut game, "skill.movement.dun"), 6);

    // 到顶后继续打坐不再增长、不再重复发档位事件。
    game.advance(60);
    let ev = game.drain_events(8192);
    assert!(rank_ups(&ev).is_empty());
    assert_eq!(tech(&mut game, "tech.yinqi").proficiency, 840);

    // 切换长春功：引气诀熟练保留，新主修从自己的59点继续，并在下一次满秒升小成。
    game.submit(Command::SetTechnique {
        technique: "tech.changchun".to_string(),
    })
    .unwrap();
    game.step();
    assert_eq!(tech(&mut game, "tech.yinqi").proficiency, 840);
    assert_eq!(tech(&mut game, "tech.changchun").mastery_rank, 0);
    assert_eq!(game.view().player.max_hp, 340, "base300 + 长春功入门40");
    assert_eq!(game.view().player.max_mp, 156);
    game.advance(60);
    let ev = game.drain_events(8192);
    assert_eq!(
        rank_ups(&ev),
        vec![("tech.changchun".to_string(), 1, "小成".to_string())]
    );
    let c = tech(&mut game, "tech.changchun");
    assert_eq!(c.proficiency, 60);
    assert_eq!(c.mastery_rank, 1);
    assert_eq!(
        c.combat_summary,
        "气血上限+44 · 木系直接伤害+11% · 回春治疗+33%"
    );
    assert_eq!(game.view().player.max_hp, 344, "base300 + 入门40×110%=44");
    assert_eq!(tech(&mut game, "tech.yinqi").proficiency, 840);

    let reg = game.registry().clone();
    let saved = game.snapshot();
    let mut reloaded = Game::from_save(reg.clone(), &saved).unwrap();
    assert_eq!(tech(&mut reloaded, "tech.changchun").proficiency, 60);
    assert_eq!(tech(&mut reloaded, "tech.yinqi").proficiency, 840);
    assert_eq!(reloaded.view().player.max_hp, 344);
    assert_eq!(reloaded.view().player.max_mp, 156);

    // 旧版 JSON 无 technique_proficiency 字段时按空表读取。
    let mut value = serde_json::to_value(&saved).unwrap();
    value["player"]
        .as_object_mut()
        .unwrap()
        .remove("technique_proficiency");
    let legacy: dhx_model::save::SaveData = serde_json::from_value(value).unwrap();
    assert!(legacy.player.technique_proficiency.is_empty());
    assert!(Game::from_save(reg, &legacy).is_ok());
}
