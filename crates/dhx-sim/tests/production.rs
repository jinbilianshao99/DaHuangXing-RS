//! v0.6.0 石灯渡工坊：共享生产执行器的公开 API 集成测试。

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

fn tile_center(tile: [i32; 2]) -> Pos {
    Pos::new(tile[0] * 1000 + 500, tile[1] * 1000 + 500)
}

/// 通过公开存档 DTO 摆放背包、铜钱与所在工位，再让 Game::from_save 校验重建。
fn arrange(game: &mut Game, map: &str, tile: [i32; 2], items: &[(&str, u32)], copper: u32) {
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.map = map.to_string();
    data.player.pos = tile_center(tile);
    data.player.copper = copper;
    data.player.inventory.clear();
    let mut id = data.player.next_item_id.max(1);
    for (def_id, qty) in items {
        data.player.inventory.push(ItemInstance {
            id,
            def_id: (*def_id).to_string(),
            quantity: *qty,
        });
        id += 1;
    }
    data.player.next_item_id = id;
    *game = Game::from_save(reg, &data).expect("reload arranged state");
}

fn submit(game: &mut Game, cmd: Command) -> Vec<DomainEvent> {
    game.submit(cmd).unwrap();
    game.step();
    game.drain_events(4096)
}

fn count(game: &mut Game, def_id: &str) -> u32 {
    game.view()
        .inventory
        .iter()
        .filter(|i| i.def_id == def_id)
        .map(|i| i.quantity)
        .sum()
}

fn errors(events: &[DomainEvent]) -> Vec<String> {
    events
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Error { code, .. } => Some(code.clone()),
            _ => None,
        })
        .collect()
}

const HERB: &str = "map.interior.herb";
const FORGE: &str = "map.interior.forge";
const HERB_STATION: [i32; 2] = [6, 2];
const FORGE_STATION: [i32; 2] = [9, 7];

#[test]
fn alchemy_escrows_materials_and_completes_exactly_at_ready_tick() {
    let mut game = new_game();
    arrange(
        &mut game,
        HERB,
        HERB_STATION,
        &[("item.spirit_herb", 3)],
        20,
    );
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.potion_mana".to_string(),
        },
    );
    assert!(errors(&ev).is_empty(), "{:?}", errors(&ev));
    assert!(ev.iter().any(|e| matches!(&e.kind, EventKind::CraftStarted { name, ready_tick: 300, .. } if name == "回气丹")));
    assert_eq!(count(&mut game, "item.spirit_herb"), 1);
    assert_eq!(count(&mut game, "item.potion_mana"), 0);
    assert_eq!(game.view().player.copper, 10);
    let job = game.view().production.job.clone().expect("job running");
    assert_eq!(job.remaining_ticks, 299, "one command tick elapsed");
    assert!(!job.ready);
    game.advance(298);
    assert!(
        game.view().production.job.is_some(),
        "tick 299 still working"
    );
    assert_eq!(count(&mut game, "item.potion_mana"), 0);
    game.advance(1);
    assert!(game.view().production.job.is_none(), "tick 300 completes");
    assert_eq!(count(&mut game, "item.potion_mana"), 1);
    let done: Vec<DomainEvent> = game.drain_events(4096);
    assert!(done.iter().any(|e| matches!(&e.kind, EventKind::CraftCompleted { recipe, delivered: true, .. } if recipe == "recipe.potion_mana")));
    assert_eq!(
        count(&mut game, "item.potion_heal"),
        0,
        "must not grant other recipes"
    );
}

#[test]
fn ember_elixir_uses_fox_material_and_restores_both_resources_once() {
    let mut game = new_game();
    arrange(
        &mut game,
        HERB,
        HERB_STATION,
        &[
            ("item.ember_fur", 1),
            ("item.potion_mana", 1),
            ("item.spirit_herb", 1),
        ],
        15,
    );
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.ember_elixir".to_string(),
        },
    );
    assert!(errors(&ev).is_empty());
    assert_eq!(count(&mut game, "item.ember_fur"), 0);
    assert_eq!(count(&mut game, "item.potion_mana"), 0);
    assert_eq!(game.view().player.copper, 0);
    game.advance(480);
    assert_eq!(count(&mut game, "item.ember_elixir"), 1);
    let item_id = game
        .view()
        .inventory
        .iter()
        .find(|i| i.def_id == "item.ember_elixir")
        .expect("elixir in bag")
        .instance_id;
    assert_eq!(
        game.view()
            .inventory
            .iter()
            .find(|i| i.def_id == "item.ember_elixir")
            .and_then(|i| i.use_text.clone())
            .as_deref(),
        Some("回复 70 点气血与 70 点灵力")
    );
    // 摆放为受伤且缺蓝，验证一次使用同时回复两项并只扣一枚。
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.hp = 50;
    data.player.mp = 20;
    game = Game::from_save(reg, &data).unwrap();
    game.drain_events(4096);
    let ev = submit(&mut game, Command::UseItem { item: item_id });
    assert!(errors(&ev).is_empty(), "{:?}", errors(&ev));
    assert_eq!(game.view().player.hp, 120);
    assert_eq!(game.view().player.mp, 90);
    assert_eq!(count(&mut game, "item.ember_elixir"), 0);
    assert!(
        ev.iter()
            .any(|e| matches!(e.kind, EventKind::Heal { amount: 70, .. }))
    );
    assert!(ev.iter().any(
        |e| matches!(&e.kind, EventKind::ItemUsed { item, .. } if item == "item.ember_elixir")
    ));
}

#[test]
fn forge_creates_golem_plate_that_equips_with_declared_bonuses() {
    let mut game = new_game();
    arrange(
        &mut game,
        FORGE,
        FORGE_STATION,
        &[
            ("item.golem_core", 1),
            ("item.wolf_pelt", 2),
            ("item.spirit_stone", 1),
        ],
        45,
    );
    let before = game.view().player;
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.golem_plate".to_string(),
        },
    );
    assert!(errors(&ev).is_empty());
    assert_eq!(game.view().player.copper, 0);
    assert_eq!(count(&mut game, "item.golem_core"), 0);
    assert_eq!(count(&mut game, "item.wolf_pelt"), 0);
    assert_eq!(count(&mut game, "item.spirit_stone"), 0);
    game.advance(600);
    assert_eq!(count(&mut game, "item.golem_plate"), 1);
    let plate_id = game
        .view()
        .inventory
        .iter()
        .find(|i| i.def_id == "item.golem_plate")
        .unwrap()
        .instance_id;
    let ev = submit(&mut game, Command::Equip { item: plate_id });
    assert!(errors(&ev).is_empty());
    let after = game.view().player;
    assert_eq!(after.defense, before.defense + 12);
    assert_eq!(after.max_hp, before.max_hp + 50);
    assert_eq!(after.hp, before.hp, "equipping armor must not heal");
}

#[test]
fn forge_ember_robe_uses_firefox_fur_and_shade_dust() {
    let mut game = new_game();
    arrange(
        &mut game,
        FORGE,
        FORGE_STATION,
        &[
            ("item.ember_fur", 1),
            ("item.shade_dust", 2),
            ("item.wolf_pelt", 1),
        ],
        35,
    );
    let before = game.view().player;
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.ember_robe".to_string(),
        },
    );
    assert!(errors(&ev).is_empty());
    assert_eq!(count(&mut game, "item.shade_dust"), 0);
    assert_eq!(count(&mut game, "item.ember_fur"), 0);
    game.advance(540);
    let robe_id = game
        .view()
        .inventory
        .iter()
        .find(|i| i.def_id == "item.ember_robe")
        .expect("robe crafted")
        .instance_id;
    let ev = submit(&mut game, Command::Equip { item: robe_id });
    assert!(errors(&ev).is_empty());
    let after = game.view().player;
    assert_eq!(after.attack, before.attack + 3);
    assert_eq!(after.defense, before.defense + 5);
    assert_eq!(after.max_hp, before.max_hp + 15);
    assert_eq!(after.max_mp, before.max_mp + 25);
    assert_eq!(after.hp, before.hp);
}

#[test]
fn cancel_refunds_escrow_and_completed_job_is_cleared() {
    let mut game = new_game();
    let items = [
        ("item.ember_fur", 1),
        ("item.shade_dust", 2),
        ("item.wolf_pelt", 1),
    ];
    arrange(&mut game, FORGE, FORGE_STATION, &items, 35);
    submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.ember_robe".to_string(),
        },
    );
    game.advance(100);
    let ev = submit(&mut game, Command::CancelCraft);
    assert!(errors(&ev).is_empty());
    assert!(ev.iter().any(|e| matches!(&e.kind, EventKind::CraftCancelled { recipe, .. } if recipe == "recipe.ember_robe")));
    assert!(game.view().production.job.is_none());
    assert_eq!(game.view().player.copper, 35);
    for (def_id, qty) in items {
        assert_eq!(count(&mut game, def_id), qty, "refund {def_id}");
    }
    assert_eq!(count(&mut game, "item.ember_robe"), 0);
    // 再次开工并推进到完工：有空间时自动入包并清空任务，不存在可被取消的“空壳任务”。
    submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.ember_robe".to_string(),
        },
    );
    game.advance(540);
    assert_eq!(count(&mut game, "item.ember_robe"), 1);
    assert!(game.view().production.job.is_none());
    let ev = submit(&mut game, Command::CancelCraft);
    assert_eq!(errors(&ev), vec!["no_craft".to_string()]);
}

#[test]
fn craft_validates_station_materials_copper_and_single_job() {
    let mut game = new_game();
    // 起点在石灯渡村中，不在任何工位旁。
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.potion_mana".to_string(),
        },
    );
    assert_eq!(errors(&ev), vec!["not_at_station".to_string()]);
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.missing".to_string(),
        },
    );
    assert_eq!(errors(&ev), vec!["unknown_recipe".to_string()]);

    arrange(
        &mut game,
        HERB,
        HERB_STATION,
        &[("item.spirit_herb", 4)],
        10,
    );
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.ember_elixir".to_string(),
        },
    );
    assert_eq!(errors(&ev), vec!["missing_materials".to_string()]);
    assert_eq!(
        game.view().player.copper,
        10,
        "failed start must not charge"
    );

    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.potion_mana".to_string(),
        },
    );
    assert!(errors(&ev).is_empty());
    let ev = submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.potion_heal".to_string(),
        },
    );
    assert_eq!(errors(&ev), vec!["craft_busy".to_string()]);
    assert_eq!(count(&mut game, "item.spirit_herb"), 2);
    assert_eq!(game.view().player.copper, 0);

    // 新局缺铜钱：材料足够也不能开工。
    let mut poor = new_game();
    arrange(&mut poor, HERB, HERB_STATION, &[("item.spirit_herb", 2)], 3);
    let ev = submit(
        &mut poor,
        Command::StartCraft {
            recipe: "recipe.potion_mana".to_string(),
        },
    );
    assert_eq!(errors(&ev), vec!["insufficient_copper".to_string()]);
    assert_eq!(count(&mut poor, "item.spirit_herb"), 2);
    assert_eq!(poor.view().player.copper, 3);
}

#[test]
fn full_inventory_holds_finished_product_until_space_is_freed() {
    let mut game = new_game();
    arrange(
        &mut game,
        HERB,
        HERB_STATION,
        &[("item.spirit_herb", 2)],
        10,
    );
    submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.potion_mana".to_string(),
        },
    );
    // 托管后草药已扣完；把背包塞满 30 件不可堆叠装备，模拟完工时没有空间。
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    let mut id = data.player.next_item_id.max(1);
    for _ in 0..30 {
        data.player.inventory.push(ItemInstance {
            id,
            def_id: "item.blade_rusty".to_string(),
            quantity: 1,
        });
        id += 1;
    }
    data.player.next_item_id = id;
    game = Game::from_save(reg, &data).unwrap();
    game.drain_events(4096);
    game.advance(300);
    assert_eq!(count(&mut game, "item.potion_mana"), 0);
    let job = game
        .view()
        .production
        .job
        .clone()
        .expect("finished job held");
    assert!(job.ready);
    assert_eq!(job.remaining_ticks, 0);
    assert_eq!(job.progress_bp, 10_000);
    let done: Vec<DomainEvent> = game.drain_events(4096);
    assert!(done.iter().any(|e| matches!(
        e.kind,
        EventKind::CraftCompleted {
            delivered: false,
            ..
        }
    )));
    // 已完工待领取时取消会被拒绝，托管产物不会因误触消失。
    let ev = submit(&mut game, Command::CancelCraft);
    assert_eq!(errors(&ev), vec!["craft_already_ready".to_string()]);
    assert!(game.view().production.job.as_ref().unwrap().ready);
    let ev = submit(&mut game, Command::ClaimCraft);
    assert_eq!(errors(&ev), vec!["inventory_full".to_string()]);
    assert!(
        game.view().production.job.is_some(),
        "no data loss on full bag"
    );

    // 丢弃一件普通装备后，在工位领取成功。
    let reg = game.registry().clone();
    let mut data = game.snapshot();
    data.player.inventory.pop();
    game = Game::from_save(reg, &data).unwrap();
    let ev = submit(&mut game, Command::ClaimCraft);
    assert!(errors(&ev).is_empty(), "{:?}", errors(&ev));
    assert!(
        ev.iter()
            .any(|e| matches!(e.kind, EventKind::CraftClaimed { .. }))
    );
    assert_eq!(count(&mut game, "item.potion_mana"), 1);
    assert!(game.view().production.job.is_none());
}

#[test]
fn craft_job_persists_across_save_reload_and_missing_field_defaults_none() {
    let mut game = new_game();
    arrange(
        &mut game,
        FORGE,
        FORGE_STATION,
        &[
            ("item.ember_fur", 1),
            ("item.shade_dust", 2),
            ("item.wolf_pelt", 1),
        ],
        35,
    );
    submit(
        &mut game,
        Command::StartCraft {
            recipe: "recipe.ember_robe".to_string(),
        },
    );
    game.advance(100);
    let saved = game.snapshot();
    let job = saved.player.craft_job.clone().expect("job saved");
    assert_eq!(job.recipe_id, "recipe.ember_robe");
    assert_eq!(job.started_tick, 0);
    assert_eq!(job.ready_tick, 540);
    let reg = game.registry().clone();
    let mut reloaded = Game::from_save(reg.clone(), &saved).unwrap();
    assert_eq!(reloaded.view().player.copper, 0);
    assert_eq!(count(&mut reloaded, "item.ember_fur"), 0);
    assert_eq!(reloaded.view().production.job.unwrap().remaining_ticks, 439);
    reloaded.advance(438);
    assert_eq!(count(&mut reloaded, "item.ember_robe"), 0);
    reloaded.advance(1);
    assert_eq!(count(&mut reloaded, "item.ember_robe"), 1);

    // 旧存档 JSON 无 craft_job 字段时按 None 反序列化，不破坏 schema 3 兼容读取。
    let mut value = serde_json::to_value(&saved).unwrap();
    value["player"].as_object_mut().unwrap().remove("craft_job");
    let legacy: dhx_model::save::SaveData = serde_json::from_value(value).unwrap();
    assert!(legacy.player.craft_job.is_none());
    assert!(Game::from_save(reg, &legacy).is_ok());
}
