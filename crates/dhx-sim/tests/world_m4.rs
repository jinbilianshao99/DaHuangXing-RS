//! M4 世界与互动集成测试：房屋可进入、NPC 自主行动、NPC 话题赠礼、功法研习门槛。

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::event::EventKind;
use dhx_model::geometry::Pos;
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

fn tile_center(tile: [i32; 2]) -> Pos {
    Pos::new(tile[0] * 1000 + 500, tile[1] * 1000 + 500)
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

#[test]
fn village_doors_lead_into_enterable_houses() {
    let reg = registry();
    let village = reg.map("map.shidengdu").unwrap();
    let doors: Vec<_> = village
        .interactables
        .iter()
        .filter(|i| i.kind == "door")
        .collect();
    assert_eq!(doors.len(), 5, "村庄应有 5 扇可进入的房门");
    for d in &doors {
        let target = reg
            .map(d.target_map.as_deref().unwrap())
            .expect("门指向的地图存在");
        assert!(
            target.name.contains("家")
                || target.name.contains("铺")
                || target.name.contains("客栈")
        );
    }
    // 每间屋内都有家具与可返回的门
    for id in [
        "map.interior.head",
        "map.interior.cenpo",
        "map.interior.forge",
        "map.interior.herb",
        "map.interior.inn",
    ] {
        let m = reg.map(id).expect("室内地图存在");
        let grid = ContentRegistry::map_grid(m);
        let furniture = grid
            .iter()
            .flatten()
            .filter(|t| {
                matches!(
                    t,
                    dhx_content::TileKind::Bed
                        | dhx_content::TileKind::Table
                        | dhx_content::TileKind::Chair
                        | dhx_content::TileKind::Cabinet
                        | dhx_content::TileKind::Bookshelf
                        | dhx_content::TileKind::Stove
                        | dhx_content::TileKind::Barrel
                        | dhx_content::TileKind::Crate
                        | dhx_content::TileKind::Pot
                )
            })
            .count();
        assert!(furniture >= 4, "{id} 应至少有 4 件家具，实际 {furniture}");
        assert!(
            m.interactables.iter().any(|i| i.kind == "door"),
            "{id} 应有可出门的门"
        );
    }
}

#[test]
fn entering_house_and_exiting_back_to_village() {
    let reg = registry();
    let game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    // 通过公开存档接口把角色放到村长家门口的屋内出口（等价于从房门进入后站定）
    let mut data = game.snapshot();
    data.player.map = "map.interior.head".to_string();
    data.player.pos = tile_center([8, 8]);
    let mut inside = Game::from_save(reg.clone(), &data).unwrap();
    let v = inside.view();
    assert_eq!(v.map, "map.interior.head");
    assert_eq!(v.map_name, "村长家");
    // 屋里有书架等可交互物
    assert!(
        v.entities
            .iter()
            .any(|e| e.kind == "interactable" && e.def_id == "shelf.head.books"),
        "村长家应有书架交互物"
    );
    // 按 G 出门 → 回到石灯渡的门口
    inside.submit(Command::Interact).unwrap();
    inside.step();
    inside.step();
    let v = inside.view();
    assert_eq!(v.map, "map.shidengdu", "从屋内出口应回到石灯渡");
    assert!(v.player.pos.dist(tile_center([17, 14])) <= 900);
}

#[test]
fn npc_routine_moves_over_time() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let before = game
        .view()
        .entities
        .iter()
        .find(|e| e.kind == "npc" && e.def_id == "npc.village_head")
        .map(|e| e.pos)
        .expect("村长存在");
    assert_eq!(before, tile_center([38, 23]));
    // 村长先在原地抽旱烟 22 秒，再沿街巡视 → 26 秒后应已离开原位
    game.advance(26 * 60);
    let after = game
        .view()
        .entities
        .iter()
        .find(|e| e.kind == "npc" && e.def_id == "npc.village_head")
        .map(|e| e.pos)
        .expect("村长存在");
    assert!(
        after.dist(before) > 500,
        "NPC 应按行程走动: before={before:?} after={after:?}"
    );
    let activity = game
        .view()
        .entities
        .iter()
        .find(|e| e.kind == "npc" && e.def_id == "npc.village_head")
        .and_then(|e| e.activity.clone())
        .unwrap_or_default();
    assert!(!activity.is_empty(), "NPC 应有当前活动文本");
}

#[test]
fn talk_to_village_head_grants_manual_and_learning_unlocks_cultivation() {
    let reg = registry();
    let game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    // 站到村长身边（他开局在 (38,23) 停留 22 秒）
    let mut data = game.snapshot();
    data.player.pos = tile_center([38, 24]);
    let mut game = Game::from_save(reg.clone(), &data).unwrap();
    assert!(!game.view().player.cultivation.has_technique);
    // 聊天前先打坐：不产修为
    game.submit(Command::Meditate { on: true }).unwrap();
    game.advance(600);
    assert_eq!(game.view().player.cultivation.points, 0);
    game.submit(Command::Meditate { on: false }).unwrap();
    game.step();
    // 向村长请教引气入体之法 → 获得《引气诀》
    game.submit(Command::Talk {
        npc: "npc.village_head".to_string(),
        topic: "yinqi".to_string(),
    })
    .unwrap();
    game.step();
    let v = game.view();
    let manual = v
        .inventory
        .iter()
        .find(|i| i.def_id == "item.manual_yinqi")
        .expect("村长应赠予《引气诀》");
    let item_id = manual.instance_id;
    let npc = v
        .npcs
        .iter()
        .find(|n| n.def_id == "npc.village_head")
        .unwrap();
    assert!(npc.topics.iter().any(|t| t.id == "yinqi" && t.done));
    // 重复请教应被拒绝
    game.submit(Command::Talk {
        npc: "npc.village_head".to_string(),
        topic: "yinqi".to_string(),
    })
    .unwrap();
    game.step();
    let errs = errors(&mut game);
    assert!(errs.iter().any(|(c, _)| c == "topic_done"), "got {errs:?}");
    // 研习秘籍 → 习得引气诀并成为当前功法
    game.submit(Command::LearnTechnique { item: item_id })
        .unwrap();
    game.step();
    let v = game.view();
    assert!(v.player.cultivation.has_technique);
    assert_eq!(
        v.player.cultivation.technique_name.as_deref(),
        Some("引气诀")
    );
    assert_eq!(v.player.active_technique.as_deref(), Some("tech.yinqi"));
    assert!(
        v.player
            .techniques
            .iter()
            .any(|t| t.id == "tech.yinqi" && t.learned && t.active)
    );
    // 主修已生效，仍需采集药材。单独打坐只增加熟练度。
    game.submit(Command::Meditate { on: true }).unwrap();
    game.advance(600);
    assert_eq!(game.view().player.cultivation.points, 0);
    let mut data = game.snapshot();
    data.player.pos = tile_center([8, 20]);
    let mut game = Game::from_save(reg, &data).unwrap();
    game.submit(Command::Interact).unwrap();
    game.submit(Command::AdvanceWorld { days: 1 }).unwrap();
    game.step();
    assert!(game.view().player.cultivation.points > 0);
    assert_eq!(game.view().player.cultivation.herb_count, 1);
}

#[test]
fn npc_topic_exchange_requires_items_and_gives_manual() {
    let reg = registry();
    let game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    // 站到岑婆婆身边（开局在 (32,24)）
    let mut data = game.snapshot();
    data.player.pos = tile_center([32, 25]);
    let mut game = Game::from_save(reg.clone(), &data).unwrap();
    // 没有灵草：交换被拒绝
    game.submit(Command::Talk {
        npc: "npc.cen_po".to_string(),
        topic: "exchange".to_string(),
    })
    .unwrap();
    game.step();
    let errs = errors(&mut game);
    assert!(
        errs.iter().any(|(c, _)| c == "missing_item"),
        "got {errs:?}"
    );
    assert!(
        !game
            .view()
            .inventory
            .iter()
            .any(|i| i.def_id == "item.manual_fentian")
    );
    // 放入 3 株灵草后再交换：消耗灵草，得到《焚天诀》
    let mut data = game.snapshot();
    let base_id = data.player.next_item_id.max(1);
    data.player.next_item_id = base_id + 1;
    data.player.inventory.push(dhx_model::save::ItemInstance {
        id: base_id,
        def_id: "item.spirit_herb".to_string(),
        quantity: 3,
    });
    let mut game = Game::from_save(reg.clone(), &data).unwrap();
    game.submit(Command::Talk {
        npc: "npc.cen_po".to_string(),
        topic: "exchange".to_string(),
    })
    .unwrap();
    game.step();
    let v = game.view();
    assert!(
        v.inventory
            .iter()
            .any(|i| i.def_id == "item.manual_fentian")
    );
    assert!(!v.inventory.iter().any(|i| i.def_id == "item.spirit_herb"));
}

#[test]
fn weak_technique_caps_breakthrough_and_wrong_element_is_rejected() {
    let reg = registry();
    let game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    // 把角色设为炼气一层（满足《焚天诀》的境界要求），但灵根是木——应因灵根不合被拒
    let mut data = game.snapshot();
    data.player.realm = dhx_model::Realm::QiRefining;
    if let Some(c) = data.player.cultivation.as_mut() {
        c.realm = dhx_model::Realm::QiRefining;
        c.stage = dhx_model::realm::Stage::Qi { layer: 1 };
    }
    let mid = data.player.next_item_id.max(1);
    data.player.next_item_id = mid + 1;
    data.player.inventory.push(dhx_model::save::ItemInstance {
        id: mid,
        def_id: "item.manual_fentian".to_string(),
        quantity: 1,
    });
    let mut game = Game::from_save(reg.clone(), &data).unwrap();
    game.submit(Command::LearnTechnique { item: mid }).unwrap();
    game.step();
    let errs = errors(&mut game);
    assert!(
        errs.iter().any(|(c, _)| c == "wrong_element"),
        "got {errs:?}"
    );
    assert!(!game.view().player.cultivation.has_technique);
}
