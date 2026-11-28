//! Base stats from level curves and ascension bonuses (no weapon, artifacts or buffs).
//!
//! Formula (standard, mirrored by every calculator): `base × curve[level] +
//! ascension_bonus[phase]`. Stats without a level curve (e.g. the ascension stat such
//! as Bennett's Energy Recharge) come from the ascension bonus only.

use crate::{CharacterData, GameData, WeaponData};
use std::collections::BTreeMap;

/// Highest ascension phase reachable at `level` (20/40/50/60/70/80 caps).
/// At a cap level the character may be ascended or not; callers that care pass the
/// phase explicitly.
pub fn max_ascension_for_level(level: u32) -> u32 {
    match level {
        0..=20 => 0,
        21..=40 => 1,
        41..=50 => 2,
        51..=60 => 3,
        61..=70 => 4,
        71..=80 => 5,
        _ => 6,
    }
}

fn curve_value(curves: &BTreeMap<String, Vec<f64>>, curve: &str, level: u32) -> Option<f64> {
    curves.get(curve)?.get(level as usize).copied()
}

/// Character base stats (stat key → value; percent stats as fractions).
pub fn character_base(
    gd: &GameData,
    c: &CharacterData,
    level: u32,
    ascension: u32,
) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for lc in &c.level_curves {
        if let Some(m) = curve_value(&gd.char_curves, &lc.curve, level) {
            *out.entry(lc.stat.clone()).or_default() += lc.base * m;
        }
    }
    add_ascension(&mut out, &c.ascension_bonus, ascension);
    out
}

/// Weapon stats at a level/ascension (main stat and substat; refinement-based passive
/// stats are separate, see [`WeaponData::refinement_bonus`]).
pub fn weapon_base(
    gd: &GameData,
    w: &WeaponData,
    level: u32,
    ascension: u32,
) -> BTreeMap<String, f64> {
    let mut out = BTreeMap::new();
    for sc in std::iter::once(&w.main_stat).chain(w.sub_stat.iter()) {
        if let Some(m) = curve_value(&gd.weapon_curves, &sc.curve, level) {
            *out.entry(sc.stat.clone()).or_default() += sc.base * m;
        }
    }
    add_ascension(&mut out, &w.ascension_bonus, ascension);
    out
}

fn add_ascension(
    out: &mut BTreeMap<String, f64>,
    bonus: &BTreeMap<String, Vec<f64>>,
    ascension: u32,
) {
    for (stat, by_phase) in bonus {
        if let Some(v) = by_phase.get(ascension as usize) {
            if *v != 0.0 || out.contains_key(stat) {
                *out.entry(stat.clone()).or_default() += v;
            } else {
                out.entry(stat.clone()).or_insert(0.0);
            }
        }
    }
}
