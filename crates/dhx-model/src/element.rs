//! Five elements, generation (相生) and overcoming (相克) relations.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Element {
    Metal,
    Wood,
    Water,
    Fire,
    Earth,
}

impl Element {
    pub const ALL: [Element; 5] = [
        Element::Metal,
        Element::Wood,
        Element::Water,
        Element::Fire,
        Element::Earth,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Element::Metal => "metal",
            Element::Wood => "wood",
            Element::Water => "water",
            Element::Fire => "fire",
            Element::Earth => "earth",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Element::Metal => "金",
            Element::Wood => "木",
            Element::Water => "水",
            Element::Fire => "火",
            Element::Earth => "土",
        }
    }

    pub fn from_id(s: &str) -> Option<Element> {
        match s {
            "metal" => Some(Element::Metal),
            "wood" => Some(Element::Wood),
            "water" => Some(Element::Water),
            "fire" => Some(Element::Fire),
            "earth" => Some(Element::Earth),
            _ => None,
        }
    }

    /// 相克：木克土、土克水、水克火、火克金、金克木。
    pub const fn overcomes(self) -> Element {
        match self {
            Element::Wood => Element::Earth,
            Element::Earth => Element::Water,
            Element::Water => Element::Fire,
            Element::Fire => Element::Metal,
            Element::Metal => Element::Wood,
        }
    }

    /// 相生：木→火→土→金→水→木。
    pub const fn generates(self) -> Element {
        match self {
            Element::Wood => Element::Fire,
            Element::Fire => Element::Earth,
            Element::Earth => Element::Metal,
            Element::Metal => Element::Water,
            Element::Water => Element::Wood,
        }
    }
}

/// 克制倍率：克制 1.25、受克 0.8、其余 1.0（基点，10000 = 1.0）。
pub const ELEMENT_ADVANTAGE_BP: i32 = 12_500;
pub const ELEMENT_DISADVANTAGE_BP: i32 = 8_000;
pub const ELEMENT_NEUTRAL_BP: i32 = 10_000;

pub fn element_multiplier_bp(attacker: Option<Element>, defender: Option<Element>) -> i32 {
    match (attacker, defender) {
        (Some(a), Some(d)) if a.overcomes() == d => ELEMENT_ADVANTAGE_BP,
        (Some(a), Some(d)) if d.overcomes() == a => ELEMENT_DISADVANTAGE_BP,
        _ => ELEMENT_NEUTRAL_BP,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overcoming_cycle_matches_design() {
        assert_eq!(Element::Wood.overcomes(), Element::Earth);
        assert_eq!(Element::Earth.overcomes(), Element::Water);
        assert_eq!(Element::Water.overcomes(), Element::Fire);
        assert_eq!(Element::Fire.overcomes(), Element::Metal);
        assert_eq!(Element::Metal.overcomes(), Element::Wood);
    }

    #[test]
    fn generating_cycle_matches_design() {
        assert_eq!(Element::Wood.generates(), Element::Fire);
        assert_eq!(Element::Fire.generates(), Element::Earth);
        assert_eq!(Element::Earth.generates(), Element::Metal);
        assert_eq!(Element::Metal.generates(), Element::Water);
        assert_eq!(Element::Water.generates(), Element::Wood);
    }

    #[test]
    fn multiplier_is_symmetric() {
        assert_eq!(
            element_multiplier_bp(Some(Element::Wood), Some(Element::Earth)),
            12_500
        );
        assert_eq!(
            element_multiplier_bp(Some(Element::Earth), Some(Element::Wood)),
            8_000
        );
        assert_eq!(
            element_multiplier_bp(Some(Element::Fire), Some(Element::Water)),
            8_000
        );
        assert_eq!(
            element_multiplier_bp(Some(Element::Fire), Some(Element::Wood)),
            10_000
        );
        assert_eq!(element_multiplier_bp(None, Some(Element::Wood)), 10_000);
    }
}
