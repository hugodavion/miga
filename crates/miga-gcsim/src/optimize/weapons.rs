//! Weapons: for each member of a team, every weapon the player owns and the member
//! can wield (best copy: highest refinement, then level; never a copy a teammate
//! holds) is tried at `iterations` fights; the current weapon and the best other one
//! are then confirmed at `confirm_iterations` fights.

use super::{Options, fight_config, measure};
use crate::analysis::Measured;
use crate::kqm::Entry;
use crate::{Problem, char_key};
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One weapon tried on one member: the team's DPS with it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponTrial {
    /// GOOD weapon key, and the owned copy tried.
    pub weapon: String,
    pub refinement: u32,
    pub level: u32,
    /// The member holds it in the export.
    pub current: bool,
    /// Who holds this copy in the export, when it is someone else (outside the team).
    pub held_by: Option<String>,
    /// Team DPS (mean and spread) and the fights it rests on; `None` when gcsim
    /// could not simulate it (weapon unknown to gcsim, refused, too long).
    pub dps: Option<f64>,
    pub sd: Option<f64>,
    pub iterations: u64,
    /// Why it was not simulated, when it was not.
    #[serde(default)]
    pub problems: Vec<Problem>,
    /// The same copy raised to level 90 (ascension 6), measured apart, when it is
    /// below 90 in the export. Never used to rank or to choose.
    #[serde(default)]
    pub at90: Option<Level90>,
}

/// Team DPS with a weapon copy raised to level 90.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Level90 {
    pub dps: f64,
    pub sd: f64,
    pub iterations: u64,
}

/// The account with weapon copy `weapon` raised to level 90 (ascension 6).
pub fn at_level_90(acc: &Account, weapon: usize) -> Account {
    let mut a = acc.clone();
    a.weapons[weapon].level = 90;
    a.weapons[weapon].ascension = 6;
    a
}

/// Every weapon tried on one member, best first.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberWeapons {
    /// GOOD character key.
    pub character: String,
    pub trials: Vec<WeaponTrial>,
    /// Confirmed gain of the best other weapon over the current one (team DPS, at
    /// the confirmation fights); `None` when no other weapon measured higher.
    pub gain: Option<f64>,
    /// What gcsim measured with the current weapon and with the best other one.
    #[serde(default)]
    pub before: Option<super::Why>,
    #[serde(default)]
    pub after: Option<super::Why>,
}

/// The owned copies worth trying on `character`: one per weapon key (highest
/// refinement, then level), of its weapon type, not held by another member of
/// `team` (GOOD keys). The copy it holds now comes first.
pub fn candidates(gd: &GameData, acc: &Account, character: &str, team: &[String]) -> Vec<usize> {
    let Some(kind) = gd.character(character).map(|c| c.weapon_type) else {
        return Vec::new();
    };
    let current = acc.weapon_of(character).map(|(i, _)| i);
    let mut best: BTreeMap<&str, usize> = BTreeMap::new();
    for (i, w) in acc.weapons.iter().enumerate() {
        if gd.weapon(&w.key).is_none_or(|d| d.weapon_type != kind) {
            continue;
        }
        let held_by_teammate = w
            .equipped_by
            .as_deref()
            .is_some_and(|h| h != character && team.iter().any(|t| t == h));
        if held_by_teammate {
            continue;
        }
        let better = |j: usize| {
            let o = &acc.weapons[j];
            (w.refinement, w.level) > (o.refinement, o.level)
        };
        match best.get(w.key.as_str()) {
            Some(&j) if Some(j) == current || !better(j) => {}
            _ => {
                best.insert(&w.key, i);
            }
        }
    }
    // The current weapon's key always uses the copy held now.
    if let Some(c) = current {
        best.insert(&acc.weapons[c].key, c);
    }
    let mut out: Vec<usize> = best.into_values().collect();
    out.sort_by_key(|i| (Some(*i) != current, acc.weapons[*i].key.clone()));
    out
}

/// The account with weapon copy `weapon` on `character` (its current weapon, and the
/// copy's previous holder, left without it).
pub fn with_weapon(acc: &Account, character: &str, weapon: usize) -> Account {
    let mut a = acc.clone();
    for w in a.weapons.iter_mut() {
        if w.equipped_by.as_deref() == Some(character) {
            w.equipped_by = None;
        }
    }
    a.weapons[weapon].equipped_by = Some(character.to_string());
    a
}

/// One weapon tried: member, weapon copy, raised to 90 or as exported, measurement
/// or why it could not be simulated.
type Trial = (String, usize, bool, Result<Measured, Vec<Problem>>);

/// Tries every candidate weapon on every owned member of `entry`'s team. `None`
/// when cancelled; otherwise one result per member, and the new measurements.
pub fn weapons(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(Vec<MemberWeapons>, BTreeMap<String, Measured>)> {
    let owned: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect();
    let team: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    let targets: Vec<String> = team
        .iter()
        .filter(|c| {
            opts.only_character
                .as_deref()
                .is_none_or(|o| o.is_empty() || o == c.as_str())
        })
        .cloned()
        .collect();
    // Every (member, weapon copy) to try, as exported and, below level 90, raised to 90.
    let jobs: Vec<(String, usize, bool)> = targets
        .iter()
        .flat_map(|c| {
            candidates(gd, acc, c, &team)
                .into_iter()
                .flat_map(move |w| {
                    let raise = acc.weapons[w].level < 90;
                    std::iter::once((c.clone(), w, false))
                        .chain(raise.then(|| (c.clone(), w, true)))
                })
        })
        .collect();
    let total = jobs.len() + 2 * targets.len();
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let trials: Mutex<Vec<Trial>> = Mutex::new(Vec::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    std::thread::scope(|s| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, done, new, trials, stopped) =
                (&jobs, &next, &done, &new, &trials, &stopped);
            s.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((c, wi, raised)) = jobs.get(i) else {
                        break;
                    };
                    let a = with_weapon(acc, c, *wi);
                    let a = if *raised { at_level_90(&a, *wi) } else { a };
                    let r = match fight_config(gd, &a, entry, opts.iterations) {
                        Err(p) => Err(p),
                        Ok(cfg) => measure(gcsim, &cfg, &workdir.join(format!("w{w}")), opts, new)
                            .ok_or_else(Vec::new),
                    };
                    trials
                        .lock()
                        .expect("trials")
                        .push((c.clone(), *wi, *raised, r));
                    progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
                }
            });
        }
    });
    if stopped() {
        return None;
    }
    let trials = trials.into_inner().expect("trials");
    let current = |c: &str| acc.weapon_of(c).map(|(i, _)| i);
    let mut out = Vec::new();
    for c in &targets {
        let mut list: Vec<WeaponTrial> = trials
            .iter()
            .filter(|(m, _, raised, _)| m == c && !raised)
            .map(|(_, wi, _, r)| {
                let w = &acc.weapons[*wi];
                let (dps, sd, iterations, problems) = match r {
                    Ok(m) => (Some(m.dps.mean), Some(m.dps.sd), m.iterations, Vec::new()),
                    Err(p) => (None, None, 0, p.clone()),
                };
                WeaponTrial {
                    weapon: w.key.clone(),
                    refinement: w.refinement,
                    level: w.level,
                    current: Some(*wi) == current(c),
                    held_by: w.equipped_by.clone().filter(|h| h != c),
                    dps,
                    sd,
                    iterations,
                    problems,
                    at90: trials
                        .iter()
                        .find(|(m, j, raised, _)| m == c && j == wi && *raised)
                        .and_then(|(_, _, _, r)| r.as_ref().ok())
                        .map(|m| Level90 {
                            dps: m.dps.mean,
                            sd: m.dps.sd,
                            iterations: m.iterations,
                        }),
                }
            })
            .collect();
        list.sort_by(|a, b| b.dps.unwrap_or(-1.0).total_cmp(&a.dps.unwrap_or(-1.0)));
        // Confirmation: the current weapon and the best other one, many fights.
        let best_other = list.iter().position(|t| !t.current && t.dps.is_some());
        let mut gain = None;
        let (mut before, mut after) = (None, None);
        if let (Some(cur_i), Some(bi)) = (current(c), best_other) {
            let cur_dps = list.iter().find(|t| t.current).and_then(|t| t.dps);
            if cur_dps.is_some_and(|d| list[bi].dps.unwrap_or(0.0) > d) {
                let other = acc
                    .weapons
                    .iter()
                    .position(|w| {
                        w.key == list[bi].weapon
                            && w.refinement == list[bi].refinement
                            && w.level == list[bi].level
                    })
                    .unwrap_or(cur_i);
                let mut confirmed = Vec::new();
                for wi in [cur_i, other] {
                    if stopped() {
                        return None;
                    }
                    let a = with_weapon(acc, c, wi);
                    let m = fight_config(gd, &a, entry, opts.confirm_iterations)
                        .ok()
                        .and_then(|cfg| measure(gcsim, &cfg, &workdir.join("confirm"), opts, &new));
                    progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
                    confirmed.push(m);
                }
                if let [Some(cur), Some(alt)] = &confirmed[..] {
                    gain = Some(alt.dps.mean - cur.dps.mean);
                    before = Some(super::Why::of(cur, acc, c));
                    after = Some(super::Why::of(alt, &with_weapon(acc, c, other), c));
                    if let Some(t) = list.iter_mut().find(|t| t.current) {
                        t.dps = Some(cur.dps.mean);
                        t.sd = Some(cur.dps.sd);
                        t.iterations = cur.iterations;
                    }
                    let b = &mut list[bi];
                    b.dps = Some(alt.dps.mean);
                    b.sd = Some(alt.dps.sd);
                    b.iterations = alt.iterations;
                    list.sort_by(|a, b| b.dps.unwrap_or(-1.0).total_cmp(&a.dps.unwrap_or(-1.0)));
                }
            }
        }
        out.push(MemberWeapons {
            character: c.clone(),
            trials: list,
            gain,
            before,
            after,
        });
    }
    if stopped() {
        return None;
    }
    progress(total, total);
    Some((out, new.into_inner().expect("measured")))
}
