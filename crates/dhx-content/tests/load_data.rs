use std::collections::BTreeMap;
use std::path::PathBuf;

use dhx_content::{ContentError, ContentRegistry, EnemyKind, ItemKind, TileKind};

fn data_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data")
}

#[test]
fn real_data_loads_and_validates() {
    let reg = ContentRegistry::load_dir(&data_dir()).expect("data must validate");
    let report = reg.report();
    assert_eq!(report.skills, 8);
    assert_eq!(report.items, 33); // 14 equipment + 3 consumables + 7 materials (incl. spirit stone) + 9 manuals
    assert_eq!(report.enemies, 10);
    assert_eq!(report.quests, 1);
    assert_eq!(report.maps, 12); // 石灯渡 + 黑风林 + 雾汀谷 + 四座山门 + 5 间可进入的房屋
    assert_eq!(report.recipes, 5, "v0.6.0 三个丹方 + 两个炼器配方");
    assert_eq!(reg.techniques().len(), 9);
    use dhx_content::types::{StationKind, UseEffect};
    assert_eq!(
        reg.recipe("recipe.ember_elixir").unwrap().station,
        StationKind::AlchemyFurnace
    );
    assert_eq!(
        reg.recipe("recipe.golem_plate").unwrap().station,
        StationKind::Forge
    );
    assert!(matches!(
        reg.item("item.ember_elixir").unwrap().use_effect,
        Some(UseEffect::RestoreBoth { hp: 70, mp: 70 })
    ));
    assert_eq!(
        reg.item("item.ember_robe").unwrap().kind,
        ItemKind::Equipment
    );
    assert_eq!(reg.item("item.golem_plate").unwrap().bonuses.defense, 12);
    assert_eq!(
        reg.map("map.interior.herb")
            .unwrap()
            .interactables
            .iter()
            .filter(|i| i.kind == "alchemy_furnace")
            .count(),
        1
    );
    assert_eq!(
        reg.map("map.interior.forge")
            .unwrap()
            .interactables
            .iter()
            .filter(|i| i.kind == "forge")
            .count(),
        1
    );
    assert_eq!(
        reg.technique("tech.changchun").unwrap().max_realm.id(),
        "foundation"
    );
    let manual = reg.item("item.manual_yinqi").unwrap();
    assert_eq!(manual.kind, ItemKind::Manual);
    assert_eq!(manual.teaches.as_deref(), Some("tech.yinqi"));
    assert_eq!(report.digest.len(), 64);

    let equip_templates = reg
        .items()
        .iter()
        .filter(|i| i.kind == ItemKind::Equipment)
        .count();
    assert_eq!(
        equip_templates, 14,
        "v0.5.0 的 12 件 + v0.6.0 赤羽法衣、傀心玄甲"
    );

    let boss = reg.enemy("enemy.boss.wolf_king").unwrap();
    assert_eq!(boss.kind, EnemyKind::Boss);
    assert_eq!(boss.karma_reward, 30);
    // v0.5.0：赤焰妖狐（火·远程灼烧）与玄铁残傀（金·高防近战）补齐敌方五行。
    let fox = reg.enemy("enemy.ember_fox").expect("赤焰妖狐定义存在");
    assert_eq!(fox.element, dhx_model::Element::Fire);
    assert_eq!(fox.kind, EnemyKind::Ranged);
    assert!(fox.status.is_some());
    let golem = reg.enemy("enemy.iron_golem").expect("玄铁残傀定义存在");
    assert_eq!(golem.element, dhx_model::Element::Metal);
    assert!(golem.defense >= 20);
    let enemy_elements: std::collections::HashSet<_> =
        reg.enemies().iter().map(|e| e.element).collect();
    assert_eq!(enemy_elements.len(), 5, "敌人应覆盖金木水火土五行");
    let forest_enemies = reg.map("map.heifenglin").unwrap().enemies.len();
    assert_eq!(forest_enemies, 17, "黑风林 15 原有敌人 + 2 只可选五行异兽");
    // 主修战斗被动已写入数据：引气诀灵力上限、长春功治疗、焚天诀火伤、金刚诀护盾。
    assert_eq!(reg.technique("tech.yinqi").unwrap().combat.max_mp, 20);
    assert_eq!(
        reg.technique("tech.changchun")
            .unwrap()
            .combat
            .heal_bonus_bp,
        3000
    );
    assert_eq!(
        reg.technique("tech.fentian")
            .unwrap()
            .combat
            .element_damage_bp,
        2000
    );
    assert_eq!(
        reg.technique("tech.jingang")
            .unwrap()
            .combat
            .shield_bonus_bp,
        2000
    );

    assert!(reg.skill("skill.sword.qingyuan").is_some());
    // M2：新增直线剑气、回春、玄水寒潮三种组件实例，覆盖五种元素（土为灵盾）。
    use dhx_content::types::SkillEffect;
    assert!(matches!(
        reg.skill("skill.metal.gengjin").unwrap().effect,
        SkillEffect::Beam { .. }
    ));
    assert!(matches!(
        reg.skill("skill.wood.rejuvenation").unwrap().effect,
        SkillEffect::Heal { .. }
    ));
    let elements: std::collections::HashSet<_> =
        reg.skills().iter().filter_map(|s| s.element).collect();
    assert_eq!(elements.len(), 5, "八个技能应覆盖金木水火土五行");
    assert!(reg.map("map.shidengdu").is_some());
    let grid = ContentRegistry::map_grid(reg.map("map.shidengdu").unwrap());
    assert_eq!(grid.len(), 52);
    assert_eq!(grid[0].len(), 72);
    assert!(grid[0][0].is_blocked());
    assert_eq!(grid[23][33], TileKind::StoneFloor);
    // 村庄里至少有 6 个 door 交互物，且每个 door 都有目标地图
    let village = reg.map("map.shidengdu").unwrap();
    assert_eq!(village.npcs.len(), 7);
    let doors = village
        .interactables
        .iter()
        .filter(|i| i.kind == "door")
        .count();
    assert_eq!(doors, 5);
    // NPC 有行程与话题
    assert!(village.npcs.iter().any(|n| {
        n.id == "npc.village_head"
            && n.routine.len() >= 2
            && n.topics
                .iter()
                .any(|t| t.id == "yinqi" && t.give_item.as_deref() == Some("item.manual_yinqi"))
    }));
    let head_home = reg.map("map.interior.head").unwrap();
    assert_eq!(head_home.name, "村长家");
    let hg = ContentRegistry::map_grid(head_home);
    assert!(hg.iter().flatten().any(|k| *k == TileKind::Bed));
    assert!(hg.iter().flatten().any(|k| *k == TileKind::Bookshelf));
    let forest = reg.map("map.heifenglin").unwrap();
    assert_eq!(forest.width, 84);
    assert_eq!(forest.height, 60);
    assert!(
        forest.enemies.len() >= 14,
        "黑风林应有足够敌人，实际 {}",
        forest.enemies.len()
    );
}

#[test]
fn digest_is_stable_and_sensitive_to_content() {
    let a = ContentRegistry::load_dir(&data_dir()).unwrap();
    let b = ContentRegistry::load_dir(&data_dir()).unwrap();
    assert_eq!(a.digest, b.digest);

    let mut sources = BTreeMap::new();
    for name in [
        "skills.toml",
        "items.toml",
        "enemies.toml",
        "quests.toml",
        "maps.toml",
        "cultivation.toml",
        "techniques.toml",
        "recipes.toml",
    ] {
        sources.insert(
            name.to_string(),
            std::fs::read_to_string(data_dir().join(name)).unwrap(),
        );
    }
    let mut changed = sources.clone();
    changed.insert(
        "quests.toml".to_string(),
        sources["quests.toml"].replace("copper = 120", "copper = 121"),
    );
    let c = ContentRegistry::from_sources(&changed).unwrap();
    assert_ne!(a.digest, c.digest);
}

#[test]
fn duplicate_npc_across_maps_is_rejected() {
    let mut sources: BTreeMap<_, _> = std::fs::read_dir(data_dir())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|p| p.extension().is_some_and(|ext| ext == "toml"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(p).unwrap(),
            )
        })
        .collect();
    let maps = sources.get_mut("maps.toml").unwrap();
    *maps = maps.replace("npc.innkeeper", "npc.cen_po");
    let err = ContentRegistry::from_sources(&sources).unwrap_err();
    assert!(err.to_string().contains("跨地图重复：npc.cen_po"));
}

#[test]
fn duplicate_id_is_rejected() {
    let mut sources = BTreeMap::new();
    for name in [
        "skills.toml",
        "items.toml",
        "enemies.toml",
        "quests.toml",
        "maps.toml",
        "cultivation.toml",
        "techniques.toml",
        "recipes.toml",
    ] {
        sources.insert(
            name.to_string(),
            std::fs::read_to_string(data_dir().join(name)).unwrap(),
        );
    }
    let items = sources["items.toml"].replace("item.iron_sword", "item.blade_rusty");
    sources.insert("items.toml".to_string(), items);
    let err = ContentRegistry::from_sources(&sources).unwrap_err();
    match err {
        ContentError::Validation(msg) => assert!(msg.contains("重复")),
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn missing_reference_is_rejected() {
    let mut sources = BTreeMap::new();
    for name in [
        "skills.toml",
        "items.toml",
        "enemies.toml",
        "quests.toml",
        "maps.toml",
        "cultivation.toml",
        "techniques.toml",
        "recipes.toml",
    ] {
        sources.insert(
            name.to_string(),
            std::fs::read_to_string(data_dir().join(name)).unwrap(),
        );
    }
    let enemies = sources["enemies.toml"].replace("item.wolf_king_core", "item.not_exists");
    sources.insert("enemies.toml".to_string(), enemies);
    let err = ContentRegistry::from_sources(&sources).unwrap_err();
    match err {
        ContentError::Validation(msg) => assert!(msg.contains("未知物品")),
        other => panic!("unexpected error: {other}"),
    }
}
