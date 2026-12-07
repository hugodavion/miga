//! Full set changes: for each member, the 4-piece sets and the 2 + 2 pairs of sets
//! the player can assemble from owned 5★ pieces, measured with the sets worn.
//!
//! One piece alone never turns a set bonus on, so [`super::artifacts`] (one piece
//! at a time) cannot see these changes. Here, for one member:
//! - the pieces of a set that could go in each slot are each measured alone in
//!   that slot. In one slot they all change the set counts the same way, so this
//!   compares their stats only, and the best one is kept for that set and slot;
//! - **4 pieces**: each set with pieces in four slots; the fifth slot keeps the
//!   member's current piece (each slot left out is measured when the set covers
//!   all five);
//! - **2 + 2**: there are too many pairs to measure them all. The 2-piece bonus of
//!   each set is first measured alone: the member keeps its pieces, its set
//!   bonuses are taken out of gcsim's configuration and only that set's 2-piece
//!   bonus is put in. These configurations are not real builds: they only choose
//!   the [`PAIR_SETS`] sets whose pairs are measured. Each pair is then measured
//!   as a real build, every way of splitting four slots between the two sets,
//!   the fifth keeping the current piece;
//! - the member's best 4-piece builds and best 2 + 2 builds are confirmed at the
//!   confirmation fights.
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

/// Builds of each kind (4 pieces, 2 + 2) per member replayed at the confirmation
/// fights.
pub const CONFIRM_SETS: usize = 3;

/// Sets, by measured 2-piece bonus, whose pairs are measured as 2 + 2 builds.
pub const PAIR_SETS: usize = 6;

/// One piece of a set build.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetPiece {
    pub slot: Slot,
    /// Index in the export's artifact list.
    pub artifact: usize,
    /// Set of the piece (GOOD key).
    #[serde(default)]
    pub set: String,
    pub main_stat: String,
    pub level: u32,
    /// Already worn by this member in the export.
    pub current: bool,
    /// Who wears it in the export, when it is someone else (outside the team).
    pub held_by: Option<String>,
    /// Piece substats (GOOD key + value) so the player can identify the exact artifact in-game.
    #[serde(default)]
    pub substats: Vec<(String, f64)>,
}

/// One member wearing four pieces of one set, or two pieces each of two sets.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetTrial {
    pub set: String,
    /// The second set of a 2 + 2 build.
    #[serde(default)]
    pub second: Option<String>,
    pub pieces: Vec<SetPiece>,
    /// Team DPS with this build, and with the build as exported, at the same
    /// number of fights.
    pub dps: f64,
    pub sd: f64,
    pub base_dps: f64,
    pub base_sd: f64,
    pub iterations: u64,
    /// What gcsim measured with the build as exported and with this one.
    #[serde(default)]
    pub before: Option<super::Why>,
    #[serde(default)]
    pub after: Option<super::Why>,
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
    /// Builds measured (single pieces, 2-piece bonuses and set builds).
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

/// 5★ sets gcsim knows with pieces for at least `slots` slots of `character`.
pub fn sets_covering(acc: &Account, character: &str, team: &[String], slots: usize) -> SetOptions {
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
        .filter(|(_, o)| o.len() >= slots)
        .collect()
}

/// 5★ sets gcsim knows with pieces for at least four slots of `character`.
pub fn wearable_sets(acc: &Account, character: &str, team: &[String]) -> SetOptions {
    sets_covering(acc, character, team, 4)
}

/// The same gcsim configuration with the set bonuses of character `name` (gcsim
/// key) replaced by `sets` (gcsim set key, piece count). Its pieces' stats are
/// left as they are.
pub fn with_set_bonuses(config: &str, name: &str, sets: &[(&str, u32)]) -> String {
    let set_line = format!("{name} add set=");
    let char_line = format!("{name} char ");
    let mut out = String::new();
    for line in config.lines() {
        let t = line.trim_start();
        if t.starts_with(&set_line) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
        if t.starts_with(&char_line) {
            for (s, n) in sets {
                out.push_str(&format!("{name} add set=\"{s}\" count={n};\n"));
            }
        }
    }
    out
}

/// Ways to fill four slots with `want` sets (each set with its number of slots),
/// using only slots each set covers; the fifth slot is left as it is.
pub fn slot_splits(covered: &[&[Slot]], want: &[usize]) -> Vec<Vec<(usize, Slot)>> {
    fn go(
        covered: &[&[Slot]],
        left: &mut Vec<usize>,
        slots: &[Slot],
        acc: &mut Vec<(usize, Slot)>,
        out: &mut Vec<Vec<(usize, Slot)>>,
    ) {
        if left.iter().all(|n| *n == 0) {
            out.push(acc.clone());
            return;
        }
        let Some((&s, rest)) = slots.split_first() else {
            return;
        };
        // Slot left as it is (at most one per build: four filled out of five).
        if rest.len() >= left.iter().sum::<usize>() {
            go(covered, left, rest, acc, out);
        }
        for k in 0..left.len() {
            if left[k] > 0 && covered[k].contains(&s) {
                left[k] -= 1;
                acc.push((k, s));
                go(covered, left, rest, acc, out);
                acc.pop();
                left[k] += 1;
            }
        }
    }
    let mut out = Vec::new();
    go(
        covered,
        &mut want.to_vec(),
        &Slot::ALL,
        &mut Vec::new(),
        &mut out,
    );
    out
}

fn piece(acc: &Account, character: &str, i: usize) -> SetPiece {
    let a: &Artifact = &acc.artifacts[i];
    SetPiece {
        slot: a.slot,
        artifact: i,
        set: a.set_key.clone(),
        main_stat: a.main_stat.good_key().to_string(),
        level: a.level,
        current: a.equipped_by.as_deref() == Some(character),
        held_by: a.equipped_by.clone().filter(|h| h != character),
        substats: a
            .substats
            .iter()
            .map(|s| (s.key.good_key().to_string(), s.value))
            .collect(),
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

/// A set build to measure: member, sets (one or two), pieces.
type Build = (String, Vec<String>, Vec<usize>);

/// Every 4-piece set and the best 2 + 2 pairs each owned member of `entry`'s team
/// can wear, measured. `None` when cancelled.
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
    let targets: Vec<String> = team
        .iter()
        .filter(|c| {
            opts.only_character
                .as_deref()
                .is_none_or(|o| o.is_empty() || o == c.as_str())
        })
        .cloned()
        .collect();
    let options: Vec<(String, SetOptions)> = targets
        .iter()
        .map(|c| (c.clone(), sets_covering(acc, c, &team, 2)))
        .collect();
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    let done = AtomicUsize::new(0);
    // The total grows as each stage knows its jobs.
    let total = AtomicUsize::new(1);
    let tick = || {
        progress(
            done.fetch_add(1, Ordering::SeqCst) + 1,
            total.load(Ordering::SeqCst),
        )
    };
    let run_cfg = |cfg: &str, dir: &str| measure(gcsim, cfg, &workdir.join(dir), opts, &new);
    let short = |a: &Account, dir: &str| {
        fight_config(gd, a, entry, opts.iterations)
            .ok()
            .and_then(|cfg| run_cfg(&cfg, dir))
    };
    let base_cfg = fight_config(gd, acc, entry, opts.iterations).ok()?;
    let base_short = run_cfg(&base_cfg, "base")?;
    tick();

    // 1. Each set's 2-piece bonus alone, to choose the pairs (not real builds).
    let bonus_jobs: Vec<(String, Option<String>)> = options
        .iter()
        .filter(|(_, s)| s.len() >= 2)
        .flat_map(|(c, s)| {
            std::iter::once((c.clone(), None)).chain(s.keys().map(|k| (c.clone(), Some(k.clone()))))
        })
        .collect();
    total.fetch_add(bonus_jobs.len(), Ordering::SeqCst);
    let bonus = parallel(&bonus_jobs, opts.workers, &stopped, &|w, (c, s)| {
        let name = super::alias_in_config(&base_cfg, &entry.team, &char_key(c));
        let lower = s.as_ref().map(|s| s.to_lowercase());
        let sets: Vec<(&str, u32)> = lower.iter().map(|s| (s.as_str(), 2)).collect();
        let m = run_cfg(&with_set_bonuses(&base_cfg, &name, &sets), &format!("w{w}"));
        tick();
        m.map(|m| m.dps.mean)
    });
    if stopped() {
        return None;
    }
    let mut pair_sets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (c, _) in &options {
        let mut v: Vec<(String, f64)> = bonus_jobs
            .iter()
            .zip(&bonus)
            .filter(|((m, s), _)| m == c && s.is_some())
            .filter_map(|((_, s), d)| Some((s.clone()?, (*d)?)))
            .collect();
        v.sort_by(|a, b| b.1.total_cmp(&a.1));
        pair_sets.insert(
            c.clone(),
            v.into_iter().take(PAIR_SETS).map(|x| x.0).collect(),
        );
    }

    // 2. Each piece alone in its slot, for the sets that will be built.
    let used = |c: &str, set: &str, n: usize| -> bool {
        n >= 4 || pair_sets.get(c).is_some_and(|v| v.iter().any(|s| s == set))
    };
    let mut singles: Vec<(String, usize)> = options
        .iter()
        .flat_map(|(c, sets)| {
            sets.iter()
                .filter(|(set, slots)| used(c, set, slots.len()))
                .flat_map(|(_, slots)| slots.values())
                .filter(|v| v.len() > 1)
                .flatten()
                .filter(|&&i| acc.artifacts[i].equipped_by.as_deref() != Some(c.as_str()))
                .map(move |&i| (c.clone(), i))
        })
        .collect();
    singles.sort();
    singles.dedup();
    total.fetch_add(singles.len(), Ordering::SeqCst);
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
    // Best measured piece of each set in each slot.
    let best_pieces = |c: &str, slots: &BTreeMap<Slot, Vec<usize>>| -> BTreeMap<Slot, usize> {
        slots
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
            .collect()
    };

    // 3. Set builds: 4 pieces of one set, 2 + 2 of the chosen sets.
    let mut builds: Vec<Build> = Vec::new();
    for (c, sets) in &options {
        let best: BTreeMap<&String, BTreeMap<Slot, usize>> =
            sets.iter().map(|(s, o)| (s, best_pieces(c, o))).collect();
        let mut groups: Vec<Vec<&String>> = best
            .iter()
            .filter(|(_, p)| p.len() >= 4)
            .map(|(s, _)| vec![*s])
            .collect();
        let chosen = &pair_sets[c];
        for (i, a) in chosen.iter().enumerate() {
            for b in &chosen[i + 1..] {
                groups.push(vec![a, b]);
            }
        }
        for g in groups {
            let want: Vec<usize> = if g.len() == 1 { vec![4] } else { vec![2, 2] };
            let covered: Vec<Vec<Slot>> = g
                .iter()
                .map(|s| best[s].keys().copied().collect())
                .collect();
            let refs: Vec<&[Slot]> = covered.iter().map(|v| v.as_slice()).collect();
            for split in slot_splits(&refs, &want) {
                let pieces = split.iter().map(|(k, s)| best[g[*k]][s]).collect();
                builds.push((c.clone(), g.iter().map(|s| (*s).clone()).collect(), pieces));
            }
        }
    }
    total.fetch_add(builds.len(), Ordering::SeqCst);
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
    // Best build of each (member, sets).
    let mut best: BTreeMap<(String, Vec<String>), (Vec<usize>, Measured)> = BTreeMap::new();
    let measured_builds = builds.len();
    for ((c, sets, p), m) in builds.into_iter().zip(build_dps) {
        let Some(m) = m else { continue };
        let k = (c, sets);
        if best.get(&k).is_none_or(|(_, b)| m.dps.mean > b.dps.mean) {
            best.insert(k, (p, m));
        }
    }

    // 4. Each member's best builds of each kind at the confirmation fights.
    let confirm = |a: &Account| {
        fight_config(gd, a, entry, opts.confirm_iterations)
            .ok()
            .and_then(|cfg| run_cfg(&cfg, "confirm"))
    };
    let to_confirm: usize = targets
        .iter()
        .map(|c| {
            [1, 2]
                .iter()
                .map(|n| {
                    best.keys()
                        .filter(|(m, s)| m == c && s.len() == *n)
                        .count()
                        .min(CONFIRM_SETS)
                })
                .sum::<usize>()
        })
        .sum();
    total.fetch_add(1 + to_confirm, Ordering::SeqCst);
    let base = confirm(acc)?;
    tick();
    let mut members = Vec::new();
    for c in &targets {
        let mut sets = Vec::new();
        for n in [1, 2] {
            let mut mine: Vec<(Vec<String>, Vec<usize>, Measured)> = best
                .iter()
                .filter(|((m, s), _)| m == c && s.len() == n)
                .map(|((_, s), (p, m))| (s.clone(), p.clone(), m.clone()))
                .collect();
            mine.sort_by(|a, b| b.2.dps.mean.total_cmp(&a.2.dps.mean));
            for (k, (names, p, short_m)) in mine.into_iter().enumerate() {
                if stopped() {
                    return None;
                }
                let (m, b) = if k < CONFIRM_SETS {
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
                    set: names[0].clone(),
                    second: names.get(1).cloned(),
                    pieces: p.iter().map(|&i| piece(acc, c, i)).collect(),
                    dps: m.dps.mean,
                    sd: m.dps.sd,
                    base_dps: b.dps.mean,
                    base_sd: b.dps.sd,
                    iterations: m.iterations,
                    before: Some(super::Why::of(b, acc, c)),
                    after: Some(super::Why::of(&m, acc, c)),
                });
            }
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
    let t = total.load(Ordering::SeqCst);
    progress(t, t);
    let measured = bonus_jobs.len() + singles.len() + measured_builds;
    Some((
        SetAdvice { measured, members },
        new.into_inner().expect("measured"),
    ))
}

/// One hypothetical 4-piece set bonus tested at equal stats (farming guide).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FarmSet {
    pub set: String,
    pub dps: f64,
    pub sd: f64,
    pub base_dps: f64,
    pub base_sd: f64,
    pub iterations: u64,
    /// Distinct slots (0..=5) for which the player already owns a 5★ piece of this set.
    pub owned_slots: usize,
}

/// Top hypothetical 4-piece sets worth farming for one member (at equal stats).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberFarm {
    pub character: String,
    pub sets: Vec<FarmSet>,
}

/// Farming guide for a whole team: tests every released 4-piece set bonus known to
/// gcsim on each member's current stats (clearly hypothetical — not owned pieces).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FarmAdvice {
    pub measured: usize,
    pub members: Vec<MemberFarm>,
}

/// Tests every released 4-piece set bonus known to gcsim on each member's current
/// stats (`with_set_bonuses`), confirming the top 3 gaining sets per member.
pub fn farm_sets(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(FarmAdvice, BTreeMap<String, Measured>)> {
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
    let k = keys();
    let all_sets: Vec<String> = gd
        .artifact_sets
        .keys()
        .filter(|s| k.sets.contains(&s.to_lowercase()))
        .cloned()
        .collect();
    let Ok(base_cfg_short) = fight_config(gd, acc, entry, opts.iterations) else {
        return Some((
            FarmAdvice {
                measured: 0,
                members: Vec::new(),
            },
            BTreeMap::new(),
        ));
    };
    let Ok(base_cfg_confirm) = fight_config(gd, acc, entry, opts.confirm_iterations) else {
        return Some((
            FarmAdvice {
                measured: 0,
                members: Vec::new(),
            },
            BTreeMap::new(),
        ));
    };
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let base_short = measure(gcsim, &base_cfg_short, &workdir.join("base"), opts, &new)?;
    let base_confirm = measure(
        gcsim,
        &base_cfg_confirm,
        &workdir.join("base-confirm"),
        opts,
        &new,
    )?;

    // Build screening jobs: (member index, GOOD set key, alias).
    let mut jobs: Vec<(usize, String, String)> = Vec::new();
    for (ci, c) in targets.iter().enumerate() {
        let ck = char_key(c);
        let alias = super::alias_in_config(&base_cfg_short, &entry.team, &ck);
        // Skip the set the member already wears 4+ pieces of.
        let mut cur_counts: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, art) in acc.artifacts_of(c) {
            *cur_counts.entry(art.set_key.as_str()).or_default() += 1;
        }
        for s in &all_sets {
            if cur_counts.get(s.as_str()).copied().unwrap_or(0) >= 4 {
                continue;
            }
            jobs.push((ci, s.clone(), alias.clone()));
        }
    }

    let total = jobs.len() + targets.len() * 3;
    let done = AtomicUsize::new(0);
    let tick = || progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<(usize, String, String, Measured)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, out, new, stopped, tick, base_cfg_short) = (
                &jobs,
                &next,
                &out,
                &new,
                &stopped,
                &tick,
                &base_cfg_short,
            );
            s.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((ci, set, alias)) = jobs.get(i) else {
                        break;
                    };
                    let sk = set.to_lowercase();
                    let cfg = with_set_bonuses(base_cfg_short, alias, &[(&sk, 4)]);
                    if let Some(m) = measure(gcsim, &cfg, &workdir.join(format!("farm{w}")), opts, new)
                    {
                        out.lock()
                            .expect("farm")
                            .push((*ci, set.clone(), alias.clone(), m));
                    }
                    tick();
                }
            });
        }
    });
    if stopped() {
        return None;
    }

    let screened = out.into_inner().expect("farm");
    let mut members = Vec::new();
    for (ci, c) in targets.iter().enumerate() {
        let mut cands: Vec<(String, String, Measured)> = screened
            .iter()
            .filter(|(idx, _, _, m)| *idx == ci && m.dps.mean > base_short.dps.mean)
            .map(|(_, s, a, m)| (s.clone(), a.clone(), m.clone()))
            .collect();
        cands.sort_by(|x, y| y.2.dps.mean.total_cmp(&x.2.dps.mean));
        let mut confirmed = Vec::new();
        for (set, alias, _) in cands.into_iter().take(3) {
            if stopped() {
                return None;
            }
            let sk = set.to_lowercase();
            let cfg = with_set_bonuses(&base_cfg_confirm, &alias, &[(&sk, 4)]);
            let m = measure(gcsim, &cfg, &workdir.join("farm-confirm"), opts, &new);
            tick();
            let Some(m) = m else { continue };
            let pm = super::interval(
                m.dps.sd,
                m.iterations,
                base_confirm.dps.sd,
                base_confirm.iterations,
            );
            if m.dps.mean - base_confirm.dps.mean <= pm {
                continue;
            }
            let owned_slots = acc
                .artifacts
                .iter()
                .filter(|a| a.rarity == 5 && a.set_key == set)
                .map(|a| a.slot)
                .collect::<std::collections::BTreeSet<_>>()
                .len();
            confirmed.push(FarmSet {
                set,
                dps: m.dps.mean,
                sd: m.dps.sd,
                base_dps: base_confirm.dps.mean,
                base_sd: base_confirm.dps.sd,
                iterations: m.iterations,
                owned_slots,
            });
        }
        confirmed.sort_by(|a, b| b.dps.total_cmp(&a.dps));
        members.push(MemberFarm {
            character: c.clone(),
            sets: confirmed,
        });
    }
    progress(total, total);
    let measured_map = new.into_inner().expect("measured");
    let count = measured_map.len();
    Some((
        FarmAdvice {
            measured: count,
            members,
        },
        measured_map,
    ))
}
