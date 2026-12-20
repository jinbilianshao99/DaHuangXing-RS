//! Cultivation value types: cultivation progress, breakthrough state machine,
//! lifespan ledger.

use serde::{Deserialize, Serialize};

use crate::realm::{Realm, Stage};

pub const SMALL_REALM_THRESHOLD: u64 = 30_000;
pub const QI_LAYER_THRESHOLD: u64 = 40_000;
pub const BIG_REALM_THRESHOLD: u64 = 120_000;
pub const HIGH_REALM_THRESHOLD: u64 = 360_000;

/// Cultivation threshold for the step `from (realm, stage) → next`.
pub fn step_threshold(realm: Realm, stage: Stage) -> u64 {
    match realm {
        Realm::Mortal => SMALL_REALM_THRESHOLD,
        Realm::QiRefining => match stage {
            Stage::Qi { layer: 9 } => BIG_REALM_THRESHOLD,
            _ => QI_LAYER_THRESHOLD,
        },
        Realm::Foundation | Realm::GoldenCore => match stage {
            Stage::Peak => HIGH_REALM_THRESHOLD,
            _ => BIG_REALM_THRESHOLD,
        },
        Realm::NascentSoul | Realm::SoulFormation => HIGH_REALM_THRESHOLD,
        Realm::Ascended => u64::MAX,
    }
}

/// Whether the step from `(realm, stage)` is a "major realm" breakthrough
/// (炼气九层→筑基、筑基圆满→结丹、结丹圆满→元婴、元婴圆满→化神) requiring 冲关.
pub fn is_major_realm_step(realm: Realm, stage: Stage) -> bool {
    matches!(
        (realm, stage),
        (Realm::QiRefining, Stage::Qi { layer: 9 })
            | (Realm::Foundation, Stage::Peak)
            | (Realm::GoldenCore, Stage::Peak)
            | (Realm::NascentSoul, Stage::Peak)
    )
}

/// Persisted cultivation state of the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cultivation {
    pub realm: Realm,
    pub stage: Stage,
    /// Accumulated cultivation points (修为) since entering the current stage, in
    /// thousandths (1.0 = 1000). Never negative. Fractional accumulation avoids
    /// splitting time into tiny slices and losing progress (design §2.3).
    pub points: i64,
    /// Lifetime gained through pills/events (years) added on top of base lifespan.
    pub lifespan_bonus_years: u32,
    /// Lifetime lost through failures/events (years).
    pub lifespan_penalty_years: u32,
    /// Age in years plus sub-year world minutes since the last birthday.
    pub age_years: u32,
    pub age_minutes: u32,
    /// True once 寿尽 death was already triggered (prevents double-trigger).
    pub lifespan_death_fired: bool,
}

impl Default for Cultivation {
    fn default() -> Self {
        Self {
            realm: Realm::Mortal,
            stage: Stage::Mortal,
            points: 0,
            lifespan_bonus_years: 0,
            lifespan_penalty_years: 0,
            age_years: 16,
            age_minutes: 0,
            lifespan_death_fired: false,
        }
    }
}

impl Cultivation {
    pub fn new(age_years: u32) -> Self {
        Self {
            age_years,
            ..Self::default()
        }
    }

    /// Current step threshold (points needed) for the step to the next state.
    pub fn threshold(&self) -> u64 {
        step_threshold(self.realm, self.stage)
    }

    /// Max lifespan in years: base by realm + bonus - penalty (saturating).
    pub fn max_lifespan_years(&self) -> u32 {
        self.realm
            .lifespan_years()
            .saturating_add(self.lifespan_bonus_years)
            .saturating_sub(self.lifespan_penalty_years)
    }

    /// Whether cultivation points are full (ready to advance/break through).
    pub fn is_full(&self) -> bool {
        self.realm != Realm::Ascended && self.points >= self.threshold() as i64
    }

    /// Whether the current step requires the formal breakthrough procedure.
    pub fn needs_breakthrough(&self) -> bool {
        is_major_realm_step(self.realm, self.stage)
    }

    /// Label like "炼气3层" / "筑基圆满" / "凡人".
    pub fn label(&self) -> String {
        self.stage.label_with_realm(self.realm)
    }
}

/// Persisted record of a breakthrough attempt outcome (for UI / ledger).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BreakthroughRecord {
    pub tick: u64,
    pub from_realm: Realm,
    pub from_stage: Stage,
    pub success: bool,
    pub to_realm: Realm,
    pub to_stage: Stage,
    /// Days consumed by the attempt (world time advanced).
    pub days: u32,
    /// Material consumed (item def id), if any.
    pub material: Option<String>,
    /// Cultivation lost on failure (points, thousandths).
    pub points_lost: i64,
}

/// Why a breakthrough/advance was rejected. Carries a stable code for the bridge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdvanceBlock {
    NotFull,
    NeedsBreakthrough,
    NeedsRealm(String),
    NeedsMaterial(String),
    NeedsPlace,
    LifespanExhausted,
    Dead,
    Ascended,
    /// 尚未修习任何功法。
    NoTechnique,
    /// 当前功法品阶不足，无法突破到指定大境界。
    TechniqueInsufficient(String),
}

impl AdvanceBlock {
    pub const fn code(&self) -> &'static str {
        match self {
            AdvanceBlock::NotFull => "cultivation_not_full",
            AdvanceBlock::NeedsBreakthrough => "needs_breakthrough",
            AdvanceBlock::NeedsRealm(_) => "realm_too_low",
            AdvanceBlock::NeedsMaterial(_) => "missing_material",
            AdvanceBlock::NeedsPlace => "wrong_place",
            AdvanceBlock::LifespanExhausted => "lifespan_exhausted",
            AdvanceBlock::Dead => "dead",
            AdvanceBlock::Ascended => "already_ascended",
            AdvanceBlock::NoTechnique => "no_technique",
            AdvanceBlock::TechniqueInsufficient(_) => "technique_insufficient",
        }
    }
}

/// Cultivation environment: a spirit vein region on a map that multiplies the
/// cultivation rate while the player stands inside.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpiritVein {
    pub map: String,
    pub pos: [i32; 2],
    pub radius_tiles: i32,
    /// Environment multiplier in basis points (10000 = normal).
    pub env_bp: i32,
    pub name: String,
}

/// Cultivation zone kinds that grant an environment multiplier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CultivationPlace {
    None,
    /// 打坐点（凡间静室/蒲团）
    QuietSpot,
    /// 灵脉（灵气浓郁）
    SpiritVein,
}

impl CultivationPlace {
    pub const fn label_zh(self) -> &'static str {
        match self {
            CultivationPlace::None => "—",
            CultivationPlace::QuietSpot => "静室",
            CultivationPlace::SpiritVein => "灵脉",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mortal_then_layers_then_major() {
        let c = Cultivation::default();
        assert_eq!(c.realm, Realm::Mortal);
        assert_eq!(c.threshold(), SMALL_REALM_THRESHOLD);
        assert!(!c.needs_breakthrough());
        let qi = Cultivation {
            realm: Realm::QiRefining,
            stage: Stage::Qi { layer: 1 },
            ..c.clone()
        };
        assert_eq!(qi.threshold(), QI_LAYER_THRESHOLD);
        assert!(!qi.needs_breakthrough());
        let qi9 = Cultivation {
            realm: Realm::QiRefining,
            stage: Stage::Qi { layer: 9 },
            ..c.clone()
        };
        assert!(qi9.needs_breakthrough());
        assert_eq!(qi9.threshold(), BIG_REALM_THRESHOLD);
        let fd = Cultivation {
            realm: Realm::Foundation,
            stage: Stage::Peak,
            ..c.clone()
        };
        assert!(fd.needs_breakthrough());
        assert_eq!(fd.threshold(), HIGH_REALM_THRESHOLD);
    }

    #[test]
    fn lifespan_ledger() {
        let mut c = Cultivation::new(20);
        assert_eq!(c.max_lifespan_years(), 80);
        c.realm = Realm::QiRefining;
        c.lifespan_bonus_years = 10;
        c.lifespan_penalty_years = 2;
        assert_eq!(c.max_lifespan_years(), 128);
    }
}
