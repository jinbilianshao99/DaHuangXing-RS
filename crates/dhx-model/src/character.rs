//! Character creation model: origin, spiritual root and attributes.

use serde::{Deserialize, Serialize};

use crate::element::Element;

pub const ATTRIBUTE_MIN: i32 = 1;
pub const ATTRIBUTE_MAX: i32 = 100;
pub const ATTRIBUTE_BASE: i32 = 50;
/// Free points distributable above the base value at character creation.
pub const CREATION_POOL: i32 = 10;
pub const AGE_MIN: u32 = 16;
pub const AGE_MAX: u32 = 30;
pub const NAME_MAX_CHARS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Attributes {
    /// 根骨
    pub constitution: i32,
    /// 悟性
    pub comprehension: i32,
    /// 气运
    pub luck: i32,
    /// 神识
    pub spirit_sense: i32,
    /// 气质
    pub charisma: i32,
}

impl Attributes {
    pub const fn balanced() -> Self {
        Self {
            constitution: ATTRIBUTE_BASE,
            comprehension: ATTRIBUTE_BASE,
            luck: ATTRIBUTE_BASE,
            spirit_sense: ATTRIBUTE_BASE,
            charisma: ATTRIBUTE_BASE,
        }
    }

    pub const fn sum(&self) -> i32 {
        self.constitution + self.comprehension + self.luck + self.spirit_sense + self.charisma
    }

    pub const fn add(&self, other: &Attributes) -> Attributes {
        Attributes {
            constitution: self.constitution + other.constitution,
            comprehension: self.comprehension + other.comprehension,
            luck: self.luck + other.luck,
            spirit_sense: self.spirit_sense + other.spirit_sense,
            charisma: self.charisma + other.charisma,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// 农家
    Farmer,
    /// 孤儿
    Orphan,
    /// 商贾
    Merchant,
    /// 武者
    MartialArtist,
    /// 修仙世家
    CultivationClan,
}

impl Origin {
    pub const ALL: [Origin; 5] = [
        Origin::Farmer,
        Origin::Orphan,
        Origin::Merchant,
        Origin::MartialArtist,
        Origin::CultivationClan,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Origin::Farmer => "farmer",
            Origin::Orphan => "orphan",
            Origin::Merchant => "merchant",
            Origin::MartialArtist => "martial_artist",
            Origin::CultivationClan => "cultivation_clan",
        }
    }

    pub fn from_id(s: &str) -> Option<Origin> {
        match s {
            "farmer" => Some(Origin::Farmer),
            "orphan" => Some(Origin::Orphan),
            "merchant" => Some(Origin::Merchant),
            "martial_artist" => Some(Origin::MartialArtist),
            "cultivation_clan" => Some(Origin::CultivationClan),
            _ => None,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Origin::Farmer => "农家",
            Origin::Orphan => "孤儿",
            Origin::Merchant => "商贾",
            Origin::MartialArtist => "武者",
            Origin::CultivationClan => "修仙世家",
        }
    }

    pub const fn desc_zh(self) -> &'static str {
        match self {
            Origin::Farmer => "耕作为生，身骨强健，随身带着柴刀与伤药。",
            Origin::Orphan => "孤苦无依却气运不浅，脚上草鞋走遍山野。",
            Origin::Merchant => "通晓买卖，囊中殷实，一身布衣与玉佩。",
            Origin::MartialArtist => "习武多年，根骨与悟性俱佳，佩铁剑。",
            Origin::CultivationClan => "世家子弟，神识出众，得青木剑与布衣。",
        }
    }

    /// Attribute modifiers granted on top of the allocated attributes.
    pub const fn attribute_modifiers(self) -> Attributes {
        let zero = Attributes {
            constitution: 0,
            comprehension: 0,
            luck: 0,
            spirit_sense: 0,
            charisma: 0,
        };
        match self {
            Origin::Farmer => Attributes {
                constitution: 5,
                ..zero
            },
            Origin::Orphan => Attributes { luck: 5, ..zero },
            Origin::Merchant => Attributes {
                charisma: 5,
                ..zero
            },
            Origin::MartialArtist => Attributes {
                constitution: 3,
                comprehension: 2,
                ..zero
            },
            Origin::CultivationClan => Attributes {
                spirit_sense: 3,
                comprehension: 2,
                ..zero
            },
        }
    }

    pub const fn starting_copper(self) -> u32 {
        match self {
            Origin::Farmer => 30,
            Origin::Orphan => 10,
            Origin::Merchant => 120,
            Origin::MartialArtist => 40,
            Origin::CultivationClan => 80,
        }
    }

    /// Starting kit as (item definition id, quantity).
    pub const fn starting_items(self) -> &'static [(&'static str, u32)] {
        match self {
            Origin::Farmer => &[("item.potion_heal", 1), ("item.blade_rusty", 1)],
            Origin::Orphan => &[("item.cloth_shoes", 1), ("item.potion_heal", 1)],
            Origin::Merchant => &[("item.cloth_robe", 1), ("item.jade_pendant", 1)],
            Origin::MartialArtist => &[("item.iron_sword", 1), ("item.cloth_robe", 1)],
            Origin::CultivationClan => &[("item.greenwood_sword", 1), ("item.cloth_robe", 1)],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SpiritualRoot {
    Single { element: Element },
    Dual { first: Element, second: Element },
    Heavenly,
}

impl Default for SpiritualRoot {
    fn default() -> Self {
        SpiritualRoot::Single {
            element: Element::Wood,
        }
    }
}

impl SpiritualRoot {
    pub fn elements(&self) -> Vec<Element> {
        match self {
            SpiritualRoot::Single { element } => vec![*element],
            SpiritualRoot::Dual { first, second } => vec![*first, *second],
            SpiritualRoot::Heavenly => Element::ALL.to_vec(),
        }
    }

    pub fn label_zh(&self) -> String {
        match self {
            SpiritualRoot::Single { element } => format!("{}灵根", element.label_zh()),
            SpiritualRoot::Dual { first, second } => {
                format!("双灵根·{}{}", first.label_zh(), second.label_zh())
            }
            SpiritualRoot::Heavenly => "天灵根".to_string(),
        }
    }

    /// Matching-element skill damage bonus (basis points). Heavenly root matches all elements.
    pub fn affinity_bp(&self, element: Element) -> i32 {
        match self {
            SpiritualRoot::Single { element: e } => {
                if *e == element {
                    11_000
                } else {
                    10_000
                }
            }
            SpiritualRoot::Dual { first, second } => {
                if *first == element || *second == element {
                    11_000
                } else {
                    10_000
                }
            }
            SpiritualRoot::Heavenly => 11_500,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if let SpiritualRoot::Dual { first, second } = self
            && first == second
        {
            return Err("双灵根的两个属性不能相同".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterProfile {
    pub name: String,
    pub origin: Origin,
    pub age: u32,
    pub spiritual_root: SpiritualRoot,
    pub attributes: Attributes,
}

impl CharacterProfile {
    /// Validate every creation constraint; returns a human readable reason on failure.
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("姓名不能为空".to_string());
        }
        if name.chars().count() > NAME_MAX_CHARS {
            return Err(format!("姓名不能超过 {NAME_MAX_CHARS} 个字"));
        }
        if name.chars().any(|c| c.is_control()) {
            return Err("姓名包含非法字符".to_string());
        }
        if !(AGE_MIN..=AGE_MAX).contains(&self.age) {
            return Err(format!("初始年龄必须在 {AGE_MIN}–{AGE_MAX} 之间"));
        }
        self.spiritual_root.validate()?;
        for (label, value) in [
            ("根骨", self.attributes.constitution),
            ("悟性", self.attributes.comprehension),
            ("气运", self.attributes.luck),
            ("神识", self.attributes.spirit_sense),
            ("气质", self.attributes.charisma),
        ] {
            if !(ATTRIBUTE_MIN..=ATTRIBUTE_MAX).contains(&value) {
                return Err(format!(
                    "{label} 必须在 {ATTRIBUTE_MIN}–{ATTRIBUTE_MAX} 之间"
                ));
            }
        }
        let pool_limit = ATTRIBUTE_BASE * 5 + CREATION_POOL;
        if self.attributes.sum() > pool_limit {
            return Err(format!(
                "初始属性总和不能超过 {pool_limit}（基础 50×5 + 可分配 {CREATION_POOL} 点）"
            ));
        }
        Ok(())
    }

    /// Final attributes after origin modifiers (clamped to legal bounds).
    pub fn final_attributes(&self) -> Attributes {
        let m = self.origin.attribute_modifiers();
        Attributes {
            constitution: (self.attributes.constitution + m.constitution)
                .clamp(ATTRIBUTE_MIN, ATTRIBUTE_MAX),
            comprehension: (self.attributes.comprehension + m.comprehension)
                .clamp(ATTRIBUTE_MIN, ATTRIBUTE_MAX),
            luck: (self.attributes.luck + m.luck).clamp(ATTRIBUTE_MIN, ATTRIBUTE_MAX),
            spirit_sense: (self.attributes.spirit_sense + m.spirit_sense)
                .clamp(ATTRIBUTE_MIN, ATTRIBUTE_MAX),
            charisma: (self.attributes.charisma + m.charisma).clamp(ATTRIBUTE_MIN, ATTRIBUTE_MAX),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> CharacterProfile {
        CharacterProfile {
            name: "林青".to_string(),
            origin: Origin::Farmer,
            age: 18,
            spiritual_root: SpiritualRoot::Single {
                element: Element::Wood,
            },
            attributes: Attributes::balanced(),
        }
    }

    #[test]
    fn balanced_profile_is_valid() {
        assert!(profile().validate().is_ok());
    }

    #[test]
    fn empty_or_long_name_rejected() {
        let mut p = profile();
        p.name = "   ".to_string();
        assert!(p.validate().is_err());
        p.name = "一二三四五六七八九十一二三四五六七".to_string();
        assert!(p.validate().is_err());
    }

    #[test]
    fn age_and_pool_bounds_enforced() {
        let mut p = profile();
        p.age = 15;
        assert!(p.validate().is_err());
        p.age = 30;
        assert!(p.validate().is_ok());
        p.attributes.constitution = 61;
        assert!(p.validate().is_err());
        p.attributes.constitution = 60;
        assert!(p.validate().is_ok());
    }

    #[test]
    fn dual_root_must_differ() {
        let mut p = profile();
        p.spiritual_root = SpiritualRoot::Dual {
            first: Element::Wood,
            second: Element::Wood,
        };
        assert!(p.validate().is_err());
    }

    #[test]
    fn origin_modifiers_apply() {
        let p = profile();
        let f = p.final_attributes();
        assert_eq!(f.constitution, 55);
        assert_eq!(f.luck, 50);
    }
}
