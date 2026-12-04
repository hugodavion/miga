//! Artifacts: every owned 5★ piece tried in each slot of each member, then the best
//! changes kept one at a time on top of each other.

use super::{Options, fight_config, interval, measure};
use crate::analysis::Measured;
use crate::char_key;
use crate::kqm::Entry;
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// One owned artifact tried in place of a member's piece of the same slot.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactSwap {
    /// GOOD character key and artifact slot.
    pub character: String,
    pub slot: miga_account::model::Slot,
    /// The piece tried, as exported (its index in the export's artifact list).
    pub artifact: usize,
    pub set: String,
    pub main_stat: String,
    pub level: u32,
    pub rarity: u32,
    pub substats: Vec<(String, f64)>,
    /// Who wears it in the export, when it is someone else (outside the team).
    pub held_by: Option<String>,
    /// Team DPS after this change and before it (with the changes kept before it),
    /// at the confirmation fights.
    pub dps: f64,
    pub sd: f64,
    pub base_dps: f64,
    pub base_sd: f64,
    pub iterations: u64,
    /// What gcsim measured before and after this change.
    #[serde(default)]
    pub before: Option<super::Why>,
    #[serde(default)]
    pub after: Option<super::Why>,
}

/// All kept swaps measured together, at the confirmation fights.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Combined {
    pub base_dps: f64,
    pub base_sd: f64,
    pub dps: f64,
    pub sd: f64,
    pub iterations: u64,
}

/// The artifact changes worth making on a team, measured by gcsim.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactAdvice {
    /// Pieces tried (all members, all slots).
    pub tried: usize,
    /// Changes kept, in the order they were applied: each one measured on top of the
    /// ones before, and kept only if it still raised the team's DPS by more than
    /// [`STRICT_Z`] standard errors.
    pub swaps: Vec<ArtifactSwap>,
    /// All kept changes together against the build as exported.
    pub combined: Option<Combined>,
}

/// The account with artifact `artifact` on `character` in its slot (the piece it
/// wore there, and the artifact's previous wearer, left without it).
pub fn with_artifact(acc: &Account, character: &str, artifact: usize) -> Account {
    let mut a = acc.clone();
    let slot = a.artifacts[artifact].slot;
    for x in a.artifacts.iter_mut() {
        if x.slot == slot && x.equipped_by.as_deref() == Some(character) {
            x.equipped_by = None;
        }
    }
    a.artifacts[artifact].equipped_by = Some(character.to_string());
    a
}

/// 5★ pieces of `slot` worth trying on `character`: every one the player owns
/// except the one it wears and those a teammate wears.
pub fn artifact_candidates(
    acc: &Account,
    character: &str,
    slot: miga_account::model::Slot,
    team: &[String],
) -> Vec<usize> {
    acc.artifacts
        .iter()
        .enumerate()
        .filter(|(_, x)| x.slot == slot && x.rarity == 5)
        .filter(|(_, x)| match x.equipped_by.as_deref() {
            Some(h) => h != character && !team.iter().any(|t| t == h),
            None => true,
        })
        .map(|(i, _)| i)
        .collect()
}

/// Standard errors a gain must exceed when many pieces are compared at once (about
/// 3 in 1,000 false gains per comparison, instead of 5 in 100 at 1.96).
pub const STRICT_Z: f64 = 3.0;

/// One piece tried: member, slot, artifact index, team DPS.
type PieceTry = (String, miga_account::model::Slot, usize, f64);

/// Tries every owned 5★ piece in every slot of every owned member of `entry`'s
/// team (one piece changed at a time), confirms the best piece of each slot, then
/// measures the kept changes together. `None` when cancelled.
pub fn artifacts(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(ArtifactAdvice, BTreeMap<String, Measured>)> {
    use miga_account::model::Slot;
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
    let jobs: Vec<(String, Slot, usize)> = targets
        .iter()
        .flat_map(|c| {
            let team = &team;
            Slot::ALL.into_iter().flat_map(move |s| {
                artifact_candidates(acc, c, s, team)
                    .into_iter()
                    .map(move |i| (c.clone(), s, i))
            })
        })
        .collect();
    let slots = team.len() * Slot::ALL.len();
    let total = jobs.len() + slots + 3;
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let tries: Mutex<Vec<PieceTry>> = Mutex::new(Vec::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    let tick = || progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
    let base_short = fight_config(gd, acc, entry, opts.iterations)
        .ok()
        .and_then(|cfg| measure(gcsim, &cfg, &workdir.join("base"), opts, &new))?;
    tick();
    std::thread::scope(|sc| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, new, tries, stopped, tick) =
                (&jobs, &next, &new, &tries, &stopped, &tick);
            sc.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((c, s, ai)) = jobs.get(i) else { break };
                    let a = with_artifact(acc, c, *ai);
                    let m = fight_config(gd, &a, entry, opts.iterations)
                        .ok()
                        .and_then(|cfg| {
                            measure(gcsim, &cfg, &workdir.join(format!("w{w}")), opts, new)
                        });
                    if let Some(m) = m {
                        tries
                            .lock()
                            .expect("tries")
                            .push((c.clone(), *s, *ai, m.dps.mean));
                    }
                    tick();
                }
            });
        }
    });
    if stopped() {
        return None;
    }
    let tries = tries.into_inner().expect("tries");
    // Measurements at the confirmation fights.
    let confirm = |a: &Account| {
        fight_config(gd, a, entry, opts.confirm_iterations)
            .ok()
            .and_then(|cfg| measure(gcsim, &cfg, &workdir.join("confirm"), opts, &new))
    };
    let base = confirm(acc)?;
    tick();
    let strict = |a: &Measured, b: &Measured| {
        interval(a.dps.sd, a.iterations, b.dps.sd, b.iterations) / 1.96 * STRICT_Z
    };
    // Best piece of each (member, slot) at the ranking fights, best first.
    let mut picks: Vec<(String, Slot, usize, f64)> = Vec::new();
    for c in &team {
        for sl in Slot::ALL {
            if let Some(t) = tries
                .iter()
                .filter(|(m, x, _, d)| m == c && *x == sl && *d > base_short.dps.mean)
                .max_by(|x, y| x.3.total_cmp(&y.3))
            {
                picks.push(t.clone());
            }
        }
    }
    picks.sort_by(|a, b| b.3.total_cmp(&a.3));
    // Applied one at a time on top of the changes kept so far, each confirmed.
    let mut swaps = Vec::new();
    let mut now = acc.clone();
    let mut now_m = base.clone();
    let mut used = std::collections::BTreeSet::new();
    for (c, sl, ai, _) in picks {
        if stopped() {
            return None;
        }
        if used.contains(&ai) {
            tick();
            continue;
        }
        let trial = with_artifact(&now, &c, ai);
        if let Some(m) = confirm(&trial)
            && m.dps.mean - now_m.dps.mean > strict(&m, &now_m)
        {
            let x = &acc.artifacts[ai];
            swaps.push(ArtifactSwap {
                character: c.clone(),
                slot: sl,
                artifact: ai,
                set: x.set_key.clone(),
                main_stat: x.main_stat.good_key().to_string(),
                level: x.level,
                rarity: x.rarity,
                substats: x
                    .substats
                    .iter()
                    .map(|v| (v.key.good_key().to_string(), v.value))
                    .collect(),
                held_by: x.equipped_by.clone().filter(|h| *h != c),
                dps: m.dps.mean,
                sd: m.dps.sd,
                base_dps: now_m.dps.mean,
                base_sd: now_m.dps.sd,
                iterations: m.iterations,
                before: Some(super::Why::of(&now_m, acc, &c)),
                after: Some(super::Why::of(&m, acc, &c)),
            });
            used.insert(ai);
            now = trial;
            now_m = m;
        }
        tick();
    }
    let combined = (!swaps.is_empty()).then_some(Combined {
        base_dps: base.dps.mean,
        base_sd: base.dps.sd,
        dps: now_m.dps.mean,
        sd: now_m.dps.sd,
        iterations: now_m.iterations,
    });
    if stopped() {
        return None;
    }
    progress(total, total);
    Some((
        ArtifactAdvice {
            tried: jobs.len(),
            swaps,
            combined,
        },
        new.into_inner().expect("measured"),
    ))
}
