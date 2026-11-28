//! Layer 2: elemental reaction formulas.
//!
//! Sources: Genshin Optimizer formula code (MIT, pinned commit in
//! `gamedata/manual/reaction_level_multipliers.json`), cross-checked against
//! well-known published values in tests. Lunar and Stellar reactions are flagged
//! `verified: false` until a primary source confirms them (see docs/ENGINE_DESIGN.md).

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Family {
    /// Multiplies the triggering hit (Vaporize, Melt).
    Amplifying,
    /// Adds flat damage to the triggering hit (Spread, Aggravate).
    Additive,
    /// Separate damage instance scaling on level and EM; ignores DEF.
    Transformative,
    /// Crystallize: creates a shield, deals no damage.
    Shield,
    /// Lunar reactions (Nod-Krai): separate formula, can crit.
    Lunar,
    /// Stellar Glimmer reactions.
    Stellar,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionDef {
    pub key: &'static str,
    pub family: Family,
    /// Elements that combine into the reaction.
    pub elements: &'static [&'static str],
    /// Reaction multiplier (transformative/additive/lunar), or `None` when it depends
    /// on the triggering element (amplifying) or on the talent (direct lunar/stellar).
    pub multiplier: Option<f64>,
    /// Amplifying only: (trigger element, multiplier).
    pub amp_variants: &'static [(&'static str, f64)],
    /// Element of the damage (RES applied), when fixed.
    pub damage_element: Option<&'static str>,
    /// Can crit by default (Lunar/Stellar), or only with special buffs.
    pub crit: CritRule,
    pub verified: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CritRule {
    Never,
    OnlyWithSpecificBuffs,
    UsesCharacterCrit,
}

use CritRule::*;
use Family::*;

pub const REACTIONS: &[ReactionDef] = &[
    ReactionDef {
        key: "vaporize",
        family: Amplifying,
        elements: &["hydro", "pyro"],
        multiplier: None,
        amp_variants: &[("hydro", 2.0), ("pyro", 1.5)],
        damage_element: None,
        crit: UsesCharacterCrit,
        verified: true,
    },
    ReactionDef {
        key: "melt",
        family: Amplifying,
        elements: &["pyro", "cryo"],
        multiplier: None,
        amp_variants: &[("pyro", 2.0), ("cryo", 1.5)],
        damage_element: None,
        crit: UsesCharacterCrit,
        verified: true,
    },
    ReactionDef {
        key: "aggravate",
        family: Additive,
        elements: &["electro", "dendro"],
        multiplier: Some(1.15),
        amp_variants: &[],
        damage_element: Some("electro"),
        crit: UsesCharacterCrit,
        verified: true,
    },
    ReactionDef {
        key: "spread",
        family: Additive,
        elements: &["dendro", "electro"],
        multiplier: Some(1.25),
        amp_variants: &[],
        damage_element: Some("dendro"),
        crit: UsesCharacterCrit,
        verified: true,
    },
    ReactionDef {
        key: "overloaded",
        family: Transformative,
        elements: &["pyro", "electro"],
        multiplier: Some(2.75),
        amp_variants: &[],
        damage_element: Some("pyro"),
        crit: Never,
        verified: true,
    },
    ReactionDef {
        key: "superconduct",
        family: Transformative,
        elements: &["cryo", "electro"],
        multiplier: Some(1.5),
        amp_variants: &[],
        damage_element: Some("cryo"),
        crit: Never,
        verified: true,
    },
    ReactionDef {
        key: "electrocharged",
        family: Transformative,
        elements: &["electro", "hydro"],
        multiplier: Some(2.0),
        amp_variants: &[],
        damage_element: Some("electro"),
        crit: Never,
        verified: true,
    },
    ReactionDef {
        key: "shattered",
        family: Transformative,
        elements: &["cryo", "geo"],
        multiplier: Some(3.0),
        amp_variants: &[],
        damage_element: Some("physical"),
        crit: Never,
        verified: true,
    },
    ReactionDef {
        key: "swirl",
        family: Transformative,
        elements: &["anemo", "pyro", "hydro", "electro", "cryo"],
        multiplier: Some(0.6),
        amp_variants: &[],
        damage_element: None,
        crit: OnlyWithSpecificBuffs,
        verified: true,
    },
    ReactionDef {
        key: "burning",
        family: Transformative,
        elements: &["pyro", "dendro"],
        multiplier: Some(0.25),
        amp_variants: &[],
        damage_element: Some("pyro"),
        crit: OnlyWithSpecificBuffs,
        verified: true,
    },
    ReactionDef {
        key: "bloom",
        family: Transformative,
        elements: &["dendro", "hydro"],
        multiplier: Some(2.0),
        amp_variants: &[],
        damage_element: Some("dendro"),
        crit: OnlyWithSpecificBuffs,
        verified: true,
    },
    ReactionDef {
        key: "hyperbloom",
        family: Transformative,
        elements: &["electro", "dendro core"],
        multiplier: Some(3.0),
        amp_variants: &[],
        damage_element: Some("dendro"),
        crit: OnlyWithSpecificBuffs,
        verified: true,
    },
    ReactionDef {
        key: "burgeon",
        family: Transformative,
        elements: &["pyro", "dendro core"],
        multiplier: Some(3.0),
        amp_variants: &[],
        damage_element: Some("dendro"),
        crit: OnlyWithSpecificBuffs,
        verified: true,
    },
    ReactionDef {
        key: "crystallize",
        family: Shield,
        elements: &["geo", "pyro", "hydro", "electro", "cryo"],
        multiplier: None,
        amp_variants: &[],
        damage_element: None,
        crit: Never,
        verified: true,
    },
    ReactionDef {
        key: "lunarcharged",
        family: Lunar,
        elements: &["electro", "hydro"],
        multiplier: None,
        amp_variants: &[],
        damage_element: Some("electro"),
        crit: UsesCharacterCrit,
        verified: false,
    },
    ReactionDef {
        key: "lunarbloom",
        family: Lunar,
        elements: &["dendro", "hydro"],
        multiplier: None,
        amp_variants: &[],
        damage_element: Some("dendro"),
        crit: UsesCharacterCrit,
        verified: false,
    },
    ReactionDef {
        key: "lunarcrystallize",
        family: Lunar,
        elements: &["hydro", "geo"],
        multiplier: None,
        amp_variants: &[],
        damage_element: Some("geo"),
        crit: UsesCharacterCrit,
        verified: false,
    },
    ReactionDef {
        key: "stellarconduct",
        family: Stellar,
        elements: &["cryo", "electro"],
        multiplier: None,
        amp_variants: &[],
        damage_element: None,
        crit: UsesCharacterCrit,
        verified: false,
    },
    ReactionDef {
        key: "stellarswirl",
        family: Stellar,
        elements: &["cryo", "anemo"],
        multiplier: None,
        amp_variants: &[],
        damage_element: None,
        crit: UsesCharacterCrit,
        verified: false,
    },
];

pub fn reaction(key: &str) -> Option<&'static ReactionDef> {
    REACTIONS.iter().find(|r| r.key == key)
}

#[derive(Deserialize)]
struct LevelTables {
    transformative: Vec<f64>,
    crystallize: Vec<f64>,
}

fn tables() -> &'static LevelTables {
    static T: OnceLock<LevelTables> = OnceLock::new();
    T.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../gamedata/manual/reaction_level_multipliers.json"
        ))
        .expect("reaction_level_multipliers.json is valid")
    })
}

/// Level multiplier of the reacting character (transformative, additive, lunar).
pub fn level_multiplier(level: u32) -> f64 {
    tables()
        .transformative
        .get(level as usize)
        .copied()
        .unwrap_or(f64::NAN)
}

pub fn crystallize_level_multiplier(level: u32) -> f64 {
    tables()
        .crystallize
        .get(level as usize)
        .copied()
        .unwrap_or(f64::NAN)
}

/// EM bonus of amplifying reactions: 25/9 × EM / (EM + 1400).
pub fn em_bonus_amplifying(em: f64) -> f64 {
    25.0 / 9.0 * em / (em + 1400.0)
}

/// EM bonus of additive reactions: 5 × EM / (EM + 1200).
pub fn em_bonus_additive(em: f64) -> f64 {
    5.0 * em / (em + 1200.0)
}

/// EM bonus of transformative reactions: 16 × EM / (EM + 2000).
pub fn em_bonus_transformative(em: f64) -> f64 {
    16.0 * em / (em + 2000.0)
}

/// EM bonus of Lunar and Stellar reactions: 6 × EM / (EM + 2000) (unverified).
pub fn em_bonus_lunar(em: f64) -> f64 {
    6.0 * em / (em + 2000.0)
}

/// EM bonus of the Crystallize shield: 40/9 × EM / (EM + 1400).
pub fn em_bonus_crystallize(em: f64) -> f64 {
    40.0 / 9.0 * em / (em + 1400.0)
}

/// Enemy RES multiplier (RES as a fraction, after reductions).
pub fn res_multiplier(res: f64) -> f64 {
    if res < 0.0 {
        1.0 - res / 2.0
    } else if res < 0.75 {
        1.0 - res
    } else {
        1.0 / (4.0 * res + 1.0)
    }
}

/// Enemy DEF multiplier for direct damage.
pub fn def_multiplier(
    char_level: u32,
    enemy_level: u32,
    def_reduction: f64,
    def_ignore: f64,
) -> f64 {
    let c = char_level as f64 + 100.0;
    let e = (enemy_level as f64 + 100.0) * (1.0 - def_reduction.min(0.9)) * (1.0 - def_ignore);
    (c / (c + e)).min(1.0)
}

/// Inputs shared by reaction calculations.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionInput {
    pub char_level: u32,
    pub em: f64,
    /// Reaction-specific DMG bonus (e.g. 4pc Crimson Witch), as a fraction.
    pub reaction_bonus: f64,
    /// Enemy RES to the damage element, as a fraction.
    pub enemy_res: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionResult {
    pub key: &'static str,
    pub family: Family,
    /// Non-crit damage of one reaction instance (transformative), flat damage added
    /// to the hit (additive), damage multiplier of the hit (amplifying, per trigger),
    /// or shield HP (crystallize). `None` when the talent provides the base.
    pub value: Option<f64>,
    pub amp_by_trigger: Vec<(&'static str, f64)>,
    pub em_bonus: f64,
    pub level_multiplier: f64,
    pub verified: bool,
}

/// Evaluates what a reaction does for the given inputs.
pub fn evaluate(def: &'static ReactionDef, i: ReactionInput) -> ReactionResult {
    let lm = level_multiplier(i.char_level);
    let res = res_multiplier(i.enemy_res);
    let (em_bonus, value, amp, lvl) = match def.family {
        Amplifying => {
            let b = em_bonus_amplifying(i.em);
            let amp = def
                .amp_variants
                .iter()
                .map(|(e, m)| (*e, m * (1.0 + b + i.reaction_bonus)))
                .collect();
            (b, None, amp, lm)
        }
        Additive => {
            let b = em_bonus_additive(i.em);
            (
                b,
                def.multiplier
                    .map(|m| m * lm * (1.0 + b + i.reaction_bonus)),
                vec![],
                lm,
            )
        }
        Transformative => {
            let b = em_bonus_transformative(i.em);
            (
                b,
                def.multiplier
                    .map(|m| m * lm * (1.0 + b + i.reaction_bonus) * res),
                vec![],
                lm,
            )
        }
        Shield => {
            let b = em_bonus_crystallize(i.em);
            let cm = crystallize_level_multiplier(i.char_level);
            (b, Some(cm * (1.0 + b + i.reaction_bonus)), vec![], cm)
        }
        Lunar | Stellar => {
            // Base damage depends on the triggering talent or on per-reaction constants
            // that are not yet confirmed by a primary source: only the EM bonus is given.
            (em_bonus_lunar(i.em), None, vec![], lm)
        }
    };
    ReactionResult {
        key: def.key,
        family: def.family,
        value,
        amp_by_trigger: amp,
        em_bonus,
        level_multiplier: lvl,
        verified: def.verified,
    }
}
