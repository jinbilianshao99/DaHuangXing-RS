//! dhx-godot: GDExtension bridge that exposes `GameSession` to Godot.
//!
//! The bridge is deliberately thin: every method takes/returns JSON strings so
//! GDScript never needs to know Rust types. All game rules stay in `dhx-sim`.

use std::path::PathBuf;
use std::sync::Arc;

use godot::classes::RefCounted;
use godot::prelude::*;
use serde_json::json;

use dhx_content::ContentRegistry;
use dhx_model::character::CharacterProfile;
use dhx_model::command::Command;
use dhx_model::save::SaveData;
use dhx_save::SaveStore;
use dhx_sim::Game;

const BRIDGE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// godot 0.5 converts `&str` into GString, not owned String.
fn gs(s: String) -> GString {
    GString::from(s.as_str())
}

fn ok_view(view: &dhx_model::view::ViewSnapshot) -> String {
    json!({ "ok": true, "view": view }).to_string()
}

fn err(code: &str, message: impl Into<String>) -> String {
    json!({ "ok": false, "error": { "code": code, "message": message.into() } }).to_string()
}

/// `GameSession` is the single object Godot scripts talk to.
#[derive(GodotClass)]
#[class(base=RefCounted)]
struct GameSession {
    base: Base<RefCounted>,
    registry: Option<Arc<ContentRegistry>>,
    saves_root: Option<PathBuf>,
    game: Option<Game>,
}

#[godot_api]
impl GameSession {
    #[func]
    fn version(&self) -> GString {
        GString::from(BRIDGE_VERSION)
    }

    /// Load content definitions and remember where saves live.
    /// Returns `{"ok":true,"digest":"...","report":{...}}` or an error object.
    #[func]
    fn setup(&mut self, data_dir: GString, saves_root: GString) -> GString {
        let data_path = PathBuf::from(data_dir.to_string());
        match ContentRegistry::load_dir(&data_path) {
            Ok(reg) => {
                let report = reg.report();
                let digest = reg.digest.clone();
                self.registry = Some(Arc::new(reg));
                self.saves_root = Some(PathBuf::from(saves_root.to_string()));
                gs(json!({
                    "ok": true,
                    "digest": digest,
                    "report": {
                        "skills": report.skills,
                        "items": report.items,
                        "enemies": report.enemies,
                        "quests": report.quests,
                        "maps": report.maps,
                        "recipes": report.recipes,
                    }
                })
                .to_string())
            }
            Err(e) => gs(err("content_error", e.to_string())),
        }
    }

    /// Character creation options for the UI (origins, attribute bounds).
    #[func]
    fn creation_options(&self) -> GString {
        gs(serde_json::to_string(&dhx_model::view::origin_options())
            .unwrap_or_else(|_| "{}".into()))
    }

    /// Start a new game. `profile_json` is a `CharacterProfile` JSON object.
    #[func]
    fn new_game(&mut self, seed: i64, profile_json: GString) -> GString {
        let Some(reg) = self.registry.clone() else {
            return gs(err("not_ready", "请先调用 setup(data_dir, saves_root)"));
        };
        let profile: CharacterProfile = match serde_json::from_str(&profile_json.to_string()) {
            Ok(p) => p,
            Err(e) => return gs(err("invalid_profile", format!("人物档案解析失败: {e}"))),
        };
        match Game::new(reg, seed as u64, &profile) {
            Ok(game) => {
                let view = {
                    let mut g = game;
                    let v = g.view();
                    self.game = Some(g);
                    v
                };
                gs(ok_view(&view))
            }
            Err(e) => gs(err(e.code(), e.to_string())),
        }
    }

    /// Load a slot (1..=3) into a fresh session.
    #[func]
    fn load_game(&mut self, slot: i32) -> GString {
        let Some(reg) = self.registry.clone() else {
            return gs(err("not_ready", "请先调用 setup"));
        };
        let Some(root) = self.saves_root.clone() else {
            return gs(err("not_ready", "存档目录未设置"));
        };
        let Ok(slot_u8) = u8::try_from(slot) else {
            return gs(err("invalid_slot", "槽位非法"));
        };
        let store = SaveStore::new(root);
        match store.load(slot_u8) {
            Ok(loaded) if !Game::accepts_content(&reg, &loaded.data) => {
                let e = dhx_save::SaveError::ContentDigestMismatch;
                gs(err(e.code(), e.to_string()))
            }
            Ok(loaded) => match Game::from_save(reg, &loaded.data) {
                Ok(mut game) => {
                    let view = game.view();
                    self.game = Some(game);
                    gs(json!({ "ok": true, "view": view, "used_fallback": loaded.used_fallback, "generation": loaded.manifest.generation })
                        .to_string())
                }
                Err(e) => gs(err(e.code(), e.to_string())),
            },
            Err(e) => gs(err(e.code(), e.to_string())),
        }
    }

    /// Queue a command JSON object, e.g. `{"type":"move","dx":1,"dy":0}`.
    #[func]
    fn enqueue_command(&mut self, cmd_json: GString) -> GString {
        let Some(game) = self.game.as_mut() else {
            return gs(err("no_game", "尚未开始游戏"));
        };
        let cmd: Command = match serde_json::from_str(&cmd_json.to_string()) {
            Ok(c) => c,
            Err(e) => return gs(err("invalid_command", format!("命令解析失败: {e}"))),
        };
        match game.submit(cmd) {
            Ok(()) => gs(json!({ "ok": true }).to_string()),
            Err(e) => gs(err(e.code(), e.to_string())),
        }
    }

    /// Advance the simulation by real elapsed seconds (fixed 60 Hz ticks internally).
    /// Returns the number of logic ticks executed.
    #[func]
    fn step(&mut self, delta: f64) -> i32 {
        match self.game.as_mut() {
            Some(game) => game.advance_realtime(delta) as i32,
            None => 0,
        }
    }

    /// Full read-only view snapshot as JSON.
    #[func]
    fn get_view(&mut self) -> GString {
        match self.game.as_mut() {
            Some(game) => gs(serde_json::to_string(&game.view()).unwrap_or_else(|_| "{}".into())),
            None => GString::from("{}"),
        }
    }

    /// On-demand local residents, plans and recent transactions for the journal.
    #[func]
    fn get_village(&mut self) -> GString {
        match self.game.as_mut() {
            Some(game) => {
                gs(serde_json::to_string(&game.village_view()).unwrap_or_else(|_| "{}".into()))
            }
            None => GString::from("{}"),
        }
    }

    #[func]
    fn get_sects(&self) -> GString {
        self.game
            .as_ref()
            .map(|g| gs(serde_json::to_string(&g.sect_view()).unwrap_or_default()))
            .unwrap_or_default()
    }

    /// Terrain snapshot (sent to the renderer when the map changes).
    #[func]
    fn get_map(&self) -> GString {
        match self.game.as_ref() {
            Some(game) => {
                gs(serde_json::to_string(&game.map_view()).unwrap_or_else(|_| "{}".into()))
            }
            None => GString::from("{}"),
        }
    }

    /// Drain up to `max` domain events (JSON array).
    #[func]
    fn drain_events(&mut self, max: i32) -> GString {
        let limit = usize::try_from(max.max(0)).unwrap_or(0);
        match self.game.as_mut() {
            Some(game) => gs(
                serde_json::to_string(&game.drain_events(limit)).unwrap_or_else(|_| "[]".into())
            ),
            None => GString::from("[]"),
        }
    }

    /// Save the current game into `slot` (1..=3).
    #[func]
    fn request_save(&mut self, slot: i32) -> GString {
        let Some(root) = self.saves_root.clone() else {
            return gs(err("not_ready", "存档目录未设置"));
        };
        let Ok(slot_u8) = u8::try_from(slot) else {
            return gs(err("invalid_slot", "槽位非法"));
        };
        let Some(game) = self.game.as_ref() else {
            return gs(err("no_game", "尚未开始游戏"));
        };
        let data: SaveData = game.snapshot();
        let store = SaveStore::new(root);
        match store.save(slot_u8, &data) {
            Ok(outcome) => gs(json!({
                "ok": true,
                "slot": outcome.slot,
                "generation": outcome.generation,
                "hash": outcome.hash,
                "payload_len": outcome.payload_len,
            })
            .to_string()),
            Err(e) => gs(err(e.code(), e.to_string())),
        }
    }

    /// List the three save slots (metadata only).
    #[func]
    fn list_slots(&self) -> GString {
        let Some(root) = self.saves_root.clone() else {
            return gs(json!([]).to_string());
        };
        let store = SaveStore::new(root);
        gs(serde_json::to_string(&store.list()).unwrap_or_else(|_| "[]".into()))
    }

    /// Inspect one slot without loading it (verifies payload checksum).
    #[func]
    fn inspect_slot(&self, slot: i32) -> GString {
        let Some(root) = self.saves_root.clone() else {
            return gs(err("not_ready", "存档目录未设置"));
        };
        let Ok(slot_u8) = u8::try_from(slot) else {
            return gs(err("invalid_slot", "槽位非法"));
        };
        let store = SaveStore::new(root);
        match store.inspect(slot_u8) {
            Ok(info) => gs(
                serde_json::to_string(&json!({ "ok": true, "inspect": info }))
                    .unwrap_or_else(|_| "{}".into()),
            ),
            Err(e) => gs(err(e.code(), e.to_string())),
        }
    }

    #[func]
    fn is_loaded(&self) -> bool {
        self.game.is_some()
    }

    /// Current authoritative state hash (diagnostics / replay).
    #[func]
    fn state_hash(&self) -> GString {
        match self.game.as_ref() {
            Some(game) => GString::from(game.state_hash().as_str()),
            None => GString::from(""),
        }
    }

    #[func]
    fn shutdown(&mut self) {
        self.game = None;
    }
}

#[godot_api]
impl IRefCounted for GameSession {
    fn init(base: Base<RefCounted>) -> Self {
        Self {
            base,
            registry: None,
            saves_root: None,
            game: None,
        }
    }
}

struct DhxExtension;

#[gdextension]
unsafe impl ExtensionLibrary for DhxExtension {}
