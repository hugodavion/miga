//! Layer 1: final stats of an equipped character, outside of combat (what the in-game
//! character screen shows), with a full breakdown of every contribution.
//!
//! Units: every percent stat is a fraction (0.466 = 46.6 %). GOOD artifact substats
//! are written in percent points and are converted here, explicitly.

use miga_account::model::{Artifact, Character, Slot, Weapon};
use miga_gamedata::GameData;
use miga_gamedata::stats::{character_base, weapon_base};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// Stats every character has before any equipment `[VÉRIFIÉ: écran de personnage en jeu]`.
pub const BASELINE: [(&str, f64); 3] = [("critRate_", 0.05), ("critDMG_", 0.5), ("enerRech_", 1.0)];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    Baseline,
    Character,
    WeaponMain,
    WeaponSub,
    /// Unconditional stat part of the weapon passive, at the owned refinement.
    WeaponPassive {
        refinement: u32,
    },
    ArtifactMain {
        slot: Slot,
    },
    ArtifactSub {
        slot: Slot,
    },
    SetBonus {
        set: String,
        pieces: u8,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Contribution {
    pub source: Source,
    pub stat: String,
    pub value: f64,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinalStats {
    /// White numbers of the character screen (character + weapon base).
    pub base_hp: f64,
    pub base_atk: f64,
    pub base_def: f64,
    /// Final values: `hp`, `atk`, `def` are totals; every other key is the summed stat.
    pub totals: BTreeMap<String, f64>,
    pub contributions: Vec<Contribution>,
    /// Data gaps encountered (never silently ignored).
    pub gaps: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct SetBonusEntry {
    set: String,
    pieces: u8,
    stat: String,
    value: f64,
}

#[derive(Debug, Clone, Deserialize)]
struct SetBonusFile {
    entries: Vec<SetBonusEntry>,
}

fn set_bonuses() -> &'static [SetBonusEntry] {
    static DATA: OnceLock<Vec<SetBonusEntry>> = OnceLock::new();
    DATA.get_or_init(|| {
        let f: SetBonusFile =
            serde_json::from_str(include_str!("../../../gamedata/manual/set_bonuses.json"))
                .expect("set_bonuses.json is valid");
        f.entries
    })
}

/// Converts a GOOD substat value (percent points for `_` keys) to an engine value.
pub fn from_good_value(stat: &str, value: f64) -> f64 {
    if stat.ends_with('_') {
        value / 100.0
    } else {
        value
    }
}

pub fn final_stats(
    gd: &GameData,
    ch: &Character,
    weapon: Option<&Weapon>,
    artifacts: &[&Artifact],
) -> FinalStats {
    let mut c: Vec<Contribution> = Vec::new();
    let mut gaps = Vec::new();
    let push = |c: &mut Vec<Contribution>, source: Source, stat: &str, value: f64| {
        if value != 0.0 {
            c.push(Contribution {
                source,
                stat: stat.to_string(),
                value,
            });
        }
    };

    for (stat, v) in BASELINE {
        push(&mut c, Source::Baseline, stat, v);
    }

    let (mut base_hp, mut base_atk, mut base_def) = (0.0, 0.0, 0.0);
    match gd.character(&ch.key) {
        Some(cd) => {
            for (stat, v) in character_base(gd, cd, ch.level, ch.ascension) {
                match stat.as_str() {
                    "hp" => base_hp += v,
                    "atk" => base_atk += v,
                    "def" => base_def += v,
                    _ => push(&mut c, Source::Character, &stat, v),
                }
            }
        }
        None => gaps.push(format!("character {} missing from game data", ch.key)),
    }

    if let Some(w) = weapon {
        match gd.weapon(&w.key) {
            Some(wd) => {
                let stats = weapon_base(gd, wd, w.level, w.ascension);
                for (stat, v) in stats {
                    if stat == "atk" {
                        base_atk += v;
                    } else {
                        push(&mut c, Source::WeaponSub, &stat, v);
                    }
                }
                for (stat, by_r) in &wd.refinement_bonus {
                    if let Some(v) = by_r.get(w.refinement as usize) {
                        push(
                            &mut c,
                            Source::WeaponPassive {
                                refinement: w.refinement,
                            },
                            stat,
                            *v,
                        );
                    }
                }
            }
            None => gaps.push(format!("weapon {} missing from game data", w.key)),
        }
    }

    let mut set_counts: BTreeMap<&str, u8> = BTreeMap::new();
    for a in artifacts {
        *set_counts.entry(a.set_key.as_str()).or_default() += 1;
        let main_key = a.main_stat.good_key();
        match gd
            .artifact_main
            .get(&a.rarity.to_string())
            .and_then(|m| m.get(main_key))
            .and_then(|v| v.get(a.level as usize))
        {
            Some(v) => push(&mut c, Source::ArtifactMain { slot: a.slot }, main_key, *v),
            None => gaps.push(format!(
                "main stat {main_key} for {}★ +{} missing",
                a.rarity, a.level
            )),
        }
        for s in &a.substats {
            let k = s.key.good_key();
            push(
                &mut c,
                Source::ArtifactSub { slot: a.slot },
                k,
                from_good_value(k, s.value),
            );
        }
    }
    for e in set_bonuses() {
        if set_counts
            .get(e.set.as_str())
            .is_some_and(|n| *n >= e.pieces)
        {
            push(
                &mut c,
                Source::SetBonus {
                    set: e.set.clone(),
                    pieces: e.pieces,
                },
                &e.stat,
                e.value,
            );
        }
    }

    let mut sums: BTreeMap<String, f64> = BTreeMap::new();
    for x in &c {
        *sums.entry(x.stat.clone()).or_default() += x.value;
    }
    let get = |k: &str| sums.get(k).copied().unwrap_or(0.0);
    let mut totals: BTreeMap<String, f64> = sums
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "hp" | "atk" | "def" | "hp_" | "atk_" | "def_"))
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    totals.insert("hp".into(), base_hp * (1.0 + get("hp_")) + get("hp"));
    totals.insert("atk".into(), base_atk * (1.0 + get("atk_")) + get("atk"));
    totals.insert("def".into(), base_def * (1.0 + get("def_")) + get("def"));

    FinalStats {
        base_hp,
        base_atk,
        base_def,
        totals,
        contributions: c,
        gaps,
    }
}
