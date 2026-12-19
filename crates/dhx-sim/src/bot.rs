//! Scripted player that drives the real command API through the M1 acceptance loop:
//! accept bounty -> travel -> fight -> loot/equip -> boss (30 karma) -> claim.
//!
//! It only uses the public `Game` API (submit/step/view/events), so it exercises
//! the same path as a human player and can be replayed deterministically.

use dhx_model::command::{Command, EquipSlot};
use dhx_model::event::EventKind;
use dhx_model::geometry::Pos;
use dhx_model::save::QuestState;
use dhx_model::view::{EntityView, InventoryItemView, ViewSnapshot};

use crate::game::Game;

pub const QUEST_ID: &str = "quest.shidengdu.wolf_king";

#[derive(Debug, Clone, Default)]
pub struct BotReport {
    pub ticks: u64,
    pub picked: Vec<String>,
    pub equipped: Vec<String>,
    pub boss_defeated: bool,
    pub quest_claimed: bool,
    pub karma: i32,
    pub copper: u32,
    pub deaths: u32,
    pub completed: bool,
    pub log: Vec<String>,
    /// Rolling trace of the most recent non-damage events (debug aid).
    pub recent: Vec<String>,
    pub kills: Vec<String>,
    pub damage_taken: i32,
}

fn tile_center(tile: [i32; 2]) -> Pos {
    Pos::new(tile[0] * 1000 + 500, tile[1] * 1000 + 500)
}

fn item_score(item: &InventoryItemView) -> i32 {
    item.bonuses.attack * 5
        + item.bonuses.defense * 4
        + item.bonuses.max_hp / 4
        + item.bonuses.max_mp / 4
        + item.bonuses.move_speed * 2
        + item.bonuses.crit_bp / 50
}

fn sign(v: i32, deadzone: i32) -> i8 {
    if v > deadzone {
        1
    } else if v < -deadzone {
        -1
    } else {
        0
    }
}

pub struct Bot<'a> {
    game: &'a mut Game,
    pub report: BotReport,
    pub max_ticks: u64,
}

impl<'a> Bot<'a> {
    pub fn new(game: &'a mut Game) -> Self {
        Self {
            game,
            report: BotReport::default(),
            max_ticks: 90_000,
        }
    }

    fn budget_left(&self) -> bool {
        self.report.ticks < self.max_ticks
    }

    fn log(&mut self, msg: impl Into<String>) {
        self.report.log.push(msg.into());
    }

    fn step(&mut self) {
        self.game.step();
        self.report.ticks += 1;
        let events = self.game.drain_events(256);
        for ev in events {
            match ev.kind {
                EventKind::ItemPicked { name, .. } => self.report.picked.push(name),
                EventKind::ItemEquipped { name, .. } => self.report.equipped.push(name),
                EventKind::Death { is_boss, name, .. } if is_boss => {
                    self.report.boss_defeated = true;
                    self.report.log.push(format!("击败首领 {name}"));
                }
                EventKind::QuestClaimed { name, .. } => {
                    self.report.quest_claimed = true;
                    self.report.log.push(format!("领奖 {name}"));
                }
                EventKind::Error { code, message } => {
                    if code != "no_effect" && code != "on_cooldown" && code != "busy" {
                        self.report.log.push(format!("error[{code}]: {message}"));
                    }
                }
                EventKind::Death { name, .. } => self.report.kills.push(name),
                EventKind::Damage {
                    target,
                    amount,
                    absorbed,
                    source,
                    ..
                } => {
                    if target == 1 {
                        self.report.damage_taken += amount + absorbed;
                        if self.report.recent.len() >= 60 {
                            self.report.recent.remove(0);
                        }
                        self.report.recent.push(format!(
                            "t{} 受伤 -{} (盾{} ) 来源{}",
                            ev.tick, amount, absorbed, source
                        ));
                    }
                }
                EventKind::PlayerDied { .. } => {
                    self.report.deaths += 1;
                    if self.report.recent.len() >= 60 {
                        self.report.recent.remove(0);
                    }
                    self.report.recent.push(format!("t{} 玩家重伤", ev.tick));
                }
                EventKind::MapChanged { map, .. } => {
                    if self.report.recent.len() >= 60 {
                        self.report.recent.remove(0);
                    }
                    self.report.recent.push(format!("t{} 进入 {map}", ev.tick));
                }
                EventKind::QuestCompleted { name, .. } => {
                    if self.report.recent.len() >= 60 {
                        self.report.recent.remove(0);
                    }
                    self.report
                        .recent
                        .push(format!("t{} 任务完成 {name}", ev.tick));
                }
                _ => {}
            }
        }
    }

    fn submit(&mut self, cmd: Command) {
        let _ = self.game.submit(cmd);
    }

    fn move_towards(&mut self, target: Pos, stop: i64, max_ticks: u32) -> bool {
        let start_map = self.game.current_map();
        let mut last_pos = self.game.player_pos().unwrap_or_default();
        let mut stuck = 0u32;
        for tick in 0..max_ticks {
            if !self.budget_left() {
                return false;
            }
            let view = self.game.view();
            if view.map != start_map {
                self.submit(Command::Move { dx: 0, dy: 0 });
                return true;
            }
            let pos = view.player.pos;
            if pos.dist(target) <= stop {
                self.submit(Command::Move { dx: 0, dy: 0 });
                self.step();
                return true;
            }
            if pos == last_pos {
                stuck += 1;
            } else {
                stuck = 0;
                last_pos = pos;
            }
            let mut dx = sign(target.x - pos.x, 150);
            let mut dy = sign(target.y - pos.y, 150);
            if stuck > 20 {
                // Slide around an obstacle: try the perpendicular axis for a while.
                let phase = (tick / 25) % 4;
                match phase {
                    0 => {
                        dx = dy;
                        dy = 0;
                    }
                    1 => {
                        dy = dx;
                        dx = 0;
                    }
                    2 => {
                        dx = -dy;
                        dy = 0;
                    }
                    _ => {
                        dy = -dx;
                        dx = 0;
                    }
                }
                if stuck > 120 {
                    return false;
                }
            }
            self.submit(Command::Move { dx, dy });
            self.step();
        }
        false
    }

    /// Meditate until HP/MP are nearly full (safe zones only, bounded ticks).
    fn meditate_to_full(&mut self, max_ticks: u32) {
        let view = self.game.view();
        if view.flags.in_combat || view.player.hp <= 0 {
            return;
        }
        if view.player.hp * 100 >= view.player.max_hp * 95
            && view.player.mp * 100 >= view.player.max_mp * 85
        {
            return;
        }
        self.submit(Command::Meditate { on: true });
        for _ in 0..max_ticks {
            if !self.budget_left() {
                break;
            }
            let view = self.game.view();
            if view.player.hp * 100 >= view.player.max_hp * 97
                && view.player.mp * 100 >= view.player.max_mp * 90
            {
                break;
            }
            if view.flags.in_combat {
                break;
            }
            self.step();
        }
        self.submit(Command::Meditate { on: false });
        self.step();
    }

    fn go_to_forest(&mut self) -> bool {
        if self.game.current_map() == "map.heifenglin" {
            return true;
        }
        self.meditate_to_full(1600);
        self.move_towards(tile_center([37, 14]), 800, 1500);
        self.submit(Command::Interact);
        self.step();
        self.step();
        self.game.current_map() == "map.heifenglin"
    }

    fn alive_enemies(view: &ViewSnapshot) -> Vec<&EntityView> {
        let mut list: Vec<&EntityView> = view
            .entities
            .iter()
            .filter(|e| e.kind == "enemy" && e.hp > 0 && !e.hidden)
            .collect();
        list.sort_by_key(|e| (e.pos.dist_sq(view.player.pos), e.id));
        list
    }

    fn use_heal_item(&mut self) -> bool {
        let view = self.game.view();
        let item = view.inventory.iter().find(|i| {
            i.kind == "consumable"
                && i.quantity > 0
                && i.use_text.as_deref().unwrap_or("").contains("气血")
        });
        if let Some(it) = item {
            let id = it.instance_id;
            self.submit(Command::UseItem { item: id });
            self.step();
            true
        } else {
            false
        }
    }

    fn skill_ready(view: &ViewSnapshot, id: &str) -> bool {
        view.skills.iter().any(|s| s.id == id && s.ready)
    }

    /// Fight every engaged enemy within reach until none is nearby.
    fn fight_until_clear(&mut self, max_ticks: u32) -> bool {
        for _ in 0..max_ticks {
            if !self.budget_left() {
                return false;
            }
            let view = self.game.view();
            let enemies = Self::alive_enemies(&view);
            let Some(enemy) = enemies.first() else {
                self.submit(Command::Move { dx: 0, dy: 0 });
                return true;
            };
            let ppos = view.player.pos;
            let epos = enemy.pos;
            let dist = ppos.dist(epos);
            if dist > 9000 && !view.flags.in_combat {
                self.submit(Command::Move { dx: 0, dy: 0 });
                return true;
            }
            // 1) Dodge a telegraphed slam / charge line.
            if let Some(tg) = &enemy.telegraph {
                let danger = match tg.kind.as_str() {
                    "circle" => ppos.dist(tg.pos) <= i64::from(tg.radius + 450),
                    "line" => {
                        // Step sideways if standing close to the charge line.
                        let d = epos.delta(ppos);
                        d.length() <= i64::from(tg.radius) && d.length() > 0
                    }
                    _ => false,
                };
                if danger {
                    let away = Pos::new(epos.x, epos.y).delta(ppos);
                    let dx = sign(away.x, 0);
                    let dy = sign(away.y, 0);
                    self.submit(Command::Move { dx, dy });
                    self.step();
                    continue;
                }
            }
            // 2) Heal when hurt.
            if view.player.hp * 100 < view.player.max_hp * 45 && self.use_heal_item() {
                continue;
            }
            // 3) Aim at the target.
            let d = ppos.delta(epos);
            self.submit(Command::Aim { dx: d.x, dy: d.y });
            // 4) Cast skills in priority order when ready (and not mid-cast).
            let mut cast = false;
            let busy = view.player.casting.is_some();
            if busy {
                cast = true;
            } else if Self::skill_ready(&view, "skill.support.spirit_shield")
                && view.player.shield == 0
                && dist <= 3500
            {
                self.submit(Command::Cast {
                    skill: "skill.support.spirit_shield".to_string(),
                });
                cast = true;
            } else if Self::skill_ready(&view, "skill.fire.fireball") && dist <= 5500 {
                self.submit(Command::Cast {
                    skill: "skill.fire.fireball".to_string(),
                });
                cast = true;
            } else if Self::skill_ready(&view, "skill.sword.qingyuan") && dist <= 7500 {
                self.submit(Command::Cast {
                    skill: "skill.sword.qingyuan".to_string(),
                });
                cast = true;
            } else if Self::skill_ready(&view, "skill.attack.basic") && dist <= 1400 {
                self.submit(Command::Cast {
                    skill: "skill.attack.basic".to_string(),
                });
                cast = true;
            }
            // 5) Reposition: melee enemies must be approached; ranged keep distance.
            let _ = cast;
            if dist > 1250 {
                let dx = sign(d.x, 50);
                let dy = sign(d.y, 50);
                self.submit(Command::Move { dx, dy });
            } else {
                self.submit(Command::Move { dx: 0, dy: 0 });
            }
            self.step();
        }
        false
    }

    /// Walk to every ground drop and equip any equipment found.
    fn pickup_and_equip(&mut self) {
        for _ in 0..12 {
            if !self.budget_left() {
                break;
            }
            let view = self.game.view();
            let drops = &view.drops;
            if drops.is_empty() {
                break;
            }
            let ppos = view.player.pos;
            let mut sorted: Vec<(i64, Pos)> =
                drops.iter().map(|d| (ppos.dist(d.pos), d.pos)).collect();
            sorted.sort_by_key(|(d, _)| *d);
            let (_, target) = sorted[0];
            if !self.move_towards(target, 250, 240) {
                break;
            }
        }
        // Equip only strict upgrades; identical pieces never ping-pong.
        for _ in 0..40 {
            if !self.budget_left() {
                break;
            }
            let view = self.game.view();
            let mut upgrade: Option<u64> = None;
            for it in &view.inventory {
                if it.kind != "equipment" || it.equipped {
                    continue;
                }
                let cur_slot = match it.slot {
                    Some(slot) => view
                        .equipment
                        .iter()
                        .find(|e| e.slot == slot)
                        .and_then(|e| e.item.as_ref()),
                    None => {
                        // Accessory: prefer an empty slot, otherwise the weaker one.
                        let a1 = view
                            .equipment
                            .iter()
                            .find(|e| e.slot == EquipSlot::Accessory1)
                            .and_then(|e| e.item.as_ref());
                        let a2 = view
                            .equipment
                            .iter()
                            .find(|e| e.slot == EquipSlot::Accessory2)
                            .and_then(|e| e.item.as_ref());
                        match (a1, a2) {
                            (None, _) | (_, None) => None,
                            (Some(x), Some(y)) => {
                                Some(if item_score(x) <= item_score(y) { x } else { y })
                            }
                        }
                    }
                };
                let better = match cur_slot {
                    None => true,
                    Some(cur) => item_score(it) > item_score(cur),
                };
                if better {
                    upgrade = Some(it.instance_id);
                    break;
                }
            }
            let Some(id) = upgrade else { break };
            self.submit(Command::Equip { item: id });
            self.step();
            self.step();
        }
    }

    fn quest_state(&mut self) -> Option<QuestState> {
        self.game
            .view()
            .quests
            .iter()
            .find(|q| q.id == QUEST_ID)
            .map(|q| q.state)
    }

    fn travel_waypoints(&mut self, waypoints: &[[i32; 2]]) -> bool {
        for wp in waypoints {
            let target = tile_center(*wp);
            let mut attempts = 0;
            loop {
                attempts += 1;
                if attempts > 12 || !self.budget_left() {
                    return false;
                }
                let view = self.game.view();
                let engaged = view.flags.in_combat
                    || Self::alive_enemies(&view)
                        .first()
                        .map(|e| e.pos.dist(view.player.pos) <= 4000)
                        .unwrap_or(false);
                if engaged {
                    self.fight_until_clear(6000);
                    self.pickup_and_equip();
                    continue;
                }
                if self.move_towards(target, 450, 600) {
                    break;
                }
            }
        }
        true
    }

    /// Full M1 gameplay loop (everything except the save/load round-trip).
    pub fn run_acceptance(&mut self) -> BotReport {
        // 1) Walk to the bounty board in 石灯渡 and accept the quest.
        let board = tile_center([21, 12]);
        self.move_towards(board, 900, 600);
        self.submit(Command::AcceptQuest {
            quest: QUEST_ID.to_string(),
        });
        self.step();
        self.step();
        let st = self.quest_state();
        self.log(format!(
            "接榜后任务状态: {st:?} @tick {}",
            self.report.ticks
        ));

        // 2) Cross the bridge to the forest portal.
        let portal = tile_center([37, 14]);
        self.move_towards(portal, 800, 1200);
        self.submit(Command::Interact);
        self.step();
        self.step();
        self.log(format!(
            "传送后地图: {} @tick {}",
            self.game.current_map(),
            self.report.ticks
        ));

        // 3) Advance through the forest, clearing enemies and picking up gear.
        let approach: [[i32; 2]; 6] = [[8, 20], [14, 20], [20, 20], [26, 20], [30, 20], [38, 16]];
        let boss_path: [[i32; 2]; 2] = [[41, 14], [45, 16]];
        for _attempt in 0..4 {
            if !self.go_to_forest() {
                self.log("无法进入黑风林");
                continue;
            }
            self.travel_waypoints(&approach);
            if self.game.current_map() != "map.heifenglin" {
                continue;
            }
            self.meditate_to_full(1600);
            self.travel_waypoints(&boss_path);
            if self.game.current_map() != "map.heifenglin" {
                continue;
            }
            // Engage whatever remains (the boss is aggroed by now).
            self.fight_until_clear(12000);
            self.pickup_and_equip();
            if matches!(self.quest_state(), Some(QuestState::Completed)) {
                break;
            }
            if self.game.current_map() != "map.heifenglin" {
                continue;
            }
            // Boss still alive: top up and try again from the clearing edge.
            self.meditate_to_full(1200);
        }
        let st = self.quest_state();
        self.log(format!(
            "首领战后任务状态: {st:?} @tick {} hp {}",
            self.report.ticks,
            self.game.player_hp()
        ));
        if !matches!(st, Some(QuestState::Completed)) {
            self.report.karma = self.game.karma();
            self.report.copper = self.game.copper();
            return self.report.clone();
        }
        // Ensure we are in the forest before walking back to the portal.
        if self.game.current_map() != "map.heifenglin" {
            self.go_to_forest();
        }

        // 4) Walk back to the forest portal and return to 石灯渡.
        let back: [[i32; 2]; 8] = [
            [41, 14],
            [38, 16],
            [30, 20],
            [26, 20],
            [20, 20],
            [14, 20],
            [8, 20],
            [3, 20],
        ];
        self.travel_waypoints(&back);
        let portal_back = tile_center([2, 20]);
        self.move_towards(portal_back, 700, 300);
        self.submit(Command::Interact);
        self.step();
        self.step();
        self.log(format!("返村后地图: {}", self.game.current_map()));

        // 5) Claim the reward at the board.
        let route_home: [[i32; 2]; 4] = [[35, 14], [30, 14], [24, 14], [21, 13]];
        self.travel_waypoints(&route_home);
        self.move_towards(board, 900, 400);
        self.submit(Command::ClaimQuest {
            quest: QUEST_ID.to_string(),
        });
        self.step();
        self.step();
        self.pickup_and_equip();
        let st = self.quest_state();
        self.log(format!("领奖后任务状态: {st:?}"));

        self.report.karma = self.game.karma();
        self.report.copper = self.game.copper();
        self.report.completed =
            self.report.boss_defeated && self.report.quest_claimed && self.report.karma >= 30;
        self.report.clone()
    }
}
