//! Pure combat and character rules (no ECS, no I/O) so they can be unit tested
//! and reused by the CLI balance tools.

use dhx_content::ContentRegistry;
use dhx_content::types::{ProficiencyRules, QuestDef, StatBonuses, TechniqueCombat, TechniqueDef};
use dhx_model::Element;
use dhx_model::character::Attributes;
use dhx_model::command::EquipSlot;
use dhx_model::element::element_multiplier_bp;
use dhx_model::save::{Equipment, ItemInstance};
use dhx_model::view::StatBonusesView;

use crate::components::CombatStats;

/// 五行灵印持续时间（5 秒）。灵印只在敌人存活时保留，反应后消耗。
pub const MARK_DURATION_TICKS: u64 = 300;
/// 相生·共鸣：额外伤害倍率 +20%。
pub const RESONANCE_BONUS_BP: i32 = 12_000;
/// 相生·共鸣：返还灵力（不超过灵力上限）。
pub const RESONANCE_MANA_GAIN: i32 = 5;
/// 相克·破招：额外伤害倍率 +15%。
pub const OVERCOME_BONUS_BP: i32 = 11_500;
/// 相克·破招打断非首领敌人后，其失衡时间（0.8 秒）。
pub const OVERCOME_STAGGER_TICKS: u64 = 48;
/// 寒滞状态下的移动速度倍率（65%，即减速 35%）。
pub const CHILL_SPEED_BP: i32 = 6_500;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElementReactionKind {
    /// 旧印生新法：木印遇火、火印遇土等。
    Resonance,
    /// 新法克旧印：金破木印、水破火印等。
    Overcome,
}

impl ElementReactionKind {
    pub const fn id(self) -> &'static str {
        match self {
            ElementReactionKind::Resonance => "resonance",
            ElementReactionKind::Overcome => "overcome",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            ElementReactionKind::Resonance => "相生·共鸣",
            ElementReactionKind::Overcome => "相克·破招",
        }
    }

    pub const fn bonus_bp(self) -> i32 {
        match self {
            ElementReactionKind::Resonance => RESONANCE_BONUS_BP,
            ElementReactionKind::Overcome => OVERCOME_BONUS_BP,
        }
    }
}

/// 五行连携判定：仅看旧灵印与来袭元素，同元素不触发。
/// 顺序有意义：旧印生新法为相生；新法克旧印为相克；其余只替换灵印。
pub fn reaction_between(old: Element, incoming: Element) -> Option<ElementReactionKind> {
    if old == incoming {
        None
    } else if old.generates() == incoming {
        Some(ElementReactionKind::Resonance)
    } else if incoming.overcomes() == old {
        Some(ElementReactionKind::Overcome)
    } else {
        None
    }
}

/// 以基点倍率放大一个非负整数（四舍五入到整数）。
pub fn scale_bp(value: i32, bp: i32) -> i32 {
    let scaled = i64::from(value.max(0)) * i64::from(bp.max(0));
    i32::try_from((scaled + 5_000) / 10_000).unwrap_or(i32::MAX)
}

/// 当前主修功法定义：必须同时存在于已习得列表与注册表，避免存档篡改或旧档残留 id 产生被动。
pub fn active_technique_def<'a>(
    reg: &'a ContentRegistry,
    active: Option<&str>,
    learned: &[String],
) -> Option<&'a TechniqueDef> {
    let id = active?;
    if !learned.iter().any(|x| x == id) {
        return None;
    }
    reg.technique(id)
}

/// Derived combat stats from final attributes plus equipment and active-technique passives.
pub fn derived_stats_with_technique(
    attrs: Attributes,
    bonus: &StatBonuses,
    combat: Option<&TechniqueCombat>,
) -> (i32, i32, CombatStats) {
    let extra = combat.copied().unwrap_or_default();
    let max_hp = 100 + attrs.constitution * 4 + bonus.max_hp + extra.max_hp;
    let max_mp = 50 + attrs.spirit_sense * 2 + bonus.max_mp + extra.max_mp;
    let attack = 8 + attrs.constitution / 5 + bonus.attack + extra.attack;
    let defense = 4 + attrs.constitution / 10 + bonus.defense + extra.defense;
    let crit_bp = 500 + attrs.luck * 10 + bonus.crit_bp;
    let move_speed = 48 + bonus.move_speed;
    (
        max_hp.max(1),
        max_mp.max(0),
        CombatStats {
            attack,
            defense,
            crit_bp,
            move_speed,
        },
    )
}

/// Derived combat stats without any technique passive (new characters / pure tests).
pub fn derived_stats(attrs: Attributes, bonus: &StatBonuses) -> (i32, i32, CombatStats) {
    derived_stats_with_technique(attrs, bonus, None)
}

/// 累计熟练点对应的档位索引 0..=4（入门/小成/大成/圆满/化境）。
pub fn mastery_rank(points: u64, rules: &ProficiencyRules) -> usize {
    let mut rank = 0usize;
    for (i, threshold) in rules.thresholds.iter().enumerate() {
        if points >= *threshold {
            rank = i;
        }
    }
    rank.min(4)
}

/// 当前档位到下一档的进度基点；化境固定10000。
pub fn mastery_progress_bp(points: u64, rank: usize, rules: &ProficiencyRules) -> i32 {
    if rank >= 4 {
        return 10_000;
    }
    let lo = rules.thresholds[rank];
    let hi = rules.thresholds[rank + 1].max(lo + 1);
    let span = hi - lo;
    let done = points.saturating_sub(lo).min(span);
    ((done as i128 * 10_000) / span as i128).min(10_000) as i32
}

/// 按熟练度倍率缩放主修被动。所有字段走既有整数基点四舍五入，不引入浮点。
pub fn scaled_combat(combat: &TechniqueCombat, passive_bp: i32) -> TechniqueCombat {
    TechniqueCombat {
        max_hp: scale_bp(combat.max_hp, passive_bp),
        max_mp: scale_bp(combat.max_mp, passive_bp),
        attack: scale_bp(combat.attack, passive_bp),
        defense: scale_bp(combat.defense, passive_bp),
        element_damage_bp: scale_bp(combat.element_damage_bp, passive_bp),
        heal_bonus_bp: scale_bp(combat.heal_bonus_bp, passive_bp),
        shield_bonus_bp: scale_bp(combat.shield_bonus_bp, passive_bp),
    }
}

/// 当前主修在某档位下的实际战斗被动。未修功法/无有效主修时返回全零。
pub fn active_scaled_combat(
    tech: &TechniqueDef,
    points: u64,
    rules: &ProficiencyRules,
) -> TechniqueCombat {
    let rank = mastery_rank(points, rules);
    scaled_combat(&tech.combat, rules.passive_bp[rank])
}

/// 主修功法是否与一次带元素的神通/伤害匹配：限定元素的功法只匹配同元素；无元素要求的通用功法匹配任意元素。
pub fn technique_matches_element(tech: &TechniqueDef, element: Option<Element>) -> bool {
    match tech.requires_element {
        Some(required) => element == Some(required),
        None => element.is_some(),
    }
}

/// 当前主修档位对某项神通的灵力消耗减免。通用功法作用于所有神通；限定元素功法仅作用于同元素神通。
pub fn mastery_cost_discount_for(
    tech: &TechniqueDef,
    points: u64,
    rules: &ProficiencyRules,
    skill_element: Option<Element>,
) -> i32 {
    let applies = match tech.requires_element {
        Some(required) => skill_element == Some(required),
        None => true,
    };
    if applies {
        rules.cost_discount[mastery_rank(points, rules)]
    } else {
        0
    }
}

pub fn effective_mana_cost(base_cost: i32, discount: i32) -> i32 {
    base_cost.saturating_sub(discount.max(0)).max(0)
}

pub fn add_bonuses(a: &StatBonuses, b: &StatBonuses) -> StatBonuses {
    StatBonuses {
        attack: a.attack + b.attack,
        defense: a.defense + b.defense,
        max_hp: a.max_hp + b.max_hp,
        max_mp: a.max_mp + b.max_mp,
        move_speed: a.move_speed + b.move_speed,
        crit_bp: a.crit_bp + b.crit_bp,
    }
}

/// Sum of bonuses from every equipped item. Unknown definitions contribute nothing.
pub fn equipment_bonuses(
    reg: &ContentRegistry,
    eq: &Equipment,
    inv: &[ItemInstance],
) -> StatBonuses {
    let mut total = StatBonuses::default();
    for slot in EquipSlot::ALL {
        if let Some(id) = eq.get(slot)
            && let Some(inst) = inv.iter().find(|i| i.id == id)
            && let Some(def) = reg.item(&inst.def_id)
        {
            total = add_bonuses(&total, &def.bonuses);
        }
    }
    total
}

pub fn bonuses_view(b: &StatBonuses) -> StatBonusesView {
    StatBonusesView {
        attack: b.attack,
        defense: b.defense,
        max_hp: b.max_hp,
        max_mp: b.max_mp,
        move_speed: b.move_speed,
        crit_bp: b.crit_bp,
    }
}

/// Core damage formula (design §3.2):
/// D = A × K × E × C × 100 / (100 + R), with integer basis-point multipliers and
/// a single rounding step at the end to avoid compounding truncation error.
///
/// - `attack`: attacker attack power
/// - `multiplier_bp`: skill / attack multiplier (10000 = 1.0)
/// - `element_bp`: element × spiritual-root affinity combined multiplier
/// - `is_crit`: 1.5× critical hit
/// - `defense`: defender defense (clamped at 0)
/// - `defending`: defender is holding guard (0.5×)
pub fn compute_damage(
    attack: i32,
    multiplier_bp: i32,
    element_bp: i32,
    is_crit: bool,
    defense: i32,
    defending: bool,
) -> i32 {
    let a = i128::from(attack.max(0));
    if a == 0 {
        return 0;
    }
    let k = i128::from(multiplier_bp.max(0));
    let e = i128::from(element_bp.max(0));
    let c: i128 = if is_crit { 15_000 } else { 10_000 };
    let d: i128 = if defending { 5_000 } else { 10_000 };
    let r = i128::from(defense.max(0));
    let numerator = a * k * e * c * d * 100;
    // Four basis-point multipliers (K, E, crit, guard) each divide by 10000.
    let denominator = 10_000i128 * 10_000 * 10_000 * 10_000 * (100 + r);
    let out = (numerator + denominator / 2) / denominator;
    i32::try_from(out.max(1)).unwrap_or(i32::MAX)
}

/// Combined element × affinity multiplier in basis points.
pub fn element_and_affinity_bp(
    attacker_element: Option<Element>,
    defender_element: Option<Element>,
    affinity_bp: i32,
) -> i32 {
    let elem = element_multiplier_bp(attacker_element, defender_element);
    (i64::from(elem) * i64::from(affinity_bp.max(1)) / 10_000) as i32
}

/// Human readable reward summary used by the quest UI.
pub fn reward_text(reg: &ContentRegistry, quest: &QuestDef) -> String {
    let mut parts: Vec<String> = Vec::new();
    if quest.reward.copper > 0 {
        parts.push(format!("铜钱×{}", quest.reward.copper));
    }
    for stack in &quest.reward.items {
        let name = reg
            .item(&stack.item)
            .map(|d| d.name.clone())
            .unwrap_or_else(|| stack.item.clone());
        parts.push(format!("{name}×{}", stack.quantity));
    }
    if quest.reward.karma > 0 {
        parts.push(format!("功德+{}", quest.reward.karma));
    }
    if parts.is_empty() {
        "无".to_string()
    } else {
        parts.join("、")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dhx_model::character::Attributes;

    #[test]
    fn derived_stats_from_balanced_attributes() {
        let attrs = Attributes::balanced();
        let (hp, mp, stats) = derived_stats(attrs, &StatBonuses::default());
        assert_eq!(hp, 300);
        assert_eq!(mp, 150);
        assert_eq!(stats.attack, 18);
        assert_eq!(stats.defense, 9);
        assert_eq!(stats.crit_bp, 1000);
        assert_eq!(stats.move_speed, 48);
    }

    #[test]
    fn damage_formula_is_deterministic_and_bounded() {
        // A=18, K=1.0, E=1.0, no crit, R=9 -> 18*100/109 = 16.51 -> 17
        assert_eq!(compute_damage(18, 10_000, 10_000, false, 9, false), 17);
        // defending halves: 18*100/(2*109) = 8.26 -> 8
        assert_eq!(compute_damage(18, 10_000, 10_000, false, 9, true), 8);
        // crit 1.5x: 24.77 -> 25
        assert_eq!(compute_damage(18, 10_000, 10_000, true, 9, false), 25);
        // element advantage 1.25x
        assert_eq!(compute_damage(18, 12_500, 12_500, false, 0, false), 28);
        // zero attack never deals damage; huge defense never below 1
        assert_eq!(compute_damage(0, 10_000, 10_000, false, 0, false), 0);
        assert_eq!(
            compute_damage(1, 10_000, 10_000, false, 1_000_000, false),
            1
        );
    }

    #[test]
    fn element_reactions_follow_generation_and_overcoming() {
        use ElementReactionKind::{Overcome, Resonance};
        assert_eq!(
            reaction_between(Element::Wood, Element::Fire),
            Some(Resonance)
        );
        assert_eq!(
            reaction_between(Element::Metal, Element::Water),
            Some(Resonance)
        );
        assert_eq!(
            reaction_between(Element::Water, Element::Wood),
            Some(Resonance)
        );
        assert_eq!(
            reaction_between(Element::Wood, Element::Metal),
            Some(Overcome)
        );
        assert_eq!(
            reaction_between(Element::Fire, Element::Water),
            Some(Overcome)
        );
        assert_eq!(
            reaction_between(Element::Metal, Element::Fire),
            Some(Overcome)
        );
        assert_eq!(reaction_between(Element::Wood, Element::Wood), None);
        assert_eq!(reaction_between(Element::Wood, Element::Water), None);
        assert_eq!(
            reaction_between(Element::Water, Element::Earth),
            Some(Overcome)
        );
        assert_eq!(reaction_between(Element::Earth, Element::Water), None);
    }

    #[test]
    fn technique_passives_extend_derived_stats() {
        let attrs = Attributes::balanced();
        let base = StatBonuses::default();
        let (hp0, mp0, s0) = derived_stats(attrs, &base);
        let yinqi = TechniqueCombat {
            max_mp: 20,
            ..TechniqueCombat::default()
        };
        let (hp1, mp1, s1) = derived_stats_with_technique(attrs, &base, Some(&yinqi));
        assert_eq!((hp1, mp1), (hp0, mp0 + 20));
        assert_eq!(s1.attack, s0.attack);
        let jingang = TechniqueCombat {
            max_hp: 60,
            defense: 5,
            ..TechniqueCombat::default()
        };
        let (hp2, mp2, s2) = derived_stats_with_technique(attrs, &base, Some(&jingang));
        assert_eq!((hp2, mp2), (hp0 + 60, mp0));
        assert_eq!(s2.defense, s0.defense + 5);
        let fentian = TechniqueCombat {
            max_mp: 10,
            attack: 2,
            element_damage_bp: 2000,
            ..TechniqueCombat::default()
        };
        let (_, mp3, s3) = derived_stats_with_technique(attrs, &base, Some(&fentian));
        assert_eq!(mp3, mp0 + 10);
        assert_eq!(s3.attack, s0.attack + 2);
    }

    #[test]
    fn technique_combat_summary_is_readable() {
        let changchun = TechniqueCombat {
            max_hp: 40,
            element_damage_bp: 1000,
            heal_bonus_bp: 3000,
            ..TechniqueCombat::default()
        };
        assert_eq!(
            changchun.summary_zh(Some(Element::Wood)),
            "气血上限+40 · 木系直接伤害+10% · 回春治疗+30%"
        );
        assert_eq!(TechniqueCombat::default().summary_zh(None), "无战斗加成");
    }

    #[test]
    fn scale_bp_rounds_to_nearest_integer() {
        assert_eq!(scale_bp(100, 12_000), 120);
        assert_eq!(scale_bp(17, 11_500), 20);
        assert_eq!(scale_bp(1, 11_500), 1);
        assert_eq!(scale_bp(0, 12_000), 0);
        assert_eq!(scale_bp(100, 6_500), 65);
    }

    #[test]
    fn mastery_ranks_progress_scaling_and_cost_discount_are_deterministic() {
        let rules = ProficiencyRules::default();
        for (points, expected) in [
            (0, 0),
            (59, 0),
            (60, 1),
            (179, 1),
            (180, 2),
            (419, 2),
            (420, 3),
            (839, 3),
            (840, 4),
            (9999, 4),
        ] {
            assert_eq!(mastery_rank(points, &rules), expected, "points {points}");
        }
        assert_eq!(rules.cap(), 840);
        assert_eq!(mastery_progress_bp(30, 0, &rules), 5_000);
        assert_eq!(mastery_progress_bp(120, 1, &rules), 5_000);
        assert_eq!(mastery_progress_bp(840, 4, &rules), 10_000);
        let base = TechniqueCombat {
            max_hp: 40,
            max_mp: 20,
            attack: 2,
            defense: 5,
            element_damage_bp: 1000,
            heal_bonus_bp: 3000,
            shield_bonus_bp: 2000,
        };
        assert_eq!(scaled_combat(&base, rules.passive_bp[0]), base);
        let r1 = scaled_combat(&base, rules.passive_bp[1]);
        assert_eq!(
            (r1.max_hp, r1.max_mp, r1.attack, r1.defense),
            (44, 22, 2, 6)
        );
        assert_eq!(
            (r1.element_damage_bp, r1.heal_bonus_bp, r1.shield_bonus_bp),
            (1100, 3300, 2200)
        );
        let r4 = scaled_combat(&base, rules.passive_bp[4]);
        assert_eq!(
            (r4.max_hp, r4.max_mp, r4.attack, r4.defense),
            (60, 30, 3, 8)
        );
        assert_eq!(
            (r4.element_damage_bp, r4.heal_bonus_bp, r4.shield_bonus_bp),
            (1500, 4500, 3000)
        );
        assert_eq!(effective_mana_cost(12, 1), 11);
        assert_eq!(effective_mana_cost(2, 4), 0);
        assert_eq!(effective_mana_cost(0, 4), 0);
    }

    #[test]
    fn element_and_affinity_combine() {
        let bp = element_and_affinity_bp(Some(Element::Wood), Some(Element::Earth), 11_000);
        assert_eq!(bp, 13_750);
        let neutral = element_and_affinity_bp(None, Some(Element::Earth), 10_000);
        assert_eq!(neutral, 10_000);
    }
}
