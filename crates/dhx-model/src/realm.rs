//! Cultivation realm. Stage subdivisions (炼气九层 / 筑基前中后圆满) arrive with M3.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Realm {
    #[default]
    Mortal,
    QiRefining,
    Foundation,
    GoldenCore,
    NascentSoul,
    SoulFormation,
    Ascended,
}

impl Realm {
    pub const fn id(self) -> &'static str {
        match self {
            Realm::Mortal => "mortal",
            Realm::QiRefining => "qi_refining",
            Realm::Foundation => "foundation",
            Realm::GoldenCore => "golden_core",
            Realm::NascentSoul => "nascent_soul",
            Realm::SoulFormation => "soul_formation",
            Realm::Ascended => "ascended",
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Realm::Mortal => "凡人",
            Realm::QiRefining => "炼气",
            Realm::Foundation => "筑基",
            Realm::GoldenCore => "结丹",
            Realm::NascentSoul => "元婴",
            Realm::SoulFormation => "化神",
            Realm::Ascended => "飞升",
        }
    }

    /// Base lifespan in years (design balance seed values).
    pub const fn lifespan_years(self) -> u32 {
        match self {
            Realm::Mortal => 80,
            Realm::QiRefining => 120,
            Realm::Foundation => 250,
            Realm::GoldenCore => 500,
            Realm::NascentSoul => 1000,
            Realm::SoulFormation => 2000,
            Realm::Ascended => 0,
        }
    }
}
