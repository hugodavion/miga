//! Account analysis: every published composition the player can field, replayed by
//! gcsim with the player's builds, ranked by the player's own DPS.

use crate::kqm::Entry;
use crate::{SimResult, char_key, with_account_builds, with_duration, with_iterations};
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ranked {
    /// GOOD keys, in the configuration's order.
    pub team: Vec<String>,
    /// The published variant that gave the player's best DPS.
    pub entry_id: String,
    pub description: String,
    pub submitter: String,
    pub created: i64,
    pub published_dps: f64,
    /// Published variants of this composition that were simulated.
    pub variants: usize,
    pub dps: f64,
    pub sd: f64,
    /// GOOD key → DPS.
    pub character_dps: BTreeMap<String, f64>,
    /// GOOD key → reason → mean seconds waited per fight.
    pub waits: BTreeMap<String, BTreeMap<String, f64>>,
    pub iterations: u64,
    /// What gcsim measured for the team (empty for analyses saved before it existed).
    #[serde(default)]
    pub profile: crate::profile::Profile,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Analysis {
    pub ranked: Vec<Ranked>,
    /// Variants gcsim refused (config no longer valid for these builds…).
    pub failed: usize,
    /// Variants stopped because they took too long.
    #[serde(default)]
    pub timed_out: usize,
    pub simulated: usize,
    /// Published compositions left out because a member has no weapon equipped
    /// (GOOD key → number of compositions it would unlock).
    #[serde(default)]
    pub unequipped: BTreeMap<String, usize>,
    /// Wall-clock seconds of the analysis.
    #[serde(default)]
    pub seconds: f64,
}

/// Fully owned, single-target published variants whose members all have a weapon
/// equipped, grouped by composition; and, for compositions left out only because
/// of unequipped members, how many each such member would unlock.
pub fn candidates<'a>(
    entries: &'a [Entry],
    acc: &Account,
) -> (Vec<Vec<&'a Entry>>, BTreeMap<String, usize>) {
    let by_key: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect();
    let mut groups: BTreeMap<Vec<String>, Vec<&Entry>> = BTreeMap::new();
    let mut blocked: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| e.valid && e.target_count <= 1 && e.team.iter().all(|k| by_key.contains_key(k)))
    {
        let mut k = e.team.clone();
        k.sort();
        let missing: Vec<String> = e
            .team
            .iter()
            .map(|k| by_key[k].clone())
            .filter(|g| acc.weapon_of(g).is_none())
            .collect();
        if missing.is_empty() {
            groups.entry(k).or_default().push(e);
        } else {
            blocked.insert(k, missing);
        }
    }
    let mut unequipped: BTreeMap<String, usize> = BTreeMap::new();
    for (k, missing) in &blocked {
        if !groups.contains_key(k) {
            for m in missing {
                *unequipped.entry(m.clone()).or_default() += 1;
            }
        }
    }
    (groups.into_values().collect(), unequipped)
}

/// One simulated variant: composition index, entry, result (`Err(true)` = stopped
/// for taking too long, `Err(false)` = refused).
type Outcome<'a> = (usize, &'a Entry, Result<SimResult, bool>);

/// Simulates every candidate variant with the player's builds (`iterations` fights
/// each, `workers` gcsim processes at once) and keeps each composition's best.
#[allow(clippy::too_many_arguments)]
pub fn analyze(
    gd: &GameData,
    acc: &Account,
    entries: &[Entry],
    gcsim: &Path,
    workdir: &Path,
    iterations: u32,
    workers: usize,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Analysis {
    let started = std::time::Instant::now();
    let (groups, unequipped) = candidates(entries, acc);
    let jobs: Vec<(usize, &Entry)> = groups
        .iter()
        .enumerate()
        .flat_map(|(g, es)| es.iter().map(move |e| (g, *e)))
        .collect();
    let total = jobs.len();
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Outcome>> = Mutex::new(Vec::new());
    let by_key: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect();
    std::thread::scope(|s| {
        for w in 0..workers.max(1) {
            let (jobs, next, done, results, by_key) = (&jobs, &next, &done, &results, &by_key);
            s.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(g, e)) = jobs.get(i) else { break };
                    let mine: Vec<String> = e
                        .team
                        .iter()
                        .filter_map(|k| by_key.get(k).cloned())
                        .collect();
                    // Fixed-length fight: the published length, or 90 s when unknown.
                    let secs = if e.sim_duration > 0.0 {
                        e.sim_duration
                    } else {
                        90.0
                    };
                    // Err(true) = stopped for taking too long, Err(false) = refused.
                    let r = match with_account_builds(gd, acc, e, &mine) {
                        Err(_) => Err(false),
                        Ok(cfg) => {
                            let cfg = with_iterations(&with_duration(&cfg, secs), iterations);
                            crate::run::run_with_timeout(
                                gcsim,
                                &cfg,
                                &workdir.join(format!("w{w}")),
                                std::time::Duration::from_secs(60),
                            )
                            .map_err(|e| matches!(e, crate::run::RunError::Timeout(_)))
                        }
                    };
                    results.lock().expect("results").push((g, e, r));
                    progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
                }
            });
        }
    });
    let results = results.into_inner().expect("results");
    let failed = results
        .iter()
        .filter(|(_, _, r)| matches!(r, Err(false)))
        .count();
    let timed_out = results
        .iter()
        .filter(|(_, _, r)| matches!(r, Err(true)))
        .count();
    let mut best: BTreeMap<usize, (&Entry, SimResult, usize)> = BTreeMap::new();
    for (g, e, r) in results {
        let Ok(r) = r else { continue };
        let n = groups[g].len();
        match best.get(&g) {
            Some((_, b, _)) if b.dps.mean >= r.dps.mean => {}
            _ => {
                best.insert(g, (e, r, n));
            }
        }
    }
    let good = |k: &String| by_key.get(k).cloned().unwrap_or_else(|| k.clone());
    let mut ranked: Vec<Ranked> = best
        .into_values()
        .map(|(e, r, n)| Ranked {
            team: e.team.iter().map(good).collect(),
            entry_id: e.id.clone(),
            description: e.description.clone(),
            submitter: e.submitter.clone(),
            created: e.created,
            published_dps: e.published_dps,
            variants: n,
            dps: r.dps.mean,
            sd: r.dps.sd,
            character_dps: r
                .character_dps
                .iter()
                .map(|(k, s)| (good(k), s.mean))
                .collect(),
            waits: r.waits.iter().map(|(k, w)| (good(k), w.clone())).collect(),
            iterations: r.iterations,
            profile: r.profile.clone(),
        })
        .collect();
    ranked.sort_by(|x, y| y.dps.total_cmp(&x.dps));
    Analysis {
        ranked,
        failed,
        timed_out,
        simulated: total,
        unequipped,
        seconds: started.elapsed().as_secs_f64(),
    }
}
