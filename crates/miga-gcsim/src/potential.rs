//! Potential mode: which teams get their gear optimised, and which published
//! variants a player's weapons allow. Pure functions over gcsim's measurements and
//! the export: nothing here scores or estimates anything.

use crate::analysis::Ranked;
use crate::kqm::Entry;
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

/// The published configuration of `entry` as the Potential first sort simulates it:
/// every member's gear exactly as published, only the constellations are the
/// player's, and the fight has the published length (90 s when unknown) with
/// `iterations` fights. Members the player does not own keep the published value.
pub fn published_config(entry: &Entry, acc: &Account, iterations: u32) -> String {
    let by_key = crate::owned_key_map(acc);
    let cons: BTreeMap<String, u32> = entry
        .team
        .iter()
        .filter_map(|ck| {
            let good = by_key.get(ck)?;
            Some((ck.clone(), acc.character(good)?.constellation))
        })
        .collect();
    let secs = if entry.sim_duration > 0.0 {
        entry.sim_duration
    } else {
        90.0
    };
    let cfg = crate::kqm::with_constellations(&entry.config, &entry.team, &cons);
    crate::with_iterations(&crate::with_duration(&cfg, secs), iterations)
}

/// Whether a measured published variant stays in the ranking: always when the
/// "my weapons only" box is off, else only when the export holds its weapons.
pub fn keep_variant(owned_only: bool, gear: &BTreeMap<String, Gear>, acc: &Account) -> bool {
    !owned_only || weapons_owned(gear, acc)
}

/// `config` with each member's weapon line set to the player's copy of the weapon
/// gcsim put on that member (`gear`: gcsim key → gear): level 90, the copy's
/// refinement. Copies go to the members with the most damage (`dps`: gcsim key →
/// DPS) first, best refinement first. Call only when [`weapons_owned`] is true.
pub fn with_owned_weapons(
    config: &str,
    team: &[String],
    dps: &BTreeMap<String, f64>,
    gear: &BTreeMap<String, Gear>,
    acc: &Account,
) -> String {
    let mut copies: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    for w in &acc.weapons {
        copies.entry(w.key.to_lowercase()).or_default().push(w.refinement);
    }
    for v in copies.values_mut() {
        v.sort_unstable_by(|a, b| b.cmp(a));
    }
    let mut members: Vec<&String> = team.iter().filter(|m| gear.contains_key(*m)).collect();
    members.sort_by(|a, b| {
        let d = |m: &String| dps.get(m).copied().unwrap_or(0.0);
        d(b).total_cmp(&d(a))
    });
    let mut out = config.to_string();
    for m in members {
        let refine = copies
            .get_mut(&gear[m].weapon)
            .and_then(|v| (!v.is_empty()).then(|| v.remove(0)));
        if let Some(r) = refine {
            out = crate::kqm::with_member_weapon(&out, team, m, None, r);
        }
    }
    out
}
