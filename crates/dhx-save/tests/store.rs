use std::fs;
use std::path::PathBuf;

use dhx_model::Element;
use dhx_model::character::{Attributes, Origin, SpiritualRoot};
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::realm::Realm;
use dhx_model::save::{
    Calendar, DropSave, Equipment, ItemInstance, PlayerSave, QuestSave, QuestState,
    SAVE_SCHEMA_VERSION, SaveData,
};
use dhx_save::{SLOT_COUNT, SaveError, SaveStore};

fn sample(tick: u64, copper: u32) -> SaveData {
    SaveData {
        save_schema: SAVE_SCHEMA_VERSION,
        game_version: "0.1.0".to_string(),
        content_digest: "digest-abc".to_string(),
        world_seed: 2026,
        tick,
        world_minute: 480 + tick,
        calendar: Calendar::from_world_minute(480 + tick),
        player: PlayerSave {
            name: "林青".to_string(),
            origin: Origin::CultivationClan,
            age: 18,
            spiritual_root: SpiritualRoot::Single {
                element: Element::Wood,
            },
            attributes: Attributes::balanced(),
            realm: Realm::Mortal,
            cultivation: Some(dhx_model::cultivation::Cultivation::new(18)),
            spirit_stones: [0; 4],
            copper,
            karma: 30,
            sin: 0,
            hp: 300,
            mp: 150,
            shield: 0,
            map: "map.shidengdu".to_string(),
            pos: Pos::new(20500, 15500),
            facing: Vec2::new(0, 1000),
            inventory: vec![ItemInstance {
                id: 1,
                def_id: "item.iron_sword".to_string(),
                quantity: 1,
            }],
            equipment: Equipment {
                main_weapon: Some(1),
                ..Equipment::default()
            },
            next_item_id: 2,
            learned_techniques: vec!["tech.yinqi".to_string()],
            active_technique: Some("tech.yinqi".to_string()),
            topic_flags: vec![],
            craft_job: None,
            technique_proficiency: std::collections::BTreeMap::new(),
        },
        quests: vec![QuestSave {
            id: "quest.shidengdu.wolf_king".to_string(),
            state: QuestState::Claimed,
            progress: vec![1],
        }],
        dead_enemies: vec![1001, 2001],
        drops: vec![DropSave {
            id: 100050,
            map: "map.heifenglin".to_string(),
            item_def: "item.wolf_pelt".to_string(),
            quantity: 1,
            pos: Pos::new(19000, 18000),
        }],
        next_entity_id: 100051,
        next_event_id: 42,
        karma_ledger: vec![],
        village: None,
        sects: Default::default(),
        harvest_until: Default::default(),
        npcs: vec![],
    }
}

fn temp_root(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dhx-save-test-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn save_and_load_roundtrip() {
    let root = temp_root("roundtrip");
    let store = SaveStore::new(&root);
    let data = sample(120, 200);
    let outcome = store.save(1, &data).unwrap();
    assert_eq!(outcome.generation, 1);
    let loaded = store.load(1).unwrap();
    assert!(!loaded.used_fallback);
    assert_eq!(loaded.data, data);
    assert_eq!(loaded.manifest.generation, 1);
    assert_eq!(loaded.manifest.hash, outcome.hash);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn slots_are_independent_and_invalid_slots_rejected() {
    let root = temp_root("slots");
    let store = SaveStore::new(&root);
    for slot in 1..=SLOT_COUNT {
        store
            .save(slot, &sample(slot as u64 * 10, 100 * u32::from(slot)))
            .unwrap();
    }
    for slot in 1..=SLOT_COUNT {
        let loaded = store.load(slot).unwrap();
        assert_eq!(loaded.data.tick, u64::from(slot) * 10);
        assert_eq!(loaded.data.player.copper, 100 * u32::from(slot));
    }
    assert_eq!(
        store.save(0, &sample(0, 0)).unwrap_err(),
        SaveError::InvalidSlot(0)
    );
    assert_eq!(
        store.save(4, &sample(0, 0)).unwrap_err(),
        SaveError::InvalidSlot(4)
    );
    assert!(matches!(store.load(4), Err(SaveError::InvalidSlot(4))));
    let list = store.list();
    assert_eq!(list.len(), 3);
    assert!(list.iter().all(|s| s.exists && !s.corrupt));
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn corrupt_latest_payload_falls_back_to_previous_generation() {
    let root = temp_root("fallback");
    let store = SaveStore::new(&root);
    let first = sample(100, 111);
    let second = sample(200, 222);
    store.save(1, &first).unwrap();
    store.save(1, &second).unwrap();
    // Both generations are kept; corrupt the newest payload.
    let payload = store
        .slot_dir(1)
        .join("generations")
        .join("2")
        .join("world.json");
    fs::write(&payload, b"{\"corrupted\": true}").unwrap();
    let loaded = store.load(1).unwrap();
    assert!(loaded.used_fallback);
    assert_eq!(loaded.data, first);
    assert_eq!(loaded.manifest.generation, 1);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn corrupt_manifest_falls_back_to_prev_manifest() {
    let root = temp_root("manifest");
    let store = SaveStore::new(&root);
    let first = sample(10, 10);
    store.save(2, &first).unwrap();
    store.save(2, &sample(20, 20)).unwrap();
    let manifest = store.slot_dir(2).join("manifest.json");
    fs::write(&manifest, b"not json at all").unwrap();
    let loaded = store.load(2).unwrap();
    assert!(loaded.used_fallback);
    assert_eq!(loaded.data, first);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn both_generations_corrupt_returns_error_without_overwriting() {
    let root = temp_root("bothcorrupt");
    let store = SaveStore::new(&root);
    store.save(3, &sample(1, 1)).unwrap();
    store.save(3, &sample(2, 2)).unwrap();
    for g in ["1", "2"] {
        let p = store
            .slot_dir(3)
            .join("generations")
            .join(g)
            .join("world.json");
        fs::write(&p, b"broken").unwrap();
    }
    let err = store.load(3).unwrap_err();
    assert!(matches!(err, SaveError::AllGenerationsCorrupt(_)));
    // Original files still present (no destructive overwrite).
    assert!(
        store
            .slot_dir(3)
            .join("generations")
            .join("2")
            .join("world.json")
            .exists()
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn inspect_verifies_payload_and_missing_slot_errors() {
    let root = temp_root("digest");
    let store = SaveStore::new(&root);
    store.save(1, &sample(5, 5)).unwrap();
    let inspect = store.inspect(1).unwrap();
    assert!(inspect.payload_verified);
    assert_eq!(inspect.generations, vec![1]);
    assert!(matches!(store.load(2).unwrap_err(), SaveError::NotFound(2)));
    let _ = fs::remove_dir_all(&root);
}
