//! View snapshot construction: read-only DTOs derived from authoritative state.

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use dhx_content::ContentRegistry;
use dhx_content::types::{ItemKind, ProficiencyRules, QuestObjective, TileKind};
use dhx_model::command::EquipSlot;
use dhx_model::event::EventKind;
use dhx_model::geometry::Pos;
use dhx_model::save::{Calendar, ItemInstance, QuestState};
use dhx_model::view::*;

use crate::components::*;
use crate::rules::{
    active_technique_def, bonuses_view, effective_mana_cost, mastery_cost_discount_for,
    mastery_progress_bp, mastery_rank, reward_text, scaled_combat,
};
use crate::systems::INTERACT_RADIUS;

fn item_view(
    reg: &ContentRegistry,
    inst: &ItemInstance,
    equipped: bool,
    equipment: &dhx_model::save::Equipment,
) -> InventoryItemView {
    let def = reg.item(&inst.def_id);
    let is_equipped = equipped
        || EquipSlot::ALL
            .iter()
            .any(|s| equipment.get(*s) == Some(inst.id));
    let (name, desc, kind, slot, slot_label, rarity, bonuses, use_text, value, teaches) = match def
    {
        Some(d) => {
            let use_text = match d.use_effect {
                Some(dhx_content::types::UseEffect::Heal { hp }) => {
                    Some(format!("回复 {hp} 点气血"))
                }
                Some(dhx_content::types::UseEffect::RestoreMana { mp }) => {
                    Some(format!("回复 {mp} 点灵力"))
                }
                Some(dhx_content::types::UseEffect::RestoreBoth { hp, mp }) => {
                    Some(format!("回复 {hp} 点气血与 {mp} 点灵力"))
                }
                None => None,
            };
            let slot_label = d.slot.map(|sk| {
                use dhx_model::command::SlotKind;
                match sk {
                    SlotKind::MainWeapon => "主武器",
                    SlotKind::Offhand => "副手",
                    SlotKind::Head => "头部",
                    SlotKind::Body => "衣甲",
                    SlotKind::Feet => "鞋履",
                    SlotKind::Accessory => "饰品",
                }
                .to_string()
            });
            (
                d.name.clone(),
                d.desc.clone(),
                d.kind.id().to_string(),
                d.slot.and_then(|sk| sk.default_slot()),
                slot_label,
                d.rarity.id().to_string(),
                bonuses_view(&d.bonuses),
                use_text,
                d.value,
                d.teaches.clone(),
            )
        }
        None => (
            inst.def_id.clone(),
            String::new(),
            "material".to_string(),
            None,
            None,
            "common".to_string(),
            StatBonusesView::default(),
            None,
            0,
            None,
        ),
    };
    InventoryItemView {
        instance_id: inst.id,
        def_id: inst.def_id.clone(),
        name,
        desc,
        kind,
        slot,
        slot_label,
        rarity,
        quantity: inst.quantity,
        equipped: is_equipped,
        bonuses,
        use_text,
        value,
        teaches,
    }
}

pub fn build_view(world: &mut World) -> ViewSnapshot {
    let reg = world.resource::<RegistryRes>().0.clone();
    let clock = *world.resource::<ClockRes>();
    let revision = world.resource::<Revision>().0;
    let pe = world.resource::<PlayerEntity>().0;
    let map_id = world.resource::<CurrentMap>().id.clone();
    let map_name = reg.map(&map_id).map(|m| m.name.clone()).unwrap_or_default();
    let tick = clock.tick;

    let vitals = world.get::<Vitals>(pe).copied().unwrap_or(Vitals {
        hp: 0,
        max_hp: 1,
        mp: 0,
        max_mp: 0,
        shield: 0,
        shield_expires_tick: 0,
    });
    let stats = world
        .get::<CombatStats>(pe)
        .copied()
        .unwrap_or(CombatStats {
            attack: 0,
            defense: 0,
            crit_bp: 0,
            move_speed: 0,
        });
    let pos = world.get::<Position>(pe).map(|p| p.0).unwrap_or_default();
    let facing = world.get::<Facing>(pe).map(|f| f.0).unwrap_or_default();

    let (
        pd_name,
        origin,
        origin_label,
        age,
        root,
        root_label,
        realm,
        realm_label,
        attrs,
        copper,
        karma,
        sin,
        inventory,
        equipment,
        cast,
        cooldowns,
        aim,
        defending,
        meditating,
        statuses,
        spirit_stones,
    ) = {
        let pd = world.resource::<PlayerData>();
        (
            pd.name.clone(),
            pd.origin.id().to_string(),
            pd.origin.label_zh().to_string(),
            pd.age,
            pd.spiritual_root.clone(),
            pd.spiritual_root.label_zh(),
            pd.cultivation.realm.id().to_string(),
            pd.cultivation.label(),
            pd.attributes,
            pd.copper,
            pd.karma,
            pd.sin,
            pd.inventory.clone(),
            pd.equipment.clone(),
            pd.cast.clone(),
            pd.cooldowns.clone(),
            pd.aim,
            pd.defending,
            pd.meditating,
            pd.statuses.clone(),
            pd.spirit_stones,
        )
    };

    // ---- M3 cultivation view ----
    let retreat_block =
        crate::cultivation::retreat_block(world).map(|(_, message)| message.to_owned());
    let cultivation_view: CultivationView = {
        let reg = world.resource::<RegistryRes>().0.clone();
        let rules = reg.cultivation().clone();
        let pd = world.resource::<PlayerData>();
        let env = crate::cultivation::env_at(world, &map_id, pos);
        let cult = pd.cultivation.clone();
        let th = crate::cultivation::threshold_of(&rules, cult.realm, cult.stage);
        let full = th != u64::MAX && cult.points >= th as i64;
        let progress_bp: i32 = if th == 0 || th == u64::MAX {
            10_000
        } else {
            (i128::from(cult.points.max(0)) * 10_000 / i128::from(th)).clamp(0, 10_000) as i32
        };
        let active_tech = pd
            .active_technique
            .as_deref()
            .filter(|tid| pd.learned_techniques.iter().any(|x| x == tid))
            .and_then(|tid| reg.technique(tid));
        let has_technique = active_tech.is_some();
        let tech_rate_bp = active_tech
            .filter(|_| crate::cultivation::supports_realm(world))
            .map(|d| i64::from(d.rate_multiplier_bp));
        let daily_gain = crate::cultivation::daily_gain(&rules, pd, &env, tech_rate_bp);
        let chance = if cult.needs_breakthrough() {
            crate::cultivation::breakthrough_chance(&rules, pd, &env)
        } else {
            0
        };
        let life = crate::cultivation::cult_lifespan(&rules, &cult);
        let remaining = life.saturating_sub(cult.age_years);
        let (mat_id, mat_name, mat_owned) = match &rules.breakthrough_material {
            Some(id) => {
                let owned: u32 = pd
                    .inventory
                    .iter()
                    .filter(|i| &i.def_id == id)
                    .map(|i| i.quantity)
                    .fold(0u32, u32::saturating_add);
                (
                    Some(id.clone()),
                    reg.item(id).map(|d| d.name.clone()),
                    owned,
                )
            }
            None => (None, None, 0),
        };
        let technique_name = active_tech.map(|d| d.name.clone());
        let technique_grade_label = active_tech.map(|d| d.grade.label_zh().to_string());
        let technique_max_realm_label = active_tech.map(|d| d.max_realm.label_zh().to_string());
        let next_realm = cult.realm.next_breakthrough(cult.stage).map(|(nr, _)| nr);
        let technique_can_major = match (active_tech, next_realm) {
            (Some(d), Some(nr)) => d.max_realm.index() >= nr.index(),
            _ => false,
        };
        let mut block_reason: Option<String> = None;
        if full {
            if !cult.needs_breakthrough() {
                block_reason = Some("已至化神圆满，飞升之路尚未开放".to_string());
            } else if !has_technique {
                block_reason = Some("尚未修习功法，无法冲关".to_string());
            } else if !technique_can_major {
                block_reason = Some(format!(
                    "当前功法《{}》不足以突破到{}境，需寻更高品阶功法",
                    technique_name.clone().unwrap_or_default(),
                    next_realm.map(|r| r.label_zh()).unwrap_or("")
                ));
            } else if mat_id.is_some() && mat_owned == 0 {
                block_reason = Some(format!(
                    "缺少冲关材料：{}",
                    mat_name.clone().unwrap_or_default()
                ));
            }
        } else if !has_technique {
            block_reason = Some("尚未修习功法，请向村长请教并在行囊中研习".to_string());
        }
        if block_reason.is_none() && cult.needs_breakthrough() && full {
            block_reason.clone_from(&retreat_block);
        }
        CultivationView {
            realm: cult.realm.id().to_string(),
            realm_label: cult.realm.label_zh().to_string(),
            stage: format!("{:?}", cult.stage),
            stage_label: cult.stage.label_zh(),
            label: cult.label(),
            points: cult.points,
            threshold: if th == u64::MAX { 0 } else { th },
            progress_bp,
            is_full: full,
            needs_breakthrough: cult.needs_breakthrough(),
            env_bp: env.env_bp,
            env_label: env.label.clone(),
            rate_per_second: 0,
            daily_gain,
            herb_count: crate::systems::count_item(pd, crate::cultivation::HERB),
            pill_count: crate::systems::count_item(pd, crate::cultivation::PILL),
            retreat_block,
            failure_loss_bp: rules.fail_points_loss_bp,
            failure_years: rules.fail_lifespan_loss_years,
            age_years: cult.age_years,
            age_minutes: cult.age_minutes,
            lifespan_years: life,
            remaining_years: remaining,
            can_breakthrough: full
                && cult.needs_breakthrough()
                && block_reason.is_none()
                && vitals.hp > 0,
            block_reason,
            breakthrough_chance_bp: chance,
            breakthrough_material: mat_id,
            breakthrough_material_name: mat_name,
            breakthrough_material_owned: mat_owned,
            breakthrough_days: rules.breakthrough_days,
            retreat_days_requested: pd.retreat_days,
            retreat_active: pd.retreat_days > 0,
            has_technique,
            technique_name,
            technique_grade_label,
            technique_max_realm_label,
            technique_can_major,
        }
    };

    // ---- M4: 功法列表与 NPC 对话视图 ----
    let techniques_view: Vec<TechniqueView> = {
        let reg = world.resource::<RegistryRes>().0.clone();
        let pd = world.resource::<PlayerData>();
        let realm = pd.cultivation.realm;
        reg.techniques()
            .iter()
            .map(|t| {
                let learned = pd.learned_techniques.iter().any(|x| x == &t.id);
                let active = learned && pd.active_technique.as_deref() == Some(t.id.as_str());
                let rules = reg.proficiency();
                let points = if learned {
                    pd.technique_proficiency
                        .get(&t.id)
                        .copied()
                        .unwrap_or(0)
                        .min(rules.cap())
                } else {
                    0
                };
                let rank = mastery_rank(points, rules);
                let scaled = scaled_combat(&t.combat, rules.passive_bp[rank]);
                let mut block: Option<String> = None;
                if realm.index() < t.required_realm.index() {
                    block = Some(format!("需{}境", t.required_realm.label_zh()));
                }
                if let Some(el) = t.requires_element {
                    let ok = match &pd.spiritual_root {
                        dhx_model::character::SpiritualRoot::Single { element } => *element == el,
                        dhx_model::character::SpiritualRoot::Dual { first, second } => {
                            *first == el || *second == el
                        }
                        dhx_model::character::SpiritualRoot::Heavenly => true,
                    };
                    if !ok {
                        block = Some(format!("需{}灵根", el.label_zh()));
                    }
                }
                TechniqueView {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    desc: t.desc.clone(),
                    grade_label: t.grade.label_zh().to_string(),
                    required_realm_label: t.required_realm.label_zh().to_string(),
                    max_realm_label: t.max_realm.label_zh().to_string(),
                    rate_multiplier_bp: t.rate_multiplier_bp,
                    requires_element: t.requires_element.map(|e| e.label_zh().to_string()),
                    combat_summary: scaled.summary_zh(t.requires_element),
                    proficiency: points,
                    mastery_rank: rank as u8,
                    mastery_label: ProficiencyRules::LABELS[rank].to_string(),
                    mastery_next_threshold: if rank < 4 {
                        Some(rules.thresholds[rank + 1])
                    } else {
                        None
                    },
                    mastery_progress_bp: mastery_progress_bp(points, rank, rules),
                    mastery_bonus_bp: rules.passive_bp[rank],
                    mastery_cost_discount: rules.cost_discount[rank],
                    learned,
                    active,
                    can_learn: block.is_none() && !learned,
                    block_reason: block,
                }
            })
            .collect()
    };
    let npcs_view: Vec<NpcDialogView> = {
        let mut q = world.query::<(&Npc,)>();
        let mut list: Vec<NpcDialogView> = q
            .iter(world)
            .map(|(n,)| {
                let topics = n
                    .topics
                    .iter()
                    .map(|tp| {
                        let done = world
                            .resource::<PlayerData>()
                            .topic_flags
                            .iter()
                            .any(|f| f == &format!("{}:{}", n.def_id, tp.id));
                        let mut available = !(tp.once && done);
                        let mut hint: Option<String> = None;
                        if let Some(req) = &tp.require_item {
                            let owned: u32 = world
                                .resource::<PlayerData>()
                                .inventory
                                .iter()
                                .filter(|i| &i.def_id == req)
                                .map(|i| i.quantity)
                                .sum();
                            if owned < tp.require_qty {
                                available = false;
                                let nm = world
                                    .resource::<RegistryRes>()
                                    .0
                                    .item(req)
                                    .map(|d| d.name.clone())
                                    .unwrap_or_else(|| req.clone());
                                hint = Some(format!(
                                    "需 {} ×{}（现有 {}）",
                                    nm, tp.require_qty, owned
                                ));
                            }
                        }
                        NpcTopicView {
                            id: tp.id.clone(),
                            label: tp.label.clone(),
                            done,
                            available,
                            hint,
                        }
                    })
                    .collect();
                NpcDialogView {
                    def_id: n.def_id.clone(),
                    name: n.name.clone(),
                    activity: n.activity.clone(),
                    greeting: n.greeting.clone(),
                    topics,
                }
            })
            .collect();
        list.sort_by(|a, b| a.def_id.cmp(&b.def_id));
        list
    };

    let (pd_active, pd_active_name) = {
        let pd = world.resource::<PlayerData>();
        let reg = world.resource::<RegistryRes>().0.clone();
        let active_id = pd.active_technique.clone().filter(|id| {
            pd.learned_techniques.iter().any(|x| x == id) && reg.technique(id).is_some()
        });
        (
            active_id.clone(),
            active_id
                .as_deref()
                .and_then(|id| reg.technique(id))
                .map(|d| d.name.clone()),
        )
    };

    let player = PlayerView {
        id: dhx_model::ids::EntityId::PLAYER.raw(),
        name: pd_name,
        origin,
        origin_label,
        age,
        spiritual_root: root,
        spiritual_root_label: root_label,
        realm,
        realm_label,
        cultivation: cultivation_view,
        spirit_stones,
        techniques: techniques_view,
        active_technique: pd_active.clone(),
        active_technique_name: pd_active_name.clone(),
        attributes: attrs,
        hp: vitals.hp,
        max_hp: vitals.max_hp,
        mp: vitals.mp,
        max_mp: vitals.max_mp,
        shield: vitals.shield,
        max_shield: vitals.shield.max(0),
        attack: stats.attack,
        defense: stats.defense,
        crit_bp: stats.crit_bp,
        move_speed: stats.move_speed,
        copper,
        karma,
        sin,
        pos,
        facing,
        aim,
        dead: vitals.hp <= 0,
        meditating,
        defending,
        casting: cast.map(|c| CastingView {
            skill: c.skill_id.clone(),
            name: reg
                .skill(&c.skill_id)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| c.skill_id.clone()),
            remaining_ticks: c.recovery_end.saturating_sub(tick) as u32,
        }),
        statuses: statuses
            .iter()
            .map(|s| StatusView {
                kind: s.kind.id().to_string(),
                label: s.kind.label_zh().to_string(),
                remaining_ticks: s.expires_tick.saturating_sub(tick) as u32,
            })
            .collect(),
    };

    // Skills
    let skills: Vec<SkillView> = reg
        .skills()
        .iter()
        .map(|s| {
            let remaining = cooldowns
                .get(&s.id)
                .map(|r| r.saturating_sub(tick))
                .unwrap_or(0);
            let remaining_u32 = u32::try_from(remaining).unwrap_or(u32::MAX);
            SkillView {
                id: s.id.clone(),
                name: s.name.clone(),
                desc: s.desc.clone(),
                hotkey: s.hotkey.clone(),
                mana_cost: {
                    let pd = world.resource::<PlayerData>();
                    let discount = active_technique_def(
                        &reg,
                        pd.active_technique.as_deref(),
                        &pd.learned_techniques,
                    )
                    .map(|tech| {
                        let points = pd.technique_proficiency.get(&tech.id).copied().unwrap_or(0);
                        mastery_cost_discount_for(tech, points, reg.proficiency(), s.element)
                    })
                    .unwrap_or(0);
                    effective_mana_cost(s.mana_cost, discount)
                },
                cooldown_ticks: s.cooldown_ticks,
                cooldown_remaining: remaining_u32,
                ready: remaining == 0 && vitals.mp >= s.mana_cost && vitals.hp > 0,
                element: s.element.map(|e| e.id().to_string()),
            }
        })
        .collect();

    // Inventory & equipment
    let inventory_view: Vec<InventoryItemView> = inventory
        .iter()
        .map(|inst| item_view(&reg, inst, false, &equipment))
        .collect();
    let equipment_view: Vec<EquipmentSlotView> = EquipSlot::ALL
        .iter()
        .map(|slot| EquipmentSlotView {
            slot: *slot,
            label: slot.label_zh().to_string(),
            item: equipment
                .get(*slot)
                .and_then(|id| inventory.iter().find(|i| i.id == id))
                .map(|inst| item_view(&reg, inst, true, &equipment)),
        })
        .collect();

    // Interactable proximity
    let mut nearest: Option<(i64, InteractView)> = None;
    {
        let mut q = world.query::<(&Position, &Interactable)>();
        for (p, it) in q.iter(world) {
            let d = pos.dist(p.0);
            if d <= INTERACT_RADIUS && nearest.as_ref().map(|n| d < n.0).unwrap_or(true) {
                nearest = Some((
                    d,
                    InteractView {
                        kind: it.kind.clone(),
                        target: it.id.clone(),
                        label: it.label.clone(),
                        prompt: if let Some(&due) = world.resource::<HarvestTimes>().0.get(&it.id)
                            && due > clock.world_minute
                        {
                            format!("{} · 还需 {} 分钟再生", it.label, due - clock.world_minute)
                        } else if it.kind == "gather" {
                            format!("按 G 采集{}", it.label)
                        } else {
                            format!("按 G {} ", it.label)
                        },
                    },
                ));
            }
        }
    }
    {
        let mut q = world.query::<(&Position, &Npc)>();
        for (p, npc) in q.iter(world) {
            let d = pos.dist(p.0);
            if d <= INTERACT_RADIUS && nearest.as_ref().map(|n| d < n.0).unwrap_or(true) {
                nearest = Some((
                    d,
                    InteractView {
                        kind: "npc".to_string(),
                        target: npc.def_id.clone(),
                        label: npc.name.clone(),
                        prompt: format!("按 G 与 {} 交谈", npc.name),
                    },
                ));
            }
        }
    }
    let near_board = nearest
        .as_ref()
        .map(|(_, i)| i.kind == "bounty_board")
        .unwrap_or(false);
    let interact = nearest.map(|(_, i)| i);

    // Quests
    let quests: Vec<QuestView> = {
        let ql = world.resource::<QuestLog>();
        ql.quests
            .iter()
            .filter_map(|q| {
                let def = reg.quest(&q.id)?;
                let objectives: Vec<ObjectiveView> = def
                    .objectives
                    .iter()
                    .enumerate()
                    .map(|(i, obj)| {
                        let QuestObjective::Defeat { count, text, .. } = obj;
                        let current = q.progress.get(i).copied().unwrap_or(0);
                        ObjectiveView {
                            text: text.clone(),
                            current,
                            target: *count,
                            done: current >= *count,
                        }
                    })
                    .collect();
                Some(QuestView {
                    id: def.id.clone(),
                    name: def.name.clone(),
                    desc: def.desc.clone(),
                    state: q.state,
                    objectives,
                    reward_text: reward_text(&reg, def),
                    can_accept: q.state == QuestState::Available && near_board,
                    can_claim: q.state == QuestState::Completed && near_board,
                })
            })
            .collect()
    };

    // Entities: enemies, npcs, interactables
    let mut entities: Vec<EntityView> = Vec::new();
    let mut in_combat = false;
    let mut boss_alive = false;
    {
        let mut q = world.query::<(&DomainEntity, &Position, &Vitals, &Enemy)>();
        type EnemyRow = (
            u64,
            Pos,
            i32,
            i32,
            String,
            String,
            bool,
            bool,
            Vec<StatusView>,
            Option<ElementMark>,
        );
        let rows: Vec<EnemyRow> = q
            .iter(world)
            .map(|(id, p, v, en)| {
                (
                    id.0,
                    p.0,
                    v.hp,
                    v.max_hp,
                    en.def_id.clone(),
                    en.state.id().to_string(),
                    en.aggro,
                    en.hidden,
                    en.statuses
                        .iter()
                        .map(|s| StatusView {
                            kind: s.kind.id().to_string(),
                            label: s.kind.label_zh().to_string(),
                            remaining_ticks: s.expires_tick.saturating_sub(tick) as u32,
                        })
                        .collect(),
                    en.mark,
                )
            })
            .collect();
        for (id, epos, hp, max_hp, def_id, state, aggro, hidden, statuses_v, mark) in rows {
            if hp <= 0 {
                continue;
            }
            let Some(def) = reg.enemy(&def_id) else {
                continue;
            };
            if aggro && !hidden {
                in_combat = true;
            }
            if def_id == "enemy.boss.wolf_king" {
                boss_alive = true;
            }
            entities.push(EntityView {
                id,
                kind: "enemy".to_string(),
                def_id,
                name: def.name.clone(),
                pos: epos,
                radius: def.radius,
                hp,
                max_hp,
                state,
                is_boss: def.kind == dhx_content::types::EnemyKind::Boss,
                element: Some(def.element.id().to_string()),
                statuses: statuses_v,
                telegraph: None,
                interact_kind: None,
                label: String::new(),
                hidden,
                activity: None,
                mark: mark
                    .filter(|m| tick < m.expires_tick)
                    .map(|m| ElementMarkView {
                        element: m.element.id().to_string(),
                        label: m.element.label_zh().to_string(),
                        remaining_ticks: m.expires_tick.saturating_sub(tick) as u32,
                    }),
            });
        }
    }
    // Attach telegraph details (second pass over enemies, avoiding borrow conflicts).
    {
        let mut q = world.query::<(&DomainEntity, &Position, &Enemy)>();
        let rows: Vec<(u64, Option<TelegraphView>)> = q
            .iter(world)
            .filter_map(|(id, _p, en)| {
                let tv = match &en.pending {
                    Some(PendingAttack::Slam {
                        hit_at,
                        pos,
                        radius,
                        ..
                    }) if en.state == AiState::Windup => Some(TelegraphView {
                        kind: "circle".to_string(),
                        pos: *pos,
                        radius: *radius,
                        ticks_left: hit_at.saturating_sub(tick) as u32,
                    }),
                    Some(PendingAttack::Charge { hit_at, .. }) if en.state == AiState::Windup => {
                        let def = reg.enemy(&en.def_id)?;
                        let ch = def.boss_charge?;
                        Some(TelegraphView {
                            kind: "line".to_string(),
                            pos: _p.0,
                            radius: ch.speed * ch.max_ticks as i32,
                            ticks_left: hit_at.saturating_sub(tick) as u32,
                        })
                    }
                    _ => None,
                };
                Some((id.0, tv))
            })
            .collect();
        for (id, tv) in rows {
            if let Some(tv) = tv
                && let Some(e) = entities.iter_mut().find(|e| e.id == id)
            {
                e.telegraph = Some(tv);
            }
        }
    }
    {
        let mut q = world.query::<(&DomainEntity, &Position, &Npc)>();
        let rows: Vec<(u64, Pos, String, String, String)> = q
            .iter(world)
            .map(|(id, p, n)| {
                (
                    id.0,
                    p.0,
                    n.def_id.clone(),
                    n.name.clone(),
                    n.activity.clone(),
                )
            })
            .collect();
        for (id, npos, def_id, name, activity) in rows {
            entities.push(EntityView {
                id,
                kind: "npc".to_string(),
                def_id,
                name: name.clone(),
                pos: npos,
                radius: 300,
                hp: 0,
                max_hp: 0,
                state: "idle".to_string(),
                is_boss: false,
                element: None,
                statuses: Vec::new(),
                telegraph: None,
                interact_kind: Some("npc".to_string()),
                label: name,
                hidden: false,
                activity: Some(activity),
                mark: None,
            });
        }
    }
    {
        let mut q = world.query::<(&DomainEntity, &Position, &Interactable)>();
        let rows: Vec<(u64, Pos, String, String, String)> = q
            .iter(world)
            .map(|(id, p, it)| (id.0, p.0, it.id.clone(), it.label.clone(), it.kind.clone()))
            .collect();
        for (id, ipos, def_id, label, kind) in rows {
            let regrowing = world
                .resource::<HarvestTimes>()
                .0
                .get(&def_id)
                .is_some_and(|due| *due > clock.world_minute);
            entities.push(EntityView {
                id,
                kind: "interactable".to_string(),
                def_id,
                name: label.clone(),
                pos: ipos,
                radius: 300,
                hp: 0,
                max_hp: 0,
                state: if regrowing { "regrowing" } else { "idle" }.to_string(),
                is_boss: false,
                element: None,
                statuses: Vec::new(),
                telegraph: None,
                interact_kind: Some(kind),
                label,
                hidden: false,
                activity: None,
                mark: None,
            });
        }
    }

    // Projectiles
    let projectiles: Vec<ProjectileView> = {
        let mut q = world.query::<(&DomainEntity, &Position, &Projectile)>();
        q.iter(world)
            .map(|(id, p, pr)| ProjectileView {
                id: id.0,
                owner: pr.owner,
                skill: pr.skill_id.clone(),
                pos: p.0,
                radius: pr.radius,
                element: pr.element.map(|e| e.id().to_string()),
            })
            .collect()
    };

    // Ground drops
    let drops: Vec<DropView> = {
        let mut q = world.query_filtered::<(&DomainEntity, &Position), With<DropTag>>();
        let ids: Vec<(u64, Pos)> = q.iter(world).map(|(id, p)| (id.0, p.0)).collect();
        let registry = world.resource::<DropRegistry>();
        ids.into_iter()
            .filter_map(|(id, p)| {
                let rec = registry.drops.get(&id)?;
                let def = reg.item(&rec.item_def);
                Some(DropView {
                    id,
                    def_id: rec.item_def.clone(),
                    name: def
                        .map(|d| d.name.clone())
                        .unwrap_or_else(|| rec.item_def.clone()),
                    quantity: rec.quantity,
                    pos: p,
                    rarity: def.map(|d| d.rarity.id().to_string()).unwrap_or_default(),
                })
            })
            .collect()
    };

    // Production view (v0.6.0): recipe availability is read-only; authority stays in systems.rs.
    let stations_near: Vec<String> = {
        let mut q = world.query::<(&Position, &Interactable)>();
        q.iter(world)
            .filter(|(p, _)| pos.dist(p.0) <= INTERACT_RADIUS)
            .map(|(_, it)| it.kind.clone())
            .collect()
    };
    let owned_count = |def_id: &str| -> u32 {
        inventory
            .iter()
            .filter(|i| i.def_id == def_id)
            .fold(0u32, |acc, i| acc.saturating_add(i.quantity))
    };
    let recipe_items = |rows: &[dhx_content::types::RecipeIO]| -> Vec<RecipeItemView> {
        rows.iter()
            .map(|io| RecipeItemView {
                item: io.item.clone(),
                name: reg
                    .item(&io.item)
                    .map(|d| d.name.clone())
                    .unwrap_or_else(|| io.item.clone()),
                qty: io.qty,
                owned: owned_count(&io.item),
            })
            .collect()
    };
    let job_now = world.resource::<PlayerData>().craft_job.clone();
    let recipes_view: Vec<RecipeView> = reg
        .recipes()
        .iter()
        .map(|r| {
            let at = stations_near.iter().any(|k| k == r.station.id());
            let materials_ok = r.inputs.iter().all(|io| owned_count(&io.item) >= io.qty);
            let copper_ok = copper >= r.copper;
            let busy = job_now.is_some();
            let block_reason = if busy {
                Some("已有生产任务进行中".to_string())
            } else if !at {
                Some(format!(
                    "请到{}旁的{}处开工",
                    r.station.label_zh(),
                    r.station.label_zh()
                ))
            } else if !materials_ok {
                Some("材料不足".to_string())
            } else if !copper_ok {
                Some(format!("铜钱不足（需 {}）", r.copper))
            } else {
                None
            };
            RecipeView {
                id: r.id.clone(),
                name: r.name.clone(),
                desc: r.desc.clone(),
                station: r.station.id().to_string(),
                station_label: r.station.label_zh().to_string(),
                copper_cost: r.copper,
                duration_ticks: r.duration_ticks,
                inputs: recipe_items(&r.inputs),
                outputs: recipe_items(&r.outputs),
                has_materials: materials_ok && copper_ok,
                at_station: at,
                can_start: block_reason.is_none(),
                block_reason,
            }
        })
        .collect();
    let job_view = job_now.as_ref().and_then(|job| {
        let def = reg.recipe(&job.recipe_id)?;
        let total = u64::from(def.duration_ticks).max(1);
        let done = tick.saturating_sub(job.started_tick).min(total);
        Some(CraftJobView {
            recipe_id: def.id.clone(),
            name: def.name.clone(),
            station: def.station.id().to_string(),
            station_label: def.station.label_zh().to_string(),
            started_tick: job.started_tick,
            ready_tick: job.ready_tick,
            remaining_ticks: job.ready_tick.saturating_sub(tick).min(u64::from(u32::MAX)) as u32,
            progress_bp: ((done as i128 * 10_000) / total as i128).min(10_000) as i32,
            ready: job.ready,
            outputs: recipe_items(&def.outputs),
            at_station: stations_near.iter().any(|k| k == def.station.id()),
        })
    });
    let production = ProductionView {
        recipes: recipes_view,
        job: job_view,
    };

    ViewSnapshot {
        revision,
        tick: clock.tick,
        map: map_id,
        map_name,
        calendar: Calendar::from_world_minute(clock.world_minute),
        calendar_text: Calendar::from_world_minute(clock.world_minute).text_zh(),
        player,
        entities,
        projectiles,
        drops,
        skills,
        inventory: inventory_view,
        equipment: equipment_view,
        quests,
        interact,
        flags: ViewFlags {
            in_combat,
            near_board,
            boss_alive,
        },
        npcs: npcs_view,
        production,
    }
}

pub fn build_map_view(world: &World, reg: &ContentRegistry) -> MapView {
    let cm = world.resource::<CurrentMap>();
    let map_def = reg.map(&cm.id);
    let mut legend: BTreeMap<String, TileInfo> = BTreeMap::new();
    if let Some(m) = map_def {
        for (ch, kind_id) in &m.legend {
            let blocked = TileKind::from_id(kind_id)
                .map(|k| k.is_blocked())
                .unwrap_or(false);
            legend.insert(
                ch.clone(),
                TileInfo {
                    kind: kind_id.clone(),
                    blocked,
                },
            );
        }
    }
    MapView {
        id: cm.id.clone(),
        name: map_def.map(|m| m.name.clone()).unwrap_or_default(),
        width: cm.width as u32,
        height: cm.height as u32,
        tile_size_px: map_def.map(|m| m.tile_size_px).unwrap_or(32),
        tiles: map_def.map(|m| m.tiles.clone()).unwrap_or_default(),
        legend,
    }
}

#[allow(dead_code)]
fn _unused_item_kind(_k: ItemKind) {}

#[allow(dead_code)]
fn _unused_event(_e: EventKind) {}
