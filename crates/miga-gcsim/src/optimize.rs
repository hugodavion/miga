//! Advice measured by gcsim: the same published rotation replayed with one thing of
//! the player's build changed. The gain shown is the measured difference, never a
//! score or a weight (docs/PLAN.md, phase 4).
//!
//! Weapons: for each member of a team, every weapon the player owns and the member
//! can wield (best copy: highest refinement, then level; never a copy a teammate
//! holds) is tried at `iterations` fights; the current weapon and the best other one
//! are then confirmed at `confirm_iterations` fights.

use crate::analysis::{Measured, config_key};
use crate::kqm::Entry;
use crate::{Problem, char_key, with_account_builds, with_duration, with_iterations};
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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
}

/// How a weapon test runs.
pub struct Options<'a> {
    pub iterations: u32,
    pub confirm_iterations: u32,
    pub workers: usize,
    pub cancel: Option<&'a AtomicBool>,
    pub known: &'a BTreeMap<String, Measured>,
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

fn fight_config(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    iterations: u32,
) -> Result<String, Vec<Problem>> {
    let owned: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect();
    let mine: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    let secs = if entry.sim_duration > 0.0 {
        entry.sim_duration
    } else {
        90.0
    };
    with_account_builds(gd, acc, entry, &mine)
        .map(|cfg| with_iterations(&with_duration(&cfg, secs), iterations))
}

/// One weapon tried: member, weapon copy, measurement or why it could not be simulated.
type Trial = (String, usize, Result<Measured, Vec<Problem>>);

/// Runs `config` (or reuses its measurement); `None` when gcsim did not finish it.
fn measure(
    gcsim: &Path,
    config: &str,
    workdir: &Path,
    opts: &Options,
    new: &Mutex<BTreeMap<String, Measured>>,
) -> Option<Measured> {
    let key = config_key(config);
    if let Some(m) = opts.known.get(&key).or(new.lock().ok()?.get(&key)) {
        return (!m.timed_out).then(|| m.clone());
    }
    let r = crate::run::run_cancellable(
        gcsim,
        config,
        workdir,
        std::time::Duration::from_secs(120),
        opts.cancel,
    );
    let m = match r {
        Ok(r) => Measured::from(r),
        Err(crate::run::RunError::Timeout(_)) => {
            new.lock().ok()?.insert(key, Measured::timeout());
            return None;
        }
        Err(_) => return None,
    };
    new.lock().ok()?.insert(key, m.clone());
    Some(m)
}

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
    // Every (member, weapon copy) to try.
    let jobs: Vec<(String, usize)> = team
        .iter()
        .flat_map(|c| {
            candidates(gd, acc, c, &team)
                .into_iter()
                .map(move |w| (c.clone(), w))
        })
        .collect();
    let total = jobs.len() + 2 * team.len();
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
                    let Some((c, wi)) = jobs.get(i) else { break };
                    let a = with_weapon(acc, c, *wi);
                    let r = match fight_config(gd, &a, entry, opts.iterations) {
                        Err(p) => Err(p),
                        Ok(cfg) => measure(gcsim, &cfg, &workdir.join(format!("w{w}")), opts, new)
                            .ok_or_else(Vec::new),
                    };
                    trials.lock().expect("trials").push((c.clone(), *wi, r));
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
    for c in &team {
        let mut list: Vec<WeaponTrial> = trials
            .iter()
            .filter(|(m, _, _)| m == c)
            .map(|(_, wi, r)| {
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
                }
            })
            .collect();
        list.sort_by(|a, b| b.dps.unwrap_or(-1.0).total_cmp(&a.dps.unwrap_or(-1.0)));
        // Confirmation: the current weapon and the best other one, many fights.
        let best_other = list.iter().position(|t| !t.current && t.dps.is_some());
        let mut gain = None;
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
        });
    }
    if stopped() {
        return None;
    }
    progress(total, total);
    Some((out, new.into_inner().expect("measured")))
}
