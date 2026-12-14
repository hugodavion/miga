//! Potential mode: which teams get their gear optimised, and which published
//! variants a player's weapons allow. Pure functions over gcsim's measurements and
//! the export: nothing here scores or estimates anything.

use crate::analysis::Ranked;
use crate::kqm::Entry;
use crate::optimize::{NotOptimizable, SolverAdvice};
use crate::result::Gear;
use miga_account::Account;
use miga_account::model::Slot;
use serde::{Deserialize, Serialize};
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
        copies
            .entry(w.key.to_lowercase())
            .or_default()
            .push(w.refinement);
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

/// What the optimiser kept for one member: weapon copy and the five artifacts (in
/// `Slot::ALL` order), as indexes into the export.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberBuild {
    /// GOOD key.
    pub character: String,
    pub weapon: usize,
    pub pieces: [usize; 5],
}

/// A set bonus a member gets: `pieces` is 4 or 2, the game's bonus thresholds.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetBonus {
    pub set: String,
    pub pieces: u8,
}

/// What an optimised member wears, read from the export: the weapon copy with its
/// refinement, and the set bonuses of its five pieces.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberGear {
    pub character: String,
    pub weapon: String,
    pub refinement: u32,
    pub sets: Vec<SetBonus>,
}

/// Resolves a kept member build against the export. `None` when the weapon index is
/// not in the export: better no line than a wrong weapon. An empty slot
/// (`usize::MAX`) or an unknown piece index adds nothing.
pub fn member_gear(acc: &Account, m: &MemberBuild) -> Option<MemberGear> {
    let w = acc.weapons.get(m.weapon)?;
    let mut count: BTreeMap<&str, u8> = BTreeMap::new();
    for a in m.pieces.iter().filter_map(|&i| acc.artifacts.get(i)) {
        *count.entry(a.set_key.as_str()).or_default() += 1;
    }
    // 4 pieces give the 4-piece bonus (a 5th adds nothing); 2 or 3 give the 2-piece one.
    let mut sets: Vec<SetBonus> = count
        .into_iter()
        .filter(|&(_, n)| n >= 2)
        .map(|(set, n)| SetBonus {
            set: set.to_string(),
            pieces: if n >= 4 { 4 } else { 2 },
        })
        .collect();
    // Bigger bonus first; the map already gave key order for ties (sort is stable).
    sets.sort_by(|a, b| b.pieces.cmp(&a.pieces));
    Some(MemberGear {
        character: m.character.clone(),
        weapon: w.key.clone(),
        refinement: w.refinement,
        sets,
    })
}

/// The optimised build kept for one team: every member wearing owned gear (`members`
/// is empty only when the team is not optimisable). `dps` is gcsim's measure of the
/// team with these builds at `iterations` fights (0 when not optimisable).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PotentialBuild {
    pub entry_id: String,
    /// GOOD keys of the members the solver worked on.
    pub team: Vec<String>,
    pub dps: f64,
    pub sd: f64,
    pub iterations: u64,
    pub members: Vec<MemberBuild>,
    /// Unix seconds when it was computed.
    pub created: u64,
    #[serde(default)]
    pub not_optimizable: Option<NotOptimizable>,
}

/// The export as the Potential tools see a team after "Optimiser": the team raised
/// to level 90 like every Potential simulation, each rebuilt member wearing its kept
/// weapon (level 90, the copy's refinement) and artifacts. Team members without a
/// kept build wear nothing: no gear is invented for them.
pub fn potential_account(acc: &Account, build: &PotentialBuild) -> Account {
    let mut a = crate::analysis::with_max_levels(acc, &build.team);
    for w in a.weapons.iter_mut() {
        if w.equipped_by
            .as_ref()
            .is_some_and(|h| build.team.contains(h))
        {
            w.equipped_by = None;
        }
    }
    for x in a.artifacts.iter_mut() {
        if x.equipped_by
            .as_ref()
            .is_some_and(|h| build.team.contains(h))
        {
            x.equipped_by = None;
        }
    }
    for m in &build.members {
        a = crate::optimize::with_full_build(&a, &m.character, m.weapon, &m.pieces);
        if let Some(w) = a.weapons.get_mut(m.weapon) {
            w.level = w.level.max(90);
            w.ascension = w.ascension.max(6);
        }
    }
    a
}

/// The build to keep from a finished solve. `solved`: the account the solver
/// returned (it wears the rebuilt members' gear).
pub fn build_from(
    entry_id: &str,
    advice: &SolverAdvice,
    solved: &Account,
    created: u64,
) -> PotentialBuild {
    let changed: &[String] = advice
        .combined
        .as_ref()
        .map_or(&[], |c| c.changed.as_slice());
    let members = changed
        .iter()
        .filter_map(|c| {
            let (weapon, _) = solved.weapon_of(c)?;
            let mut pieces = [usize::MAX; 5];
            for (ai, x) in solved.artifacts_of(c) {
                pieces[Slot::ALL.iter().position(|s| *s == x.slot)?] = ai;
            }
            (!pieces.contains(&usize::MAX)).then(|| MemberBuild {
                character: c.clone(),
                weapon,
                pieces,
            })
        })
        .collect();
    // The team's measure with the builds kept; the published build's when none won.
    let (dps, sd, iterations) = match (&advice.combined, advice.members.first()) {
        (Some(c), _) => (c.dps, c.sd, c.iterations),
        (None, Some(m)) => m
            .builds
            .first()
            .map_or((0.0, 0.0, 0), |b| (b.base_dps, b.base_sd, b.iterations)),
        (None, None) => (0.0, 0.0, 0),
    };
    PotentialBuild {
        entry_id: entry_id.to_string(),
        team: advice.members.iter().map(|m| m.character.clone()).collect(),
        dps,
        sd,
        iterations,
        members,
        created,
        not_optimizable: advice.not_optimizable.clone(),
    }
}
