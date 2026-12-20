//! `Game` is the public façade of the authoritative simulation.
//!
//! It owns the ECS world, the fixed-order schedule and the immutable content
//! registry, and exposes the command/step/view/save API used by the CLI, tests
//! and the Godot bridge.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::sync::Arc;

use bevy_ecs::prelude::*;
use bevy_ecs::schedule::Schedule;
use dhx_content::ContentRegistry;
use dhx_model::character::CharacterProfile;
use dhx_model::command::{Command, CommandEnvelope};
use dhx_model::cultivation::Cultivation;
use dhx_model::event::DomainEvent;
use dhx_model::geometry::{Pos, Vec2};
use dhx_model::ids::{CommandId, EntityId};
use dhx_model::realm::Realm;
use dhx_model::save::*;
use dhx_model::view::{MapView, ViewSnapshot};

use crate::components::*;
use crate::cultivation::sys_cultivate;
use crate::error::SimError;
use crate::rules::*;
use crate::spawn::spawn_map_entities;
use crate::systems::{
    sys_apply_commands, sys_clock, sys_deaths, sys_enemy_ai, sys_meditate, sys_pickup,
    sys_player_cast, sys_player_move, sys_production, sys_projectiles, sys_revision, sys_statuses,
};
use crate::util::tile_center;
use crate::view::{build_map_view, build_view};
use crate::village::Village;

/// The authoritative game session.
pub struct Game {
    world: World,
    schedule: Schedule,
    registry: Arc<ContentRegistry>,
}

fn build_schedule() -> Schedule {
    let mut schedule = Schedule::default();
    schedule.add_systems(
        (
            sys_apply_commands,
            sys_player_move,
            sys_player_cast,
            sys_enemy_ai,
            sys_projectiles,
            sys_statuses,
            sys_deaths,
            sys_pickup,
            sys_meditate,
            sys_cultivate,
            crate::systems::sys_npc_ai,
            sys_clock,
            sys_production,
            sys_revision,
        )
            .chain(),
    );
    schedule
}

impl Game {
    /// 旧版官方内容的显式迁移白名单：0.7/0.8 存档可读入后续内容；新内容摘要不匹配仍拒绝。
    pub fn accepts_content(registry: &ContentRegistry, data: &SaveData) -> bool {
        const V070: &str = "9a09f3a5f252b7bcd1631649090cdc3fa7f9768c348ba3370bdb4787921dacf0";
        const V080: &str = "be6553d736799e434c3959579cc2db72a81ee41b2b5d130d107d7d65925c92cf";
        const V090: &str = "2559cf7d0eba74e743de4a61ed640fe5b742f795c939332c5d7e4b19cc2bcf04";
        const FOUR: &str = "38b765fd6944bb90b7a86bf386534b9f636ba1a257f3a36309e7a2a94313dbe9";
        const CURRENT: &str = "f4df3f1817dffd0723a41c968cf1ed90a28fb55fbb0dcc805d6f189f2f2bd68d";
        if registry.digest != CURRENT {
            return data.content_digest == registry.digest;
        }
        data.content_digest == registry.digest
            || (data.game_version == "0.9.0" && matches!(data.content_digest.as_str(), V090 | FOUR))
            || (data.game_version == "0.7.0"
                && data.content_digest == V070
                && data.village.is_none()
                && data.harvest_until.is_empty()
                && data.sects == Default::default())
            || (data.game_version == "0.8.0" && data.content_digest == V080)
    }

    /// Create a fresh world for the given character profile.
    pub fn new(
        registry: Arc<ContentRegistry>,
        seed: u64,
        profile: &CharacterProfile,
    ) -> Result<Self, SimError> {
        profile.validate().map_err(SimError::InvalidProfile)?;
        let mut world = World::new();
        world.insert_resource(RegistryRes(registry.clone()));
        world.insert_resource(ClockRes {
            tick: 0,
            world_minute: 480,
        });
        world.insert_resource(Village::new(
            &registry,
            world.resource::<ClockRes>().world_minute,
        ));
        world.insert_resource(crate::sect::Sects::restore(
            Default::default(),
            &registry,
            0,
        )?);
        world.insert_resource(WorldSeedRes(seed));
        world.insert_resource(IdAlloc {
            next_entity: 100_000,
        });
        world.insert_resource(EventBus {
            events: VecDeque::new(),
            next_id: 1,
            overflow_dropped: 0,
        });
        world.insert_resource(InputState::default());
        world.insert_resource(PendingCommands::default());
        world.insert_resource(QuestLog {
            quests: registry
                .quests()
                .iter()
                .map(|q| QuestRuntime {
                    id: q.id.clone(),
                    state: QuestState::Available,
                    progress: vec![0; q.objectives.len()],
                })
                .collect(),
        });
        world.insert_resource(KarmaLog::default());
        world.insert_resource(DeadEnemies::default());
        world.insert_resource(DropRegistry::default());
        world.insert_resource(Revision(0));
        world.insert_resource(TimeAccum::default());
        world.insert_resource(ToastThrottle::default());

        let attrs = profile.final_attributes();
        let (max_hp, max_mp, stats) =
            derived_stats(attrs, &dhx_content::types::StatBonuses::default());
        let mut inventory = Vec::new();
        let mut next_item_id = 1u64;
        for (item, qty) in profile.origin.starting_items() {
            inventory.push(ItemInstance {
                id: next_item_id,
                def_id: (*item).to_string(),
                quantity: *qty,
            });
            next_item_id += 1;
        }
        let pd = PlayerData {
            name: profile.name.trim().to_string(),
            origin: profile.origin,
            age: profile.age,
            spiritual_root: profile.spiritual_root.clone(),
            attributes: attrs,
            realm: Realm::Mortal,
            copper: profile.origin.starting_copper(),
            karma: 0,
            sin: 0,
            inventory,
            equipment: Equipment::default(),
            next_item_id,
            defending: false,
            meditating: false,
            cast: None,
            cooldowns: BTreeMap::new(),
            dash: None,
            statuses: Vec::new(),
            aim: Vec2::new(0, 1000),
            facing: Vec2::new(0, 1000),
            cultivation: Cultivation::new(profile.age),
            spirit_stones: [0; 4],
            retreat_days: 0,
            retreat_days_done: 0,
            learned_techniques: Vec::new(),
            active_technique: None,
            topic_flags: Vec::new(),
            craft_job: None,
            technique_proficiency: BTreeMap::new(),
        };
        world.insert_resource(CultivationLog::default());
        world.insert_resource(HarvestTimes::default());
        world.insert_resource(NpcStatesCache::default());
        world.insert_resource(pd);

        let start_map = registry
            .map("map.shidengdu")
            .or_else(|| registry.maps().first())
            .ok_or_else(|| SimError::MissingDefinition("map".to_string()))?
            .clone();
        let grid = ContentRegistry::map_grid(&start_map);
        world.insert_resource(CurrentMap {
            id: start_map.id.clone(),
            width: start_map.width as i32,
            height: start_map.height as i32,
            grid,
        });
        let spawn_pos = tile_center(start_map.spawn);
        let player = world
            .spawn((
                DomainEntity(EntityId::PLAYER.raw()),
                PlayerTag,
                Position(spawn_pos),
                Facing(Vec2::new(0, 1000)),
                Vitals {
                    hp: max_hp,
                    max_hp,
                    mp: max_mp,
                    max_mp,
                    shield: 0,
                    shield_expires_tick: 0,
                },
                CombatStats {
                    attack: stats.attack,
                    defense: stats.defense,
                    crit_bp: stats.crit_bp,
                    move_speed: stats.move_speed,
                },
            ))
            .id();
        world.insert_resource(PlayerEntity(player));
        spawn_map_entities(&mut world, &start_map.id);

        Ok(Self {
            world,
            schedule: build_schedule(),
            registry,
        })
    }

    /// Rebuild a session from a validated save payload.
    pub fn from_save(registry: Arc<ContentRegistry>, data: &SaveData) -> Result<Self, SimError> {
        if data.save_schema != SAVE_SCHEMA_VERSION {
            return Err(SimError::InvalidSave(format!(
                "不支持的存档 schema {}（期望 {}）",
                data.save_schema, SAVE_SCHEMA_VERSION
            )));
        }
        if !Self::accepts_content(&registry, data) {
            return Err(SimError::InvalidSave(
                "内容版本与存档不一致（content_digest 不匹配）".to_string(),
            ));
        }
        let Some(map_def) = registry.map(&data.player.map).cloned() else {
            return Err(SimError::UnknownMap(data.player.map.clone()));
        };
        let mut world = World::new();
        world.insert_resource(RegistryRes(registry.clone()));
        world.insert_resource(ClockRes {
            tick: data.tick,
            world_minute: data.world_minute,
        });
        world.insert_resource(Village::restore(
            &registry,
            data.world_minute,
            data.village.as_ref(),
        )?);
        let mut ledger = data.sects.clone();
        let legacy_maps = data.content_digest != registry.digest
            && matches!(data.game_version.as_str(), "0.8.0" | "0.9.0")
            && ledger.halls.len() == 2;
        if legacy_maps {
            let initial = crate::society::roster(
                &registry,
                data.world_minute / dhx_model::save::MINUTES_PER_DAY,
            );
            for key in ["tiangong", "wanshou"] {
                ledger.halls.insert(
                    format!("sect.{key}"),
                    dhx_model::save::Hall {
                        herbs: 6,
                        ..Default::default()
                    },
                );
                if !ledger.society.people.is_empty() {
                    let id = format!("adept.{key}");
                    ledger
                        .society
                        .people
                        .insert(id.clone(), initial.people[&id].clone());
                }
            }
        }
        world.insert_resource(crate::sect::Sects::restore(
            ledger,
            &registry,
            data.world_minute / dhx_model::save::MINUTES_PER_DAY,
        )?);
        let lives = &world.resource::<crate::sect::Sects>().0.society.people;
        if world
            .resource::<Village>()
            .0
            .people
            .iter()
            .any(|(id, p)| (lives.get(id).is_some_and(|l| l.home_map.is_some())) != p.relocated)
        {
            return Err(SimError::InvalidSave("村账与修士迁居记录不符".into()));
        }
        if world
            .resource::<Village>()
            .0
            .people
            .iter()
            .any(|(id, p)| p.deceased != lives[id].died.is_some())
        {
            return Err(SimError::InvalidSave("村账与修士生死记录不符".into()));
        }
        world.insert_resource(WorldSeedRes(data.world_seed));
        world.insert_resource(IdAlloc {
            next_entity: data.next_entity_id.max(100_000),
        });
        world.insert_resource(EventBus {
            events: VecDeque::new(),
            next_id: data.next_event_id.max(1),
            overflow_dropped: 0,
        });
        world.insert_resource(InputState::default());
        world.insert_resource(PendingCommands::default());
        world.insert_resource(KarmaLog {
            ledger: data.karma_ledger.clone(),
        });
        world.insert_resource(Revision(0));
        world.insert_resource(TimeAccum::default());
        world.insert_resource(ToastThrottle::default());

        // Quests: restore saved states, append any newly added quest definitions as Available.
        let mut quests: Vec<QuestRuntime> = Vec::new();
        for qdef in registry.quests() {
            let saved = data.quests.iter().find(|q| q.id == qdef.id);
            quests.push(QuestRuntime {
                id: qdef.id.clone(),
                state: saved.map(|s| s.state).unwrap_or(QuestState::Available),
                progress: saved
                    .map(|s| s.progress.clone())
                    .unwrap_or_else(|| vec![0; qdef.objectives.len()]),
            });
        }
        world.insert_resource(QuestLog { quests });
        world.insert_resource(DeadEnemies {
            ids: data.dead_enemies.iter().copied().collect::<HashSet<u64>>(),
        });
        world.insert_resource(DropRegistry {
            drops: data.drops.iter().map(|d| (d.id, d.clone())).collect(),
        });

        let bonus = equipment_bonuses(&registry, &data.player.equipment, &data.player.inventory);
        let proficiency_rules = registry.proficiency();
        let active_combat = active_technique_def(
            &registry,
            data.player.active_technique.as_deref(),
            &data.player.learned_techniques,
        )
        .map(|t| {
            let points = data
                .player
                .technique_proficiency
                .get(&t.id)
                .copied()
                .unwrap_or(0);
            active_scaled_combat(t, points, proficiency_rules)
        });
        let (max_hp, max_mp, stats) =
            derived_stats_with_technique(data.player.attributes, &bonus, active_combat.as_ref());
        let pd = PlayerData {
            name: data.player.name.clone(),
            origin: data.player.origin,
            age: data.player.age,
            spiritual_root: data.player.spiritual_root.clone(),
            attributes: data.player.attributes,
            realm: data.player.realm,
            copper: data.player.copper,
            karma: data.player.karma,
            sin: data.player.sin,
            inventory: data.player.inventory.clone(),
            equipment: data.player.equipment.clone(),
            next_item_id: data.player.next_item_id.max(1),
            defending: false,
            meditating: false,
            cast: None,
            cooldowns: BTreeMap::new(),
            dash: None,
            statuses: Vec::new(),
            aim: data.player.facing,
            facing: data.player.facing,
            cultivation: data
                .player
                .cultivation
                .clone()
                .unwrap_or_else(|| Cultivation {
                    realm: data.player.realm,
                    stage: data
                        .player
                        .realm
                        .first_stage()
                        .unwrap_or(dhx_model::realm::Stage::Mortal),
                    points: 0,
                    lifespan_bonus_years: 0,
                    lifespan_penalty_years: 0,
                    age_years: data.player.age,
                    age_minutes: 0,
                    lifespan_death_fired: false,
                }),
            spirit_stones: data.player.spirit_stones,
            retreat_days: 0,
            retreat_days_done: 0,
            learned_techniques: data.player.learned_techniques.clone(),
            active_technique: data.player.active_technique.clone(),
            topic_flags: data.player.topic_flags.clone(),
            craft_job: data.player.craft_job.clone().filter(|job| {
                registry.recipe(&job.recipe_id).is_some()
                    && job.ready_tick >= job.started_tick
                    && job.ready_tick.saturating_sub(job.started_tick)
                        == u64::from(
                            registry
                                .recipe(&job.recipe_id)
                                .map(|r| r.duration_ticks)
                                .unwrap_or(0),
                        )
            }),
            technique_proficiency: data
                .player
                .technique_proficiency
                .iter()
                .filter(|(id, _)| {
                    data.player.learned_techniques.iter().any(|x| x == *id)
                        && registry.technique(id).is_some()
                })
                .map(|(id, pts)| (id.clone(), (*pts).min(proficiency_rules.cap())))
                .collect(),
        };
        world.insert_resource(CultivationLog::default());
        let mut harvest = HarvestTimes::default();
        for site in registry.maps().iter().flat_map(|map| &map.interactables) {
            if let Some(h) = &site.harvest
                && let Some(&until) = data.harvest_until.get(&site.id)
                && until > data.world_minute
            {
                if until - data.world_minute > u64::from(h.regrow_minutes) {
                    return Err(SimError::InvalidSave(format!(
                        "采集点 {} 再生期限越界",
                        site.id
                    )));
                }
                harvest.0.insert(site.id.clone(), until);
            }
        }
        world.insert_resource(harvest);
        world.insert_resource(NpcStatesCache::default());
        world.insert_resource(pd);
        {
            let mut cache = world.resource_mut::<NpcStatesCache>();
            for row in &data.npcs {
                cache
                    .states
                    .insert((row.map.clone(), row.def_id.clone()), row.clone());
            }
        }

        let grid = ContentRegistry::map_grid(&map_def);
        world.insert_resource(CurrentMap {
            id: map_def.id.clone(),
            width: map_def.width as i32,
            height: map_def.height as i32,
            grid,
        });
        let player = world
            .spawn((
                DomainEntity(EntityId::PLAYER.raw()),
                PlayerTag,
                Position(
                    if legacy_maps
                        && matches!(
                            map_def.id.as_str(),
                            "map.wuting" | "map.jianhe" | "map.bailu"
                        )
                    {
                        tile_center(map_def.spawn)
                    } else {
                        data.player.pos
                    },
                ),
                Facing(data.player.facing),
                Vitals {
                    hp: if data
                        .player
                        .cultivation
                        .as_ref()
                        .is_some_and(|c| c.lifespan_death_fired)
                    {
                        0
                    } else {
                        data.player.hp.clamp(1, max_hp)
                    },
                    max_hp,
                    mp: data.player.mp.clamp(0, max_mp),
                    max_mp,
                    shield: data.player.shield.max(0),
                    shield_expires_tick: 0,
                },
                CombatStats {
                    attack: stats.attack,
                    defense: stats.defense,
                    crit_bp: stats.crit_bp,
                    move_speed: stats.move_speed,
                },
            ))
            .id();
        world.insert_resource(PlayerEntity(player));
        spawn_map_entities(&mut world, &map_def.id);

        Ok(Self {
            world,
            schedule: build_schedule(),
            registry,
        })
    }

    /// Queue a command; validation happens at the next tick (design §11.4).
    pub fn submit(&mut self, cmd: Command) -> Result<(), SimError> {
        let mut q = self.world.resource_mut::<PendingCommands>();
        if q.queue.len() >= COMMAND_QUEUE_LIMIT {
            return Err(SimError::QueueFull);
        }
        let id = q.next_id;
        q.next_id += 1;
        q.queue.push_back(CommandEnvelope {
            id: CommandId(id),
            issuer: EntityId::PLAYER,
            payload: cmd,
        });
        Ok(())
    }

    /// Advance exactly one fixed logic tick (1/60 s).
    pub fn step(&mut self) {
        if self
            .world
            .resource::<PlayerData>()
            .cultivation
            .lifespan_death_fired
        {
            self.world.resource_mut::<PendingCommands>().queue.clear();
            return;
        }
        self.schedule.run(&mut self.world);
    }

    pub fn advance(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step();
        }
    }

    /// Advance using real frame time; fixed ticks are accumulated so logic stays 60 Hz.
    /// Returns the number of ticks executed.
    pub fn advance_realtime(&mut self, delta_seconds: f64) -> u32 {
        if !delta_seconds.is_finite() || delta_seconds <= 0.0 {
            return 0;
        }
        let clamped = delta_seconds.min(0.25);
        let ticks = {
            let mut acc = self.world.resource_mut::<TimeAccum>();
            acc.accum += clamped * 60.0;
            let n = acc.accum.floor();
            acc.accum -= n;
            (n as u32).min(15)
        };
        for _ in 0..ticks {
            self.step();
        }
        ticks
    }

    pub fn drain_events(&mut self, max: usize) -> Vec<DomainEvent> {
        let mut bus = self.world.resource_mut::<EventBus>();
        let mut out = Vec::new();
        for _ in 0..max {
            match bus.events.pop_front() {
                Some(e) => out.push(e),
                None => break,
            }
        }
        out
    }

    pub fn pending_events(&self) -> usize {
        self.world.resource::<EventBus>().events.len()
    }

    pub fn view(&mut self) -> ViewSnapshot {
        build_view(&mut self.world)
    }

    /// 当前地图村民的生计、近期账目和请客条件，按需查询。
    pub fn village_view(&mut self) -> dhx_model::village::VillageView {
        crate::village::view(&mut self.world)
    }

    /// 两处分院的库存、修行和玩家师承。
    pub fn sect_view(&self) -> dhx_model::save::SectLedger {
        self.world.resource::<crate::sect::Sects>().0.clone()
    }

    pub fn map_view(&self) -> MapView {
        build_map_view(&self.world, &self.registry)
    }

    pub fn tick(&self) -> u64 {
        self.world.resource::<ClockRes>().tick
    }

    pub fn world_minute(&self) -> u64 {
        self.world.resource::<ClockRes>().world_minute
    }

    pub fn content_digest(&self) -> &str {
        &self.registry.digest
    }

    pub fn registry(&self) -> &Arc<ContentRegistry> {
        &self.registry
    }

    /// Authoritative save payload (no ECS handles, no render state).
    pub fn snapshot(&self) -> SaveData {
        let c = self.world.resource::<ClockRes>();
        let pd = self.world.resource::<PlayerData>();
        let pe = self.world.resource::<PlayerEntity>().0;
        let vitals = self.world.get::<Vitals>(pe).copied().unwrap_or(Vitals {
            hp: 1,
            max_hp: 1,
            mp: 0,
            max_mp: 0,
            shield: 0,
            shield_expires_tick: 0,
        });
        let pos = self
            .world
            .get::<Position>(pe)
            .map(|p| p.0)
            .unwrap_or_default();
        let facing = self
            .world
            .get::<Facing>(pe)
            .map(|f| f.0)
            .unwrap_or_default();
        let map = self.world.resource::<CurrentMap>().id.clone();
        let quests = self
            .world
            .resource::<QuestLog>()
            .quests
            .iter()
            .map(|q| QuestSave {
                id: q.id.clone(),
                state: q.state,
                progress: q.progress.clone(),
            })
            .collect();
        let mut dead: Vec<u64> = self
            .world
            .resource::<DeadEnemies>()
            .ids
            .iter()
            .copied()
            .collect();
        dead.sort_unstable();
        let mut drops: Vec<DropSave> = self
            .world
            .resource::<DropRegistry>()
            .drops
            .values()
            .cloned()
            .collect();
        drops.sort_by_key(|d| d.id);
        SaveData {
            save_schema: SAVE_SCHEMA_VERSION,
            game_version: env!("CARGO_PKG_VERSION").to_string(),
            content_digest: self.registry.digest.clone(),
            world_seed: self.world.resource::<WorldSeedRes>().0,
            tick: c.tick,
            world_minute: c.world_minute,
            calendar: Calendar::from_world_minute(c.world_minute),
            player: PlayerSave {
                name: pd.name.clone(),
                origin: pd.origin,
                age: pd.age,
                spiritual_root: pd.spiritual_root.clone(),
                attributes: pd.attributes,
                realm: pd.realm,
                cultivation: Some(pd.cultivation.clone()),
                copper: pd.copper,
                karma: pd.karma,
                sin: pd.sin,
                hp: vitals.hp,
                mp: vitals.mp,
                shield: vitals.shield,
                map,
                pos,
                facing,
                inventory: pd.inventory.clone(),
                equipment: pd.equipment.clone(),
                next_item_id: pd.next_item_id,
                spirit_stones: pd.spirit_stones,
                learned_techniques: pd.learned_techniques.clone(),
                active_technique: pd.active_technique.clone(),
                topic_flags: pd.topic_flags.clone(),
                craft_job: pd.craft_job.clone(),
                technique_proficiency: pd.technique_proficiency.clone(),
            },
            quests,
            dead_enemies: dead,
            drops,
            next_entity_id: self.world.resource::<IdAlloc>().next_entity,
            next_event_id: self.world.resource::<EventBus>().next_id,
            karma_ledger: self.world.resource::<KarmaLog>().ledger.clone(),
            sects: self.sect_view(),
            village: Some(self.world.resource::<Village>().0.clone()),
            harvest_until: self
                .world
                .resource::<HarvestTimes>()
                .0
                .iter()
                .filter(|(_, until)| **until > c.world_minute)
                .map(|(id, until)| (id.clone(), *until))
                .collect(),
            npcs: {
                let cur = self.world.resource::<CurrentMap>().id.clone();
                let mut rows: Vec<dhx_model::save::NpcStateSave> = self
                    .world
                    .resource::<NpcStatesCache>()
                    .states
                    .values()
                    .filter(|s| s.map != cur)
                    .cloned()
                    .collect();
                rows.extend(crate::spawn::active_routes(&self.world));
                rows.sort_by(|a, b| (&a.map, &a.def_id).cmp(&(&b.map, &b.def_id)));
                rows
            },
        }
    }

    /// Canonical hash of the authoritative state (used by replay verification).
    pub fn state_hash(&self) -> String {
        let data = self.snapshot();
        let bytes = serde_json::to_vec(&data).unwrap_or_default();
        blake3::hash(&bytes).to_hex().to_string()
    }

    pub fn player_pos(&self) -> Option<Pos> {
        let pe = self.world.resource::<PlayerEntity>().0;
        self.world.get::<Position>(pe).map(|p| p.0)
    }

    pub fn player_hp(&self) -> i32 {
        let pe = self.world.resource::<PlayerEntity>().0;
        self.world.get::<Vitals>(pe).map(|v| v.hp).unwrap_or(0)
    }

    pub fn player_mp(&self) -> i32 {
        let pe = self.world.resource::<PlayerEntity>().0;
        self.world.get::<Vitals>(pe).map(|v| v.mp).unwrap_or(0)
    }

    pub fn copper(&self) -> u32 {
        self.world.resource::<PlayerData>().copper
    }

    pub fn karma(&self) -> i32 {
        self.world.resource::<PlayerData>().karma
    }

    pub fn current_map(&self) -> String {
        self.world.resource::<CurrentMap>().id.clone()
    }
}
