use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_sim::Game;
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

#[test]
fn m1_acceptance_loop_headless() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let report = {
        let mut bot = Bot::new(&mut game);
        if std::env::var("DHX_TRACE").is_ok() {
            bot.max_ticks = 12000;
        }
        bot.run_acceptance()
    };
    println!("{report:#?}");
    if std::env::var("DHX_TRACE").is_err() {
        assert!(report.boss_defeated, "boss should be defeated");
        assert!(report.quest_claimed, "quest should be claimed");
        assert!(report.karma >= 30, "boss kill grants 30 karma");
        assert!(
            !report.equipped.is_empty(),
            "looted equipment should be equipped"
        );
        assert!(report.completed, "acceptance loop must complete");
    }
}
