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
    assert_eq!(report.skills, 5);
    assert_eq!(report.items, 19); // 12 equipment + 2 consumables + 4 materials + 1 spirit stone (M3)
    assert_eq!(report.enemies, 4);
    assert_eq!(report.quests, 1);
    assert_eq!(report.maps, 2);
    assert_eq!(report.digest.len(), 64);

    let equip_templates = reg
        .items()
        .iter()
        .filter(|i| i.kind == ItemKind::Equipment)
        .count();
    assert_eq!(equip_templates, 12, "M1 requires 12 equipment templates");

    let boss = reg.enemy("enemy.boss.wolf_king").unwrap();
    assert_eq!(boss.kind, EnemyKind::Boss);
    assert_eq!(boss.karma_reward, 30);

    assert!(reg.skill("skill.sword.qingyuan").is_some());
    assert!(reg.map("map.shidengdu").is_some());
    let grid = ContentRegistry::map_grid(reg.map("map.shidengdu").unwrap());
    assert_eq!(grid.len(), 30);
    assert_eq!(grid[0].len(), 40);
    assert!(grid[0][0].is_blocked());
    assert_eq!(grid[15][20], TileKind::Path);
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
fn duplicate_id_is_rejected() {
    let mut sources = BTreeMap::new();
    for name in [
        "skills.toml",
        "items.toml",
        "enemies.toml",
        "quests.toml",
        "maps.toml",
        "cultivation.toml",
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
