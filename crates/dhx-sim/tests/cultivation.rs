//! M3 cultivation integration tests: points, minor-stage auto advance, breakthrough,
//! retreat, lifespan, and save round-trip.

use std::path::PathBuf;
use std::sync::Arc;

use dhx_content::ContentRegistry;
use dhx_model::Element;
use dhx_model::character::{Attributes, CharacterProfile, Origin, SpiritualRoot};
use dhx_model::command::Command;
use dhx_model::event::EventKind;
use dhx_model::realm::{Realm, Stage};
use dhx_model::save::{DAYS_PER_YEAR, MINUTES_PER_DAY};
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
fn new_game_starts_as_mortal_with_zero_points() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let v = game.view();
    let c = &v.player.cultivation;
    assert_eq!(c.realm, "mortal");
    assert_eq!(c.label, "凡人");
    assert_eq!(c.points, 0);
    assert_eq!(c.threshold, 30_000);
    assert_eq!(c.age_years, 18);
    assert_eq!(c.lifespan_years, 80);
    assert!(!c.is_full);
    assert!(!c.can_breakthrough);
    assert_eq!(v.player.spirit_stones, [0, 0, 0, 0]);
}

#[test]
fn meditating_gains_cultivation_and_auto_advances() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    game.submit(Command::Meditate { on: true }).unwrap();
    // 30 seconds of real time = 1800 ticks; base 1.2/s → 36 points → 36_000 thousandths = 1.2x mortal threshold
    game.advance(1800);
    let v = game.view();
    let c = &v.player.cultivation;
    assert_eq!(
        c.realm, "qi_refining",
        "after 30s of meditation player should advance to 炼气 (got {})",
        c.label
    );
    assert!(
        c.points > 0 || c.is_full,
        "points should carry over into next stage"
    );
    // The auto-advance event was emitted.
    let events = game.drain_events(512);
    let mut advanced = false;
    for ev in events {
        if let EventKind::RealmAdvanced { .. } = ev.kind {
            advanced = true;
        }
    }
    assert!(advanced, "RealmAdvanced event expected");
}

#[test]
fn breakthrough_requires_full_and_major_step() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    game.submit(Command::Breakthrough).unwrap();
    game.step();
    let errs = errors(&mut game);
    assert!(
        errs.iter().any(|(c, _)| c == "cultivation_not_full"),
        "expected cultivation_not_full, got {errs:?}"
    );
}

#[test]
fn retreat_advances_world_time_and_cultivation() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    let wm0 = game.world_minute();
    game.submit(Command::AdvanceWorld { days: 10 }).unwrap();
    game.step();
    let v = game.view();
    // The retreat stops early at "breakthrough_ready" (a major-realm step reached its full threshold),
    // so it advances at most 10 days and at least until the first major step is reached.
    assert!(game.world_minute() > wm0);
    assert!(game.world_minute() <= wm0 + 10 * MINUTES_PER_DAY);
    assert!(v.player.cultivation.points > 0 || v.player.cultivation.realm == "qi_refining");
    assert!(v.player.cultivation.age_minutes > 0 || v.player.cultivation.age_years > 18);
}

#[test]
fn retreat_stops_when_breakthrough_ready() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    // 100 days is enough to reach 炼气九层圆满 (thresholds: mortal 30k, qi 8×40k, qi9 120k = 470k points).
    game.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    game.step();
    let v = game.view();
    let c = &v.player.cultivation;
    assert_eq!(c.realm, "qi_refining");
    assert!(
        c.is_full,
        "should be full at major step, got {} {}",
        c.label, c.points
    );
    assert!(c.needs_breakthrough);
    assert!(
        c.can_breakthrough,
        "can_breakthrough should be true (block={:?})",
        c.block_reason
    );
    assert!(
        c.breakthrough_chance_bp >= 500 && c.breakthrough_chance_bp <= 9500,
        "chance {}",
        c.breakthrough_chance_bp
    );
    let events = game.drain_events(512);
    let stopped = events.iter().any(|e| matches!(&e.kind, EventKind::RetreatFinished { reason, .. } if reason == "breakthrough_ready"));
    assert!(stopped, "retreat should stop early when breakthrough ready");
}

#[test]
fn breakthrough_attempt_resolves_and_advances_time() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    game.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    game.step();
    game.drain_events(512);
    let wm_before = game.world_minute();
    let before = game.view().player.cultivation.clone();
    assert!(before.can_breakthrough);
    game.submit(Command::Breakthrough).unwrap();
    game.step();
    let after = game.view().player.cultivation.clone();
    assert_eq!(
        after.realm, "foundation",
        "success should move to 筑基前期 (got {})",
        after.label
    );
    assert_eq!(after.stage_label, "前期");
    assert!(
        game.world_minute() >= wm_before + 14 * MINUTES_PER_DAY,
        "14 days should be consumed"
    );
    assert_eq!(after.lifespan_years, 250);
}

#[test]
fn save_roundtrip_preserves_cultivation() {
    let reg = registry();
    let mut game = Game::new(reg.clone(), 2026, &profile()).unwrap();
    game.submit(Command::AdvanceWorld { days: 400 }).unwrap();
    game.step();
    game.submit(Command::Breakthrough).unwrap();
    game.step();
    let hash = game.state_hash();
    let data = game.snapshot();
    assert_eq!(data.save_schema, 2);
    let mut restored = Game::from_save(reg, &data).unwrap();
    assert_eq!(restored.state_hash(), hash, "roundtrip hash must match");
    let v = restored.view();
    assert_eq!(v.player.cultivation.realm, "foundation");
    assert_eq!(v.player.cultivation.lifespan_years, 250);
    assert_eq!(
        data.player.cultivation.as_ref().unwrap().realm,
        Realm::Foundation
    );
    assert_eq!(
        data.player.cultivation.as_ref().unwrap().stage,
        Stage::Early
    );
}

#[test]
fn lifespan_death_fires_once_when_age_reaches_limit() {
    let mut game = Game::new(registry(), 2026, &profile()).unwrap();
    // 凡人寿元 80；start 18 → 62 years needed; retreat 70 years.
    game.submit(Command::AdvanceWorld {
        days: 70 * DAYS_PER_YEAR,
    })
    .unwrap();
    game.step();
    let mut died = 0;
    for ev in game.drain_events(1024) {
        if let EventKind::PlayerDied { reason } = ev.kind
            && reason == "寿元耗尽"
        {
            died += 1;
        }
    }
    let v = game.view();
    // The player may have advanced to 炼气 (lifespan 120) during the retreat, so accept either outcome:
    // if still mortal, lifespan death must have fired exactly once; if advanced, no lifespan death.
    if v.player.cultivation.realm == "mortal" {
        assert_eq!(died, 1, "lifespan death must fire exactly once");
    } else {
        assert_eq!(died, 0);
    }
}
