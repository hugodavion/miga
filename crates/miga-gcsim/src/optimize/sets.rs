//! Full set changes: for each member, every 4-piece set the player can assemble from
//! owned 5★ pieces, measured with the set worn.
//!
//! One piece alone never turns a 4-piece bonus on, so [`super::artifacts`] (one
//! piece at a time) cannot see these changes. Here, for one member and one set:
//! - the pieces of the set that could go in each slot are each measured alone in
//!   that slot. In one slot they all change the set counts the same way, so this
//!   compares their stats only, and the best one is kept for that slot;
//! - with pieces of the set in four slots, the fifth keeps the member's current
//!   piece. When the set covers all five slots, each slot left out is measured;
//! - the member's best builds are confirmed at the confirmation fights.
//!
//! Everything shown is a gcsim measurement of a concrete build. It is the best
//! build this search measured, never a proven optimum.

use super::{Options, artifact_candidates, fight_config, measure, with_artifact};
use crate::analysis::Measured;
use crate::kqm::Entry;
use crate::{char_key, keys};
use miga_account::model::Slot;
use miga_account::{Account, model::Artifact};
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Pieces that could go in each slot, by set.
pub type SetOptions = BTreeMap<String, BTreeMap<Slot, Vec<usize>>>;

/// Builds per member replayed at the confirmation fights.
pub const CONFIRM_SETS: usize = 3;

/// One piece of a set build.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetPiece {
    pub slot: Slot,
    /// Index in the export's artifact list.
    pub artifact: usize,
    pub main_stat: String,
    pub level: u32,
    /// Already worn by this member in the export.
    pub current: bool,
    /// Who wears it in the export, when it is someone else (outside the team).
    pub held_by: Option<String>,
}

/// One member wearing four pieces of one set.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetTrial {
    pub set: String,
    pub pieces: Vec<SetPiece>,
    /// Team DPS with this build, and with the build as exported, at the same
    /// number of fights.
    pub dps: f64,
    pub sd: f64,
    pub base_dps: f64,
    pub base_sd: f64,
    pub iterations: u64,
}

/// The sets one member can wear, best measured first.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSets {
    pub character: String,
    pub sets: Vec<SetTrial>,
}

/// Set builds of a team, measured by gcsim.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetAdvice {
    /// Builds measured (single pieces and set builds).
    pub measured: usize,
    pub members: Vec<MemberSets>,
}

/// The pieces of `set` that could go in each slot of `character`: those it may take
/// ([`artifact_candidates`]) and the one it wears there if it belongs to the set.
pub fn set_options(
    acc: &Account,
    character: &str,
    set: &str,
    team: &[String],
) -> BTreeMap<Slot, Vec<usize>> {
    let mut out: BTreeMap<Slot, Vec<usize>> = BTreeMap::new();
    for s in Slot::ALL {
        let mut v: Vec<usize> = artifact_candidates(acc, character, s, team)
            .into_iter()
            .filter(|&i| acc.artifacts[i].set_key == set)
            .collect();
        v.extend(acc.artifacts.iter().enumerate().filter_map(|(i, a)| {
            (a.slot == s
                && a.set_key == set
                && a.rarity == 5
                && a.equipped_by.as_deref() == Some(character))
            .then_some(i)
        }));
        if !v.is_empty() {
            out.insert(s, v);
        }
    }
    out
}

/// 5★ sets gcsim knows with pieces for at least four slots of `character`.
pub fn wearable_sets(acc: &Account, character: &str, team: &[String]) -> SetOptions {
    let mut sets: Vec<&str> = acc
        .artifacts
        .iter()
        .filter(|a| a.rarity == 5 && keys().sets.contains(&a.set_key.to_lowercase()))
        .map(|a| a.set_key.as_str())
        .collect();
    sets.sort();
    sets.dedup();
    sets.into_iter()
        .map(|s| (s.to_string(), set_options(acc, character, s, team)))
        .filter(|(_, o)| o.len() >= 4)
        .collect()
}

/// The four slots to fill with the set: each choice of four among the slots
/// covered (one when exactly four are).
fn slot_choices(covered: &[Slot]) -> Vec<Vec<Slot>> {
    if covered.len() <= 4 {
        return vec![covered.to_vec()];
    }
    covered
        .iter()
        .map(|left| covered.iter().copied().filter(|s| s != left).collect())
        .collect()
}

fn piece(acc: &Account, character: &str, i: usize) -> SetPiece {
    let a: &Artifact = &acc.artifacts[i];
    SetPiece {
        slot: a.slot,
        artifact: i,
        main_stat: a.main_stat.good_key().to_string(),
        level: a.level,
        current: a.equipped_by.as_deref() == Some(character),
        held_by: a.equipped_by.clone().filter(|h| h != character),
    }
}

/// Runs `job` over `jobs` with `workers` threads; results in job order.
fn parallel<J: Sync, R: Send>(
    jobs: &[J],
    workers: usize,
    stopped: &(dyn Fn() -> bool + Sync),
    job: &(dyn Fn(usize, &J) -> Option<R> + Sync),
) -> Vec<Option<R>> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<Option<R>>> = Mutex::new((0..jobs.len()).map(|_| None).collect());
    std::thread::scope(|sc| {
        for w in 0..workers.max(1) {
            let (next, out) = (&next, &out);
            sc.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(j) = jobs.get(i) else { break };
                    let r = job(w, j);
                    out.lock().expect("results")[i] = r;
                }
            });
        }
    });
    out.into_inner().expect("results")
}

/// Every 4-piece set each owned member of `entry`'s team can wear, measured.
/// `None` when cancelled.
pub fn sets(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(SetAdvice, BTreeMap<String, Measured>)> {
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
    let options: Vec<(String, SetOptions)> = team
        .iter()
        .map(|c| (c.clone(), wearable_sets(acc, c, &team)))
        .collect();
    // Single pieces to compare: only where a slot has more than one choice.
    let mut singles: Vec<(String, usize)> = options
        .iter()
        .flat_map(|(c, sets)| {
            sets.values()
                .flat_map(|slots| slots.values())
                .filter(|v| v.len() > 1)
                .flatten()
                .filter(|&&i| acc.artifacts[i].equipped_by.as_deref() != Some(c.as_str()))
                .map(move |&i| (c.clone(), i))
        })
        .collect();
    singles.sort();
    singles.dedup();
    let builds_per_set: usize = options
        .iter()
        .flat_map(|(_, s)| {
            s.values()
                .map(|o| slot_choices(&o.keys().copied().collect::<Vec<_>>()).len())
        })
        .sum();
    let confirms = 1 + options
        .iter()
        .map(|(_, s)| s.len().min(CONFIRM_SETS))
        .sum::<usize>();
    let total = 1 + singles.len() + builds_per_set + confirms;
    let done = AtomicUsize::new(0);
    let tick = || progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    let short = |a: &Account, dir: &str| {
        fight_config(gd, a, entry, opts.iterations)
            .ok()
            .and_then(|cfg| measure(gcsim, &cfg, &workdir.join(dir), opts, &new))
    };
    let base_short = short(acc, "base")?;
    tick();

    // 1. Each piece alone in its slot.
    let single_dps: BTreeMap<(String, usize), f64> = singles
        .iter()
        .zip(parallel(&singles, opts.workers, &stopped, &|w, (c, i)| {
            let m = short(&with_artifact(acc, c, *i), &format!("w{w}"));
            tick();
            m.map(|m| m.dps.mean)
        }))
        .filter_map(|(k, d)| d.map(|d| (k.clone(), d)))
        .collect();
    if stopped() {
        return None;
    }
    let alone = |c: &str, i: usize| {
        if acc.artifacts[i].equipped_by.as_deref() == Some(c) {
            Some(base_short.dps.mean)
        } else {
            single_dps.get(&(c.to_string(), i)).copied()
        }
    };

    // 2. Set builds: best measured piece per slot, each choice of four slots.
    let mut builds: Vec<(String, String, Vec<usize>)> = Vec::new();
    for (c, sets) in &options {
        for (set, slots) in sets {
            let best: BTreeMap<Slot, usize> = slots
                .iter()
                .filter_map(|(s, v)| {
                    let pick = if v.len() == 1 {
                        Some(v[0])
                    } else {
                        v.iter()
                            .filter_map(|&i| alone(c, i).map(|d| (i, d)))
                            .max_by(|a, b| a.1.total_cmp(&b.1))
                            .map(|(i, _)| i)
                    };
                    pick.map(|i| (*s, i))
                })
                .collect();
            let covered: Vec<Slot> = best.keys().copied().collect();
            if covered.len() < 4 {
                continue;
            }
            for four in slot_choices(&covered) {
                builds.push((
                    c.clone(),
                    set.clone(),
                    four.iter().map(|s| best[s]).collect(),
                ));
            }
        }
    }
    let wear = |c: &str, pieces: &[usize]| {
        pieces.iter().fold(acc.clone(), |a, &i| {
            if a.artifacts[i].equipped_by.as_deref() == Some(c) {
                a
            } else {
                with_artifact(&a, c, i)
            }
        })
    };
    let build_dps = parallel(&builds, opts.workers, &stopped, &|w, (c, _, p)| {
        let m = short(&wear(c, p), &format!("w{w}"));
        tick();
        m
    });
    if stopped() {
        return None;
    }
    // Best build of each (member, set).
    let mut best: BTreeMap<(String, String), (Vec<usize>, Measured)> = BTreeMap::new();
    for ((c, set, p), m) in builds.into_iter().zip(build_dps) {
        let Some(m) = m else { continue };
        let k = (c, set);
        if best.get(&k).is_none_or(|(_, b)| m.dps.mean > b.dps.mean) {
            best.insert(k, (p, m));
        }
    }

    // 3. Each member's best builds at the confirmation fights.
    let confirm = |a: &Account| {
        fight_config(gd, a, entry, opts.confirm_iterations)
            .ok()
            .and_then(|cfg| measure(gcsim, &cfg, &workdir.join("confirm"), opts, &new))
    };
    let base = confirm(acc)?;
    tick();
    let mut members = Vec::new();
    for c in &team {
        let mut mine: Vec<(String, Vec<usize>, Measured)> = best
            .iter()
            .filter(|((m, _), _)| m == c)
            .map(|((_, s), (p, m))| (s.clone(), p.clone(), m.clone()))
            .collect();
        mine.sort_by(|a, b| b.2.dps.mean.total_cmp(&a.2.dps.mean));
        let mut sets = Vec::new();
        for (n, (set, p, short_m)) in mine.into_iter().enumerate() {
            if stopped() {
                return None;
            }
            let (m, b) = if n < CONFIRM_SETS {
                let m = confirm(&wear(c, &p));
                tick();
                match m {
                    Some(m) => (m, &base),
                    None => continue,
                }
            } else {
                (short_m, &base_short)
            };
            sets.push(SetTrial {
                set,
                pieces: p.iter().map(|&i| piece(acc, c, i)).collect(),
                dps: m.dps.mean,
                sd: m.dps.sd,
                base_dps: b.dps.mean,
                base_sd: b.dps.sd,
                iterations: m.iterations,
            });
        }
        // Confirmed builds first, each group by measured DPS.
        sets.sort_by(|a, b| {
            b.iterations
                .cmp(&a.iterations)
                .then(b.dps.total_cmp(&a.dps))
        });
        members.push(MemberSets {
            character: c.clone(),
            sets,
        });
    }
    progress(total, total);
    let measured = singles.len() + best.len();
    Some((
        SetAdvice { measured, members },
        new.into_inner().expect("measured"),
    ))
}
