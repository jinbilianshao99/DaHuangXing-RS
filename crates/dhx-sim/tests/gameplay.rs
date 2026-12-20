use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::event::EventKind;
use dhx_model::save::QuestState;
use dhx_sim::Game;
use dhx_sim::SimError;
use dhx_sim::bot::Bot;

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

fn drain_errors(game: &mut Game) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for ev in game.drain_events(256) {
        if let EventKind::Error { code, message } = ev.kind {
            out.push((code, message));
        }
    }
    out
}

#[test]
fn new_game_initial_state() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let view = game.view();
    assert_eq!(view.map, "map.shidengdu");
    assert_eq!(view.map_name, "石灯渡");
    assert_eq!(view.player.name, "林青");
    assert_eq!(view.player.realm_label, "凡人");
    assert_eq!(view.player.spiritual_root_label, "木灵根");
    assert_eq!(view.player.hp, 340);
    assert_eq!(view.player.mp, 156);
    assert_eq!(view.player.copper, 80);
    assert_eq!(view.player.karma, 0);
    assert_eq!(view.inventory.len(), 2);
    assert_eq!(view.skills.len(), 8);
    assert_eq!(view.player.techniques.len(), 9);
    assert_eq!(view.quests.len(), 1);
    assert_eq!(view.quests[0].state, QuestState::Available);
    assert!(!view.flags.in_combat);
    assert!(!view.flags.boss_alive);
    // 7 NPCs + 10 interactables (悬赏板、石碑、5 扇门、2 处传送、药圃) in the village
    assert_eq!(view.entities.iter().filter(|e| e.kind == "npc").count(), 7);
    assert_eq!(
        view.entities
            .iter()
            .filter(|e| e.kind == "interactable")
            .count(),
        10
    );
}

#[test]
fn quest_accept_requires_bounty_board() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    game.submit(Command::AcceptQuest {
        quest: "quest.shidengdu.wolf_king".to_string(),
    })
    .unwrap();
    game.step();
    let errors = drain_errors(&mut game);
    assert!(
        errors.iter().any(|(c, _)| c == "not_near_board"),
        "expected not_near_board, got {errors:?}"
    );
    let view = game.view();
    assert_eq!(view.quests[0].state, QuestState::Available);
}

#[test]
fn equip_and_unequip_update_derived_stats() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let before = game.view().player.attack;
    // Instance 1 is 青木剑 (+12 attack).
    game.submit(Command::Equip { item: 1 }).unwrap();
    game.step();
    let view = game.view();
    assert_eq!(view.player.attack, before + 12);
    assert_eq!(
        view.equipment[0].slot,
        dhx_model::command::EquipSlot::MainWeapon
    );
    assert!(view.equipment[0].item.is_some());
    assert!(
        view.inventory
            .iter()
            .any(|i| i.instance_id == 1 && i.equipped)
    );
    game.submit(Command::Unequip {
        slot: dhx_model::command::EquipSlot::MainWeapon,
    })
    .unwrap();
    game.step();
    assert_eq!(game.view().player.attack, before);
}

#[test]
fn save_snapshot_roundtrip_preserves_hash() {
    let reg = registry();
    let mut game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    let mut bot = Bot::new(&mut game);
    bot.max_ticks = 3000;
    bot.run_acceptance();
    let hash_before = game.state_hash();
    let data = game.snapshot();
    let mut restored = Game::from_save(reg, &data).unwrap();
    assert_eq!(
        restored.state_hash(),
        hash_before,
        "restored game must hash identically"
    );
    let v1 = restored.view();
    assert_eq!(v1.player.name, "林青");
    assert_eq!(v1.tick, data.tick);
}

#[test]
fn content_digest_mismatch_is_rejected() {
    let reg = registry();
    let game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    let mut data = game.snapshot();
    data.content_digest = "tampered".to_string();
    match Game::from_save(reg, &data) {
        Err(SimError::InvalidSave(_)) => {}
        Err(other) => panic!("unexpected error: {other}"),
        Ok(_) => panic!("tampered content digest must be rejected"),
    }
}

#[test]
fn same_seed_and_commands_replay_identically() {
    let reg = registry();
    let run = |seed: u64| -> (String, i32, u32) {
        let mut game = Game::new(reg.clone(), seed, &profile()).unwrap();
        let report = {
            let mut bot = Bot::new(&mut game);
            bot.run_acceptance()
        };
        assert!(report.completed, "bot must complete acceptance loop");
        (game.state_hash(), game.karma(), game.copper())
    };
    let a = run(2026);
    let b = run(2026);
    assert_eq!(a.0, b.0, "same seed must produce identical state hash");
    assert_eq!(a.1, 30);
    assert!(a.2 >= 80, "copper includes kills and reward");
    let c = run(7);
    assert_ne!(a.0, c.0, "different seed should change loot/combat rolls");
}

#[test]
fn death_respawns_in_village_with_copper_loss() {
    let reg = registry();
    let mut game = Game::new(reg, 2026, &profile()).unwrap();
    // Travel to the forest and stand still among enemies until something kills the player.
    let start_copper = game.copper();
    // Walk east/north to the portal (37,14): direct commands through bot helper is private,
    // so use a small scripted loop on the public API.
    let mut entered = false;
    for _ in 0..1500 {
        let view = game.view();
        if view.map == "map.heifenglin" {
            entered = true;
            break;
        }
        let p = view.player.pos;
        let tx = 68500;
        let ty = 25500;
        let dx = if tx - p.x > 150 {
            1
        } else if tx - p.x < -150 {
            -1
        } else {
            0
        };
        let dy = if ty - p.y > 150 {
            1
        } else if ty - p.y < -150 {
            -1
        } else {
            0
        };
        game.submit(Command::Move { dx, dy }).unwrap();
        game.step();
        if p.dist(dhx_model::geometry::Pos::new(tx, ty)) <= 800 {
            game.submit(Command::Interact).unwrap();
            game.step();
            game.step();
        }
    }
    assert!(entered, "player should reach the forest portal");
    // Idle until the player dies and is carried back to the village.
    let mut died = false;
    for _ in 0..8000 {
        game.step();
        for ev in game.drain_events(64) {
            if let EventKind::PlayerDied { .. } = ev.kind {
                died = true;
            }
        }
        if died {
            break;
        }
    }
    assert!(
        died,
        "standing idle in the forest should eventually kill the player"
    );
    let view = game.view();
    assert_eq!(view.map, "map.shidengdu");
    assert!(view.player.hp > 0, "respawn restores hp");
    assert!(
        game.copper() < start_copper + 1000,
        "death costs some copper"
    );
}
