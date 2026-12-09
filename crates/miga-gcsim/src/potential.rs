//! Potential mode: which teams get their gear optimised, and which published
//! variants a player's weapons allow. Pure functions over gcsim's measurements and
//! the export: nothing here scores or estimates anything.

use crate::analysis::Ranked;
use crate::result::Gear;
use miga_account::Account;
use std::collections::BTreeMap;

/// The main DPS of a team: the member with the most damage in gcsim's measurement
/// (the same rule as the "one team per carry" filter of the interface).
pub fn carry_of(character_dps: &BTreeMap<String, f64>) -> Option<&str> {
    character_dps
        .iter()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map(|(k, _)| k.as_str())
}

/// For each main DPS, its `per_carry` best teams among those fought on `targets`
/// targets, best first. Groups come in the order their best team appears in
/// `ranked`, so a ranking sorted by DPS stays sorted by DPS.
pub fn top_per_carry(ranked: &[Ranked], targets: u32, per_carry: usize) -> Vec<&Ranked> {
    let mut groups: Vec<(&str, Vec<&Ranked>)> = Vec::new();
    for r in ranked.iter().filter(|r| r.targets == targets) {
        let Some(c) = carry_of(&r.character_dps) else {
            continue;
        };
        match groups.iter_mut().find(|(k, _)| *k == c) {
            Some((_, v)) => v.push(r),
            None => groups.push((c, vec![r])),
        }
    }
    groups
        .into_iter()
        .flat_map(|(_, mut v)| {
            v.sort_by(|a, b| b.dps.total_cmp(&a.dps));
            v.truncate(per_carry);
            v
        })
        .collect()
}

/// Whether the export holds every weapon gcsim put on a published variant, in enough
/// copies for the whole team (two members on the same weapon need two copies).
/// `gear` uses gcsim's canonical keys, which are the export's keys in lowercase.
pub fn weapons_owned(gear: &BTreeMap<String, Gear>, acc: &Account) -> bool {
    let mut owned: BTreeMap<String, usize> = BTreeMap::new();
    for w in &acc.weapons {
        *owned.entry(w.key.to_lowercase()).or_default() += 1;
    }
    let mut needed: BTreeMap<&str, usize> = BTreeMap::new();
    for g in gear.values() {
        *needed.entry(g.weapon.as_str()).or_default() += 1;
    }
    needed
        .into_iter()
        .all(|(w, n)| owned.get(w).copied().unwrap_or(0) >= n)
}
