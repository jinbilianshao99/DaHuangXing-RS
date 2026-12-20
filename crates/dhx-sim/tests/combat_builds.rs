//! v0.5.0 战斗构筑与五行异兽集成测试：
//! 主修功法的战斗被动、切换重算、存档恢复，以及赤焰妖狐/玄铁残傀的实战可击败性。

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::event::{DomainEvent, EventKind};
use dhx_model::geometry::Pos;
use dhx_model::save::ItemInstance;
use dhx_sim::Game;
use dhx_sim::rules::scale_bp;

fn registry() -> Arc<ContentRegistry> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    Arc::new(ContentRegistry::load_dir(&dir).expect("content must load"))
}

fn profile(root: Element) -> CharacterProfile {
    let mut attributes = Attributes::balanced();
    attributes.constitution = 60;
    CharacterProfile {
        name: "林青".to_string(),
        origin: Origin::CultivationClan,
        age: 18,
        spiritual_root: SpiritualRoot::Single { element: root },
        attributes,
    }
}

fn new_game(root: Element) -> Game {
    Game::new(registry(), 2026, &profile(root)).unwrap()
}

fn tile_center(tile: [i32; 2]) -> Pos {
    Pos::new(tile[0] * 1000 + 500, tile[1] * 1000 + 500)
}

fn add_item(game: &mut Game, def_id: &str) -> u64 {
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    let id = data.player.next_item_id.max(1);
    data.player.next_item_id = id + 1;
    data.player.inventory.push(ItemInstance {
        id,
        def_id: def_id.to_string(),
        quantity: 1,
    });
    *game = Game::from_save(reg, &data).expect("reload with granted item");
    id
}

fn learn(game: &mut Game, manual_def: &str) {
    let item = add_item(game, manual_def);
    game.submit(Command::LearnTechnique { item }).unwrap();
    game.step();
}

fn switch(game: &mut Game, technique: &str) {
    game.submit(Command::SetTechnique {
        technique: technique.to_string(),
    })
    .unwrap();
    game.step();
}

/// 研习引气诀再消耗一株灵草行功，进入炼气后才能研习高阶功法。
fn enter_qi(game: &mut Game) {
    learn(game, "item.manual_yinqi");
    assert_eq!(
        game.view().player.active_technique.as_deref(),
        Some("tech.yinqi")
    );
    add_item(game, "item.spirit_herb");
    game.submit(Command::AdvanceWorld { days: 1 }).unwrap();
    game.step();
    assert_eq!(game.view().player.realm, "qi_refining");
}

fn moved_to_forest(game: &mut Game, tile: [i32; 2]) {
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.map = "map.heifenglin".to_string();
    data.player.pos = tile_center(tile);
    *game = Game::from_save(reg, &data).unwrap();
}

fn aim_east(game: &mut Game) {
    game.submit(Command::Aim { dx: 1000, dy: 0 }).unwrap();
}

fn cast(game: &mut Game, skill: &str) {
    game.submit(Command::Cast {
        skill: skill.to_string(),
    })
    .unwrap();
}

fn first_damage(events: &[DomainEvent], target: u64, element: &str) -> i32 {
    events
        .iter()
        .find_map(|e| match &e.kind {
            EventKind::Damage {
                target: t,
                amount,
                element: Some(el),
                ..
            } if *t == target && el == element => Some(*amount),
            _ => None,
        })
        .unwrap_or_else(|| panic!("expected {element} damage to target {target}"))
}

#[test]
fn yinqi_passive_raises_mana_pool_and_tampered_active_is_ignored() {
    let mut game = new_game(Element::Wood);
    let before = game.view().player;
    assert_eq!((before.max_hp, before.max_mp), (340, 156));
    assert_eq!((before.attack, before.defense), (20, 10));

    learn(&mut game, "item.manual_yinqi");
    let view = game.view();
    assert_eq!(view.player.active_technique.as_deref(), Some("tech.yinqi"));
    assert_eq!(view.player.max_mp, 176, "引气诀主修灵力上限 +20");
    assert_eq!(view.player.mp, 156, "上限提升不回填当前灵力");
    let yinqi = view
        .player
        .techniques
        .iter()
        .find(|t| t.id == "tech.yinqi")
        .unwrap();
    assert_eq!(yinqi.combat_summary, "灵力上限+20");
    assert!(yinqi.active);

    // 存档篡改：active 指向未习得功法时不得获得任何战斗被动。
    let reg = game.registry().clone();
    let mut forged = game.snapshot();
    forged.player.active_technique = Some("tech.fentian".to_string());
    forged.player.learned_techniques.clear();
    let mut hacked = Game::from_save(reg, &forged).unwrap();
    let hv = hacked.view();
    assert_eq!((hv.player.max_mp, hv.player.attack), (156, 20));
}

#[test]
fn changchun_passive_boosts_hp_healing_and_wood_damage() {
    let mut game = new_game(Element::Wood);
    enter_qi(&mut game);
    learn(&mut game, "item.manual_changchun");
    switch(&mut game, "tech.changchun");
    let view = game.view();
    assert_eq!(
        view.player.active_technique.as_deref(),
        Some("tech.changchun")
    );
    assert_eq!(view.player.max_hp, 380, "长春功气血上限 +40");
    assert_eq!(view.player.max_mp, 156, "换下引气诀后失去其 +20 灵力上限");
    let tech = view
        .player
        .techniques
        .iter()
        .find(|t| t.id == "tech.changchun")
        .unwrap();
    assert_eq!(
        tech.combat_summary,
        "气血上限+40 · 木系直接伤害+10% · 回春治疗+30%"
    );

    // 治疗：raw=45+53×1.2=108；长春功 +30% →140；木灵根亲和 ×1.1 →154。
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.hp = 100;
    let mut wounded = Game::from_save(reg.clone(), &data).unwrap();
    cast(&mut wounded, "skill.wood.rejuvenation");
    wounded.advance(14);
    let wv = wounded.view();
    assert_eq!(wv.player.max_hp, 380);
    assert_eq!(wv.player.hp, 254, "100 + 154 = 254");
    let healed = wounded.drain_events(512).into_iter().any(|e| {
        matches!(
            e.kind,
            EventKind::Heal {
                target: 1,
                amount: 154
            }
        )
    });
    assert!(healed, "应发出 Heal amount=154");

    // 木系直接伤害对比：同一快照、同一 tick/seed，只切换主修功法（两者均已习得）。
    data.player.map = "map.heifenglin".to_string();
    data.player.pos = tile_center([8, 30]);
    data.player.hp = 340;
    let mut buffed_data = data.clone();
    buffed_data.player.active_technique = Some("tech.changchun".to_string());
    let mut base_data = data;
    base_data.player.active_technique = Some("tech.yinqi".to_string());
    let mut buffed = Game::from_save(reg.clone(), &buffed_data).unwrap();
    let mut baseline = Game::from_save(reg, &base_data).unwrap();
    for g in [&mut buffed, &mut baseline] {
        aim_east(g);
        cast(g, "skill.sword.qingyuan");
        g.advance(40);
    }
    let base_dmg = first_damage(&baseline.drain_events(4096), 1001, "wood");
    let buff_dmg = first_damage(&buffed.drain_events(4096), 1001, "wood");
    assert_eq!(
        buff_dmg,
        scale_bp(base_dmg, 11_000),
        "木系直接伤害应 ×1.10（base={base_dmg}, buff={buff_dmg}）"
    );
}

#[test]
fn fentian_passive_boosts_attack_and_fire_damage() {
    let mut game = new_game(Element::Fire);
    enter_qi(&mut game);
    learn(&mut game, "item.manual_fentian");
    switch(&mut game, "tech.fentian");
    let view = game.view();
    assert_eq!(
        view.player.active_technique.as_deref(),
        Some("tech.fentian")
    );
    assert_eq!(view.player.attack, 22, "焚天诀攻击 +2");
    assert_eq!(view.player.max_mp, 166, "基础156 + 焚天诀10");
    assert_eq!(view.player.max_hp, 340);
    let tech = view
        .player
        .techniques
        .iter()
        .find(|t| t.id == "tech.fentian")
        .unwrap();
    assert_eq!(
        tech.combat_summary,
        "灵力上限+10 · 攻击+2 · 火系直接伤害+20%"
    );

    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.map = "map.heifenglin".to_string();
    data.player.pos = tile_center([72, 31]);
    let mut buffed_data = data.clone();
    buffed_data.player.active_technique = Some("tech.fentian".to_string());
    let mut base_data = data;
    base_data.player.active_technique = Some("tech.yinqi".to_string());
    let mut buffed = Game::from_save(reg.clone(), &buffed_data).unwrap();
    let mut baseline = Game::from_save(reg, &base_data).unwrap();
    for g in [&mut buffed, &mut baseline] {
        aim_east(g);
        cast(g, "skill.fire.fireball");
        g.advance(80);
    }
    let base_dmg = first_damage(&baseline.drain_events(4096), 2001, "fire");
    let buff_dmg = first_damage(&buffed.drain_events(4096), 2001, "fire");
    assert!(
        buff_dmg * 100 >= base_dmg * 125 && buff_dmg * 100 <= base_dmg * 140,
        "焚天诀应同时提高攻击与火伤（约+32%）：base={base_dmg}, buff={buff_dmg}"
    );
}

#[test]
fn jingang_passive_boosts_hp_defense_and_earth_shield() {
    let mut game = new_game(Element::Earth);
    enter_qi(&mut game);
    learn(&mut game, "item.manual_jingang");
    switch(&mut game, "tech.jingang");
    let view = game.view();
    assert_eq!(
        view.player.active_technique.as_deref(),
        Some("tech.jingang")
    );
    assert_eq!(view.player.max_hp, 400, "基础340 + 金刚诀60");
    assert_eq!(view.player.defense, 15, "基础10 + 金刚诀5");
    assert_eq!(view.player.attack, 20);
    let tech = view
        .player
        .techniques
        .iter()
        .find(|t| t.id == "tech.jingang")
        .unwrap();
    assert_eq!(tech.combat_summary, "气血上限+60 · 防御+5 · 灵盾护盾+20%");

    let reg = game.registry().clone();
    let data = game.snapshot();
    let mut buffed_data = data.clone();
    buffed_data.player.active_technique = Some("tech.jingang".to_string());
    let mut base_data = data;
    base_data.player.active_technique = Some("tech.yinqi".to_string());
    let mut buffed = Game::from_save(reg.clone(), &buffed_data).unwrap();
    let mut baseline = Game::from_save(reg, &base_data).unwrap();
    for g in [&mut buffed, &mut baseline] {
        cast(g, "skill.support.spirit_shield");
        g.advance(8);
    }
    // raw=40+53×0.5=66；金刚诀+20% →79；土灵根亲和 ×1.1 →87。
    // 仅引气诀时：66×1.1=72.6 →73。
    assert_eq!(buffed.view().player.shield, 87);
    assert_eq!(baseline.view().player.shield, 73);
}

#[test]
fn switching_techniques_recomputes_stats_without_free_heal_or_mana_refill() {
    let mut game = new_game(Element::Wood);
    enter_qi(&mut game);
    learn(&mut game, "item.manual_changchun");
    switch(&mut game, "tech.changchun");
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.hp = 100;
    data.player.mp = 100;
    let mut g = Game::from_save(reg.clone(), &data).unwrap();
    let v = g.view().player;
    assert_eq!((v.max_hp, v.max_mp, v.hp, v.mp), (380, 156, 100, 100));

    switch(&mut g, "tech.yinqi");
    let v = g.view().player;
    assert_eq!((v.max_hp, v.max_mp, v.hp, v.mp), (340, 176, 100, 100));
    assert_eq!(v.active_technique.as_deref(), Some("tech.yinqi"));

    switch(&mut g, "tech.changchun");
    let v = g.view().player;
    assert_eq!((v.max_hp, v.max_mp, v.hp, v.mp), (380, 156, 100, 100));

    let mut restored = Game::from_save(reg, &g.snapshot()).unwrap();
    let rv = restored.view().player;
    assert_eq!((rv.max_hp, rv.max_mp, rv.hp, rv.mp), (380, 156, 100, 100));
    assert_eq!(rv.active_technique.as_deref(), Some("tech.changchun"));
}

#[test]
fn ember_fox_can_be_hit_by_water_and_chilled() {
    let mut game = new_game(Element::Wood);
    moved_to_forest(&mut game, [50, 18]);
    aim_east(&mut game);
    cast(&mut game, "skill.water.xuanbing");
    game.advance(60);
    let events = game.drain_events(4096);
    let dmg = first_damage(&events, 1015, "water");
    assert!(dmg > 0, "寒潮应命中赤焰妖狐");
    let view = game.view();
    let fox = view
        .entities
        .iter()
        .find(|e| e.id == 1015)
        .expect("赤焰妖狐1015应在场");
    assert_eq!(fox.def_id, "enemy.ember_fox");
    assert_eq!(fox.element.as_deref(), Some("fire"));
    assert!(fox.hp > 0, "测试前提：狐妖应存活以携带灵印/寒滞");
    assert!(fox.statuses.iter().any(|s| s.kind == "chill"));
    assert_eq!(fox.mark.as_ref().map(|m| m.element.as_str()), Some("water"));
}

#[test]
fn iron_golem_is_burned_by_fireball_and_takes_fire_mark() {
    let mut game = new_game(Element::Wood);
    moved_to_forest(&mut game, [43, 41]);
    aim_east(&mut game);
    cast(&mut game, "skill.fire.fireball");
    game.advance(90);
    let events = game.drain_events(4096);
    let dmg = first_damage(&events, 1016, "fire");
    assert!(dmg > 0, "火球应命中玄铁残傀");
    let view = game.view();
    let golem = view
        .entities
        .iter()
        .find(|e| e.id == 1016)
        .expect("玄铁残傀1016应在场");
    assert_eq!(golem.def_id, "enemy.iron_golem");
    assert_eq!(golem.element.as_deref(), Some("metal"));
    assert!(golem.hp > 0);
    assert_eq!(
        golem.mark.as_ref().map(|m| m.element.as_str()),
        Some("fire")
    );
    let def = game.registry().enemy("enemy.iron_golem").unwrap().clone();
    assert!(def.defense >= 20);
}
