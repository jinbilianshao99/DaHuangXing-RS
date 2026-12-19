//! Cultivation realm and stage. `Realm + Stage` forms a validated pair
//! (design §2.2): 凡人一境；炼气九层；筑基/结丹/元婴/化神 前·中·后·圆满；飞升为结局。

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

/// Realm stage. QiRefining uses `Qi(u8)` in 1..=9; the other realms use Early/Middle/Late/Peak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[derive(Default)]
pub enum Stage {
    #[default]
    Mortal,
    Qi {
        layer: u8,
    },
    Early,
    Middle,
    Late,
    Peak,
    Ascended,
}

impl Realm {
    /// All realms in cultivation order (凡人 → 化神; 飞升 is an ending and not part of the ladder).
    pub const LADDER: [Realm; 6] = [
        Realm::Mortal,
        Realm::QiRefining,
        Realm::Foundation,
        Realm::GoldenCore,
        Realm::NascentSoul,
        Realm::SoulFormation,
    ];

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

    /// Base lifespan in years (design balance seed values). 0 = beyond mortal lifespan.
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

    /// Index in the ladder (Mortal=0 .. SoulFormation=5; Ascended=6).
    pub const fn index(self) -> u8 {
        match self {
            Realm::Mortal => 0,
            Realm::QiRefining => 1,
            Realm::Foundation => 2,
            Realm::GoldenCore => 3,
            Realm::NascentSoul => 4,
            Realm::SoulFormation => 5,
            Realm::Ascended => 6,
        }
    }

    pub fn from_index(i: u8) -> Option<Realm> {
        match i {
            0 => Some(Realm::Mortal),
            1 => Some(Realm::QiRefining),
            2 => Some(Realm::Foundation),
            3 => Some(Realm::GoldenCore),
            4 => Some(Realm::NascentSoul),
            5 => Some(Realm::SoulFormation),
            6 => Some(Realm::Ascended),
            _ => None,
        }
    }

    /// The first stage of this realm (if the realm has stages).
    pub const fn first_stage(self) -> Option<Stage> {
        match self {
            Realm::Mortal => Some(Stage::Mortal),
            Realm::QiRefining => Some(Stage::Qi { layer: 1 }),
            Realm::Foundation | Realm::GoldenCore | Realm::NascentSoul | Realm::SoulFormation => {
                Some(Stage::Early)
            }
            Realm::Ascended => Some(Stage::Ascended),
        }
    }

    /// The last stage of this realm (its "peak").
    pub const fn last_stage(self) -> Option<Stage> {
        match self {
            Realm::Mortal => Some(Stage::Mortal),
            Realm::QiRefining => Some(Stage::Qi { layer: 9 }),
            Realm::Foundation | Realm::GoldenCore | Realm::NascentSoul | Realm::SoulFormation => {
                Some(Stage::Peak)
            }
            Realm::Ascended => Some(Stage::Ascended),
        }
    }

    /// Whether `stage` is a legal stage of this realm.
    pub fn accepts(self, stage: Stage) -> bool {
        match (self, stage) {
            (Realm::Mortal, Stage::Mortal) => true,
            (Realm::QiRefining, Stage::Qi { layer }) => (1..=9).contains(&layer),
            (
                Realm::Foundation | Realm::GoldenCore | Realm::NascentSoul | Realm::SoulFormation,
                s,
            ) => {
                matches!(s, Stage::Early | Stage::Middle | Stage::Late | Stage::Peak)
            }
            (Realm::Ascended, Stage::Ascended) => true,
            _ => false,
        }
    }

    /// Next stage within the same realm; None when at the realm's last stage.
    pub fn next_stage(self, stage: Stage) -> Option<Stage> {
        if !self.accepts(stage) {
            return None;
        }
        match stage {
            Stage::Mortal | Stage::Ascended => None,
            Stage::Qi { layer } => {
                if layer < 9 {
                    Some(Stage::Qi { layer: layer + 1 })
                } else {
                    None
                }
            }
            Stage::Early => Some(Stage::Middle),
            Stage::Middle => Some(Stage::Late),
            Stage::Late => Some(Stage::Peak),
            Stage::Peak => None,
        }
    }

    /// The (realm, stage) reached after a successful breakthrough from this state.
    pub fn next_breakthrough(self, stage: Stage) -> Option<(Realm, Stage)> {
        if !self.accepts(stage) {
            return None;
        }
        if let Some(next) = self.next_stage(stage) {
            return Some((self, next));
        }
        let next_realm = Realm::from_index(self.index() + 1)?;
        next_realm.first_stage().map(|s| (next_realm, s))
    }
}

impl Stage {
    pub fn label_zh(&self) -> String {
        match self {
            Stage::Mortal => "凡胎".to_string(),
            Stage::Qi { layer } => format!("{layer}层"),
            Stage::Early => "前期".to_string(),
            Stage::Middle => "中期".to_string(),
            Stage::Late => "后期".to_string(),
            Stage::Peak => "圆满".to_string(),
            Stage::Ascended => "超脱".to_string(),
        }
    }

    pub fn label_with_realm(&self, realm: Realm) -> String {
        match (realm, self) {
            (Realm::Mortal, _) => "凡人".to_string(),
            (Realm::QiRefining, Stage::Qi { layer }) => format!("炼气{layer}层"),
            (r, s) => format!("{}{}", r.label_zh(), s.label_zh()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_pairs_are_validated() {
        assert!(Realm::Mortal.accepts(Stage::Mortal));
        assert!(Realm::QiRefining.accepts(Stage::Qi { layer: 9 }));
        assert!(!Realm::QiRefining.accepts(Stage::Qi { layer: 0 }));
        assert!(!Realm::QiRefining.accepts(Stage::Qi { layer: 10 }));
        assert!(!Realm::QiRefining.accepts(Stage::Early));
        assert!(Realm::Foundation.accepts(Stage::Peak));
        assert!(!Realm::Foundation.accepts(Stage::Mortal));
        assert!(Realm::Ascended.accepts(Stage::Ascended));
    }

    #[test]
    fn breakthrough_chain_walks_the_ladder() {
        let mut state = (Realm::Mortal, Stage::Mortal);
        let mut steps = 0;
        while let Some(next) = state.0.next_breakthrough(state.1) {
            state = next;
            steps += 1;
            assert!(state.0.accepts(state.1));
            if state == (Realm::SoulFormation, Stage::Peak) {
                break;
            }
        }
        // Mortal→Qi1, Qi1→Qi2..Qi9 (8), Qi9→Foundation Early, Foundation 4 stages, ...:
        // 1 + 8 + 1 + 3 + 1 + 3 + 1 + 3 + 1 + 3 = 24 steps to reach 化神圆满
        assert_eq!(state, (Realm::SoulFormation, Stage::Peak));
        assert_eq!(steps, 25);
        // From 化神圆满 the ladder ends at 飞升 (ending realm).
        assert_eq!(
            state.0.next_breakthrough(state.1),
            Some((Realm::Ascended, Stage::Ascended))
        );
    }

    #[test]
    fn labels_are_readable() {
        assert_eq!(
            Stage::Qi { layer: 3 }.label_with_realm(Realm::QiRefining),
            "炼气3层"
        );
        assert_eq!(Stage::Peak.label_with_realm(Realm::Foundation), "筑基圆满");
        assert_eq!(Stage::Mortal.label_with_realm(Realm::Mortal), "凡人");
    }
}
