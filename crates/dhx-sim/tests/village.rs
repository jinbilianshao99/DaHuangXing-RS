//! M5 村账、行程、整点与真实旧卷回归。

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::save::{MINUTES_PER_DAY, MINUTES_PER_YEAR, SaveData};
use dhx_model::village::{Plan, Transaction, VillageSave};
use dhx_model::{
    Attributes, CharacterProfile, Command, Element, EventKind, Origin, Pos, SpiritualRoot,
};
use dhx_sim::{Game, SimError};

const HEAD: &str = "npc.village_head";

fn reg() -> Arc<ContentRegistry> {
    Arc::new(
        ContentRegistry::load_dir(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"))
            .unwrap(),
    )
}

fn start() -> Game {
    let reg = reg();
    let profile = CharacterProfile {
        name: "林青".into(),
        origin: Origin::CultivationClan,
        age: 18,
        spiritual_root: SpiritualRoot::Single {
            element: Element::Wood,
        },
        attributes: Attributes::balanced(),
    };
    let mut data = Game::new(reg.clone(), 2026, &profile).unwrap().snapshot();
    data.player.pos = Pos::new(38500, 24500);
    for (id, quantity) in [("item.spirit_herb", 20), ("item.spirit_stone", 1)] {
        data.player.inventory.push(dhx_model::save::ItemInstance {
            id: data.player.next_item_id,
            def_id: id.into(),
            quantity,
        });
        data.player.next_item_id += 1;
    }
    Game::from_save(reg, &data).unwrap()
}

fn village(game: &Game) -> VillageSave {
    game.snapshot().village.unwrap()
}

fn invite(id: &str) -> Command {
    Command::InviteMeal { npc: id.into() }
}

fn wallet(s: &VillageSave) -> u64 {
    s.treasury + s.people.values().map(|p| u64::from(p.copper)).sum::<u64>()
}

#[test]
fn self_purchase_and_work_move_real_grain_and_copper_on_the_hour() {
    let mut game = start();
    let before = village(&game);
    assert_eq!(before.people.len(), 8);
    assert_eq!(game.village_view().residents.len(), 7);
    let orders = game.village_view().reserved;
    let workers = before
        .people
        .values()
        .filter(|p| p.plan == Plan::Harvest)
        .count() as u32;
    assert!(workers > 0 && orders > 0);
    game.advance(3599);
    assert_eq!(village(&game), before);
    game.step();
    let after = village(&game);
    assert_eq!(after.field, before.field - workers);
    assert_eq!(after.grain, before.grain + workers - orders);
    assert_eq!(
        after.treasury,
        before.treasury + u64::from(orders) * 4 - u64::from(workers) * 4
    );
    assert_eq!(wallet(&before), wallet(&after));
    assert_eq!(after.people[HEAD].copper, before.people[HEAD].copper - 4);
    assert_eq!(after.people[HEAD].recent[0].kind, Transaction::Meal);
    assert!(after.people["npc.innkeeper"].recent[0].minute == 540);
}

#[test]
fn invitation_replaces_own_order_once_even_on_boundary_and_reload() {
    let mut data = start().snapshot();
    data.tick = 3599;
    data.world_minute = 539;
    let mut game = Game::from_save(reg(), &data).unwrap();
    let before = village(&game);
    assert_eq!(before.people[HEAD].plan, Plan::BuyMeal);
    let copper = game.copper();
    let orders = game.village_view().reserved;
    game.submit(invite(HEAD)).unwrap();
    game.submit(invite(HEAD)).unwrap();
    game.step();
    let ev = game.drain_events(20);
    assert_eq!(
        ev.iter()
            .filter(|e| matches!(
                e.kind,
                EventKind::MealShared {
                    replaced_order: true,
                    ..
                }
            ))
            .count(),
        1
    );
    assert!(
        ev.iter()
            .any(|e| matches!(&e.kind, EventKind::Error{code,..} if code == "not_hungry"))
    );
    let s = village(&game);
    assert_eq!(s.invited, 1);
    assert_eq!(s.meals, u64::from(orders));
    assert_eq!(s.people[HEAD].copper, before.people[HEAD].copper);
    assert_eq!(s.people[HEAD].favor, 5);
    assert_eq!(s.people[HEAD].recent.len(), 1);
    assert_eq!(s.people[HEAD].recent[0].kind, Transaction::Guest);
    assert_eq!(game.copper(), copper - 4);
    assert_eq!(
        wallet(&s) + u64::from(game.copper()),
        wallet(&before) + u64::from(copper)
    );
    assert_eq!(game.world_minute(), 540);
    let mut loaded = Game::from_save(reg(), &game.snapshot()).unwrap();
    assert_eq!(loaded.state_hash(), game.state_hash());
    loaded.submit(invite(HEAD)).unwrap();
    loaded.step();
    assert_eq!(village(&loaded), s);
    assert_eq!(loaded.copper(), copper - 4);
}

#[test]
fn invitation_rejects_absent_distant_unaffordable_and_reserved_meals_atomically() {
    let game = start();
    let mut poor = game.snapshot();
    poor.player.copper = 3;
    let mut sold_out = game.snapshot();
    let s = sold_out.village.as_mut().unwrap();
    let available = s.grain
        - s.people
            .values()
            .filter(|p| p.plan == Plan::BuyMeal)
            .count() as u32;
    s.grain -= available;
    s.meals += u64::from(available);
    s.invited += u64::from(available);
    s.treasury += u64::from(available) * 4;
    sold_out.player.pos = Pos::new(49500, 17500);
    for (data, who, expected) in [
        (game.snapshot(), "npc.innkeeper", "unknown_npc"),
        (game.snapshot(), "npc.woodcutter", "out_of_range"),
        (poor, HEAD, "insufficient_copper"),
        (sold_out, "npc.blacksmith", "no_food"),
    ] {
        let mut g = Game::from_save(reg(), &data).unwrap();
        let before = village(&g);
        g.submit(invite(who)).unwrap();
        g.step();
        assert!(
            g.drain_events(20)
                .iter()
                .any(|e| matches!(&e.kind, EventKind::Error{code,..} if code == expected)),
            "{expected}"
        );
        assert_eq!(village(&g), before);
        assert_eq!(g.copper(), data.player.copper);
    }
}

#[test]
fn off_map_route_survives_a_save_and_villagers_settle_while_away() {
    let mut data = start().snapshot();
    data.player.pos = Pos::new(50500, 42500);
    let mut g = Game::from_save(reg(), &data).unwrap();
    g.advance(80);
    let routes = g.snapshot().npcs;
    g.submit(Command::Interact).unwrap();
    g.step();
    assert_eq!(g.current_map(), "map.interior.inn");
    assert_eq!(g.village_view().residents.len(), 1);
    let inside = g.snapshot();
    assert_eq!(inside.npcs.len(), 8);
    for row in routes {
        assert!(inside.npcs.contains(&row));
    }
    let mut g = Game::from_save(reg(), &inside).unwrap();
    g.advance(3600);
    assert_eq!(village(&g).people[HEAD].recent[0].minute, 540);
    let mut exit = g.snapshot();
    let door = g
        .registry()
        .map("map.interior.inn")
        .unwrap()
        .interactables
        .iter()
        .find(|i| i.kind == "door")
        .unwrap();
    exit.player.pos = Pos::new(door.pos[0] * 1000 + 500, door.pos[1] * 1000 + 500);
    let mut back = Game::from_save(reg(), &exit).unwrap();
    back.submit(Command::Interact).unwrap();
    back.step();
    assert_eq!(back.current_map(), "map.shidengdu");
    assert_eq!(back.snapshot().npcs.len(), 8);
    assert_eq!(village(&back), village(&g));
    assert!(
        back.village_view()
            .residents
            .iter()
            .find(|p| p.id == HEAD)
            .unwrap()
            .recent[0]
            .contains("自购饭食")
    );
}

#[test]
fn retreat_matches_realtime_for_village_and_lifespan() {
    let mut data = start().snapshot();
    data.player.learned_techniques.push("tech.yinqi".into());
    data.player.active_technique = Some("tech.yinqi".into());
    let mut batch = Game::from_save(reg(), &data).unwrap();
    let mut real = Game::from_save(reg(), &data).unwrap();
    batch.submit(Command::AdvanceWorld { days: 1 }).unwrap();
    batch.step();
    real.advance(60 * MINUTES_PER_DAY);
    assert_eq!(batch.world_minute(), real.world_minute());
    assert_eq!(
        batch.view().player.cultivation.age_minutes,
        MINUTES_PER_DAY as u32
    );
    assert_eq!(
        real.view().player.cultivation.age_minutes,
        MINUTES_PER_DAY as u32
    );
    assert_eq!(village(&batch), village(&real));
    assert_eq!(batch.sect_view(), real.sect_view());
    assert!(village(&batch).grown > 0);
    assert!(village(&batch).people.values().all(|p| p.recent.len() <= 6));
}

#[test]
fn breakthrough_advances_village_once_and_history_stays_bounded() {
    let mut data = start().snapshot();
    data.player.learned_techniques.push("tech.yinqi".into());
    data.player.active_technique = Some("tech.yinqi".into());
    let mut g = Game::from_save(reg(), &data).unwrap();
    g.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    g.step();
    // 引气诀止于炼气九层，先验证拒绝不会推进村账，再研读可筑基的长春功。
    let blocked = village(&g);
    g.submit(Command::Breakthrough).unwrap();
    g.step();
    assert_eq!(village(&g), blocked);
    let mut data = g.snapshot();
    let item = data.player.next_item_id;
    data.player.next_item_id += 1;
    data.player.inventory.push(dhx_model::save::ItemInstance {
        id: item,
        def_id: "item.manual_changchun".into(),
        quantity: 1,
    });
    let mut g = Game::from_save(reg(), &data).unwrap();
    g.submit(Command::LearnTechnique { item }).unwrap();
    g.submit(Command::SetTechnique {
        technique: "tech.changchun".into(),
    })
    .unwrap();
    g.step();
    assert!(g.view().player.cultivation.can_breakthrough);
    let before = village(&g);
    let minute = g.world_minute();
    g.submit(Command::Breakthrough).unwrap();
    g.step();
    assert_eq!(g.world_minute() - minute, 14 * MINUTES_PER_DAY);
    let after = village(&g);
    assert!(after.meals > before.meals && after.grown > before.grown);
    assert!(after.people.values().all(|p| p.recent.len() == 6));
    assert_eq!(wallet(&before), wallet(&after));
    assert_eq!(
        Game::from_save(reg(), &g.snapshot()).unwrap().state_hash(),
        g.state_hash()
    );
}

#[test]
fn corrupt_ledger_is_rejected_and_legacy_save_starts_without_retroactive_charges() {
    let legacy: SaveData =
        serde_json::from_str(include_str!("../../../fixtures/v070.world.json")).unwrap();
    assert!(legacy.village.is_none());
    let mut g = Game::from_save(reg(), &legacy).unwrap_or_else(|e| panic!("legacy load: {e:?}"));
    assert_eq!(g.copper(), 493);
    assert_eq!(g.karma(), 30);
    let fresh = village(&g);
    assert_eq!(fresh.meals, 0);
    assert!(fresh.people.values().all(|p| p.recent.is_empty()));
    g.advance(56);
    assert_eq!(g.world_minute(), legacy.world_minute);
    g.step();
    assert_eq!(g.world_minute(), legacy.world_minute + 1);
    let mut data = g.snapshot();
    data.village.as_mut().unwrap().treasury += 1;
    assert!(matches!(
        Game::from_save(reg(), &data),
        Err(SimError::InvalidSave(_))
    ));
    let mut data = g.snapshot();
    data.village.as_mut().unwrap().people.remove(HEAD);
    assert!(matches!(
        Game::from_save(reg(), &data),
        Err(SimError::InvalidSave(_))
    ));
}

#[test]
fn realtime_lifespan_exhaustion_is_not_a_combat_respawn() {
    let mut data = start().snapshot();
    data.tick = 59;
    let cult = data.player.cultivation.as_mut().unwrap();
    cult.age_years = 79;
    cult.age_minutes = MINUTES_PER_YEAR as u32 - 1;
    let mut g = Game::from_save(reg(), &data).unwrap();
    g.advance(120);
    assert_eq!(g.player_hp(), 0);
    assert_eq!(g.copper(), data.player.copper);
    assert_eq!(
        g.drain_events(64)
            .iter()
            .filter(|e| matches!(&e.kind, EventKind::PlayerDied{reason} if reason=="寿元耗尽"))
            .count(),
        1
    );
    let mut restored = Game::from_save(reg(), &g.snapshot()).unwrap();
    restored.step();
    assert!(restored.view().player.dead);
    assert_eq!(restored.state_hash(), g.state_hash());
}
