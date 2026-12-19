//! Pure combat and character rules (no ECS, no I/O) so they can be unit tested
//! and reused by the CLI balance tools.

use dhx_content::ContentRegistry;
use dhx_content::types::{QuestDef, StatBonuses};
use dhx_model::Element;
use dhx_model::character::Attributes;
use dhx_model::command::EquipSlot;
use dhx_model::element::element_multiplier_bp;
use dhx_model::save::{Equipment, ItemInstance};
use dhx_model::view::StatBonusesView;

use crate::components::CombatStats;

/// Derived combat stats from final attributes plus equipment bonuses.
pub fn derived_stats(attrs: Attributes, bonus: &StatBonuses) -> (i32, i32, CombatStats) {
    let max_hp = 100 + attrs.constitution * 4 + bonus.max_hp;
    let max_mp = 50 + attrs.spirit_sense * 2 + bonus.max_mp;
    let attack = 8 + attrs.constitution / 5 + bonus.attack;
    let defense = 4 + attrs.constitution / 10 + bonus.defense;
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
    fn element_and_affinity_combine() {
        let bp = element_and_affinity_bp(Some(Element::Wood), Some(Element::Earth), 11_000);
        assert_eq!(bp, 13_750);
        let neutral = element_and_affinity_bp(None, Some(Element::Earth), 10_000);
        assert_eq!(neutral, 10_000);
    }
}
