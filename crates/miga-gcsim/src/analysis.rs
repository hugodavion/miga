//! Account analysis: every published composition the player can field, replayed by
//! gcsim with the player's builds, ranked by the player's own DPS.

use crate::kqm::Entry;
use crate::{SimResult, Stat, char_key, with_account_builds, with_duration, with_iterations};
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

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
    /// Targets of the fight: gcsim's DPS is the total over all of them, the published
    /// DPS is per target.
    #[serde(default = "one")]
    pub targets: u32,
    /// What gcsim measured for the team (empty for analyses saved before it existed).
    #[serde(default)]
    pub profile: crate::profile::Profile,
}

fn one() -> u32 {
    1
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
    /// Variants whose exact configuration was already measured, reused as is.
    #[serde(default)]
    pub reused: usize,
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
        .filter(|e| e.valid && e.team.iter().all(|k| by_key.contains_key(k)))
    {
        let mut k = e.team.clone();
        k.sort();
        // A composition on 2 targets is ranked apart from the same one on 1.
        k.push(format!("targets={}", e.target_count.max(1)));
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

/// What a ranking keeps of one gcsim run, so an unchanged configuration is not
/// simulated again (keys are gcsim character keys).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Measured {
    pub dps: Stat,
    pub character_dps: BTreeMap<String, f64>,
    pub waits: BTreeMap<String, BTreeMap<String, f64>>,
    pub iterations: u64,
    pub profile: crate::profile::Profile,
    /// gcsim did not finish this configuration in time: kept so it is not retried.
    #[serde(default)]
    pub timed_out: bool,
    /// gcsim key → final stats (see [`crate::SimResult::final_stats`]); empty in
    /// measurements kept by older versions.
    #[serde(default)]
    pub final_stats: BTreeMap<String, BTreeMap<String, f64>>,
}

impl Measured {
    /// A configuration gcsim did not finish in time (kept so it is not retried).
    pub fn timeout() -> Self {
        Measured {
            dps: Stat::default(),
            character_dps: BTreeMap::new(),
            waits: BTreeMap::new(),
            iterations: 0,
            profile: Default::default(),
            timed_out: true,
            final_stats: BTreeMap::new(),
        }
    }
}

impl From<SimResult> for Measured {
    fn from(r: SimResult) -> Self {
        Measured {
            character_dps: r
                .character_dps
                .into_iter()
                .map(|(k, s)| (k, s.mean))
                .collect(),
            dps: r.dps,
            waits: r.waits,
            iterations: r.iterations,
            profile: r.profile,
            timed_out: false,
            final_stats: r.final_stats,
        }
    }
}

/// Stable identity of an exact gcsim configuration. Measurements are kept apart
/// for each gcsim release (one file each), so the release is not part of it.
pub fn config_key(config: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in config.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}-{}", config.len())
}

/// How an analysis runs.
pub struct Options<'a> {
    /// Fights per variant.
    pub iterations: u32,
    /// gcsim processes at once.
    pub workers: usize,
    /// Set to stop: running gcsim processes are killed and no analysis is returned.
    pub cancel: Option<&'a AtomicBool>,
    /// Earlier results by [`config_key`], reused when the configuration is the same.
    pub known: &'a BTreeMap<String, Measured>,
    /// The best compositions (by ranking DPS) replayed at `confirm_iterations`
    /// fights, so the top of the ranking rests on many fights.
    pub confirm: usize,
    /// Same, for each number of targets above one.
    pub confirm_multi: usize,
    pub confirm_iterations: u32,
}

/// Result of one variant: measured (and whether reused), or `true` if too long.
type VariantResult = Result<(Measured, bool), bool>;

/// Outcome of one variant: `Ok((measured, reused))`, `Err(true)` stopped for taking
/// too long, `Err(false)` refused.
type Outcome<'a> = (usize, &'a Entry, Option<String>, VariantResult);

/// Simulates every candidate variant with the player's builds and keeps each
/// composition's best. `None` when cancelled; otherwise the analysis and the
/// measurement of every configuration it used (to reuse next time).
pub fn analyze(
    gd: &GameData,
    acc: &Account,
    entries: &[Entry],
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(Analysis, BTreeMap<String, Measured>)> {
    let started = std::time::Instant::now();
    let (groups, unequipped) = candidates(entries, acc);
    let jobs: Vec<(usize, &Entry)> = groups
        .iter()
        .enumerate()
        .flat_map(|(g, es)| es.iter().map(move |e| (g, *e)))
        .collect();
    let total = jobs.len() + opts.confirm.min(groups.len()) + 3 * opts.confirm_multi;
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let results: Mutex<Vec<Outcome>> = Mutex::new(Vec::new());
    let by_key: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect();
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    // The variant's exact gcsim configuration with the player's builds, as a
    // fixed-length fight (published length, or 90 s when unknown).
    let config_of = |e: &Entry, iterations: u32| -> Option<String> {
        let mine: Vec<String> = e
            .team
            .iter()
            .filter_map(|k| by_key.get(k).cloned())
            .collect();
        let secs = if e.sim_duration > 0.0 {
            e.sim_duration
        } else {
            90.0
        };
        with_account_builds(gd, acc, e, &mine)
            .ok()
            .map(|cfg| with_iterations(&with_duration(&cfg, secs), iterations))
    };
    std::thread::scope(|s| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, done, results, stopped, config_of) =
                (&jobs, &next, &done, &results, &stopped, &config_of);
            s.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(g, e)) = jobs.get(i) else { break };
                    let (key, r) = match config_of(e, opts.iterations) {
                        None => (None, Err(false)),
                        Some(cfg) => {
                            let key = config_key(&cfg);
                            let r = match opts.known.get(&key) {
                                Some(m) if m.timed_out => Err(true),
                                Some(m) => Ok((m.clone(), true)),
                                None => crate::run::run_cancellable(
                                    gcsim,
                                    &cfg,
                                    &workdir.join(format!("w{w}")),
                                    std::time::Duration::from_secs(60),
                                    opts.cancel,
                                )
                                .map(|r| (Measured::from(r), false))
                                .map_err(|e| matches!(e, crate::run::RunError::Timeout(_))),
                            };
                            (Some(key), r)
                        }
                    };
                    results.lock().expect("results").push((g, e, key, r));
                    progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
                }
            });
        }
    });
    if stopped() {
        return None;
    }
    let results = results.into_inner().expect("results");
    let count =
        |f: &dyn Fn(&VariantResult) -> bool| results.iter().filter(|(_, _, _, r)| f(r)).count();
    let failed = count(&|r| matches!(r, Err(false)));
    let timed_out = count(&|r| matches!(r, Err(true)));
    let reused = count(&|r| matches!(r, Ok((_, true))));
    let mut measured = BTreeMap::new();
    let mut best: BTreeMap<usize, (&Entry, Measured, usize)> = BTreeMap::new();
    for (g, e, key, r) in results {
        let (Some(key), r) = (key, r) else {
            continue;
        };
        let m = match r {
            Ok((m, _)) => m,
            // Too long: remembered so the next analysis does not wait for it again.
            Err(true) => {
                measured.insert(key, Measured::timeout());
                continue;
            }
            Err(false) => continue,
        };
        measured.insert(key, m.clone());
        let n = groups[g].len();
        match best.get(&g) {
            Some((_, b, _)) if b.dps.mean >= m.dps.mean => {}
            _ => {
                best.insert(g, (e, m, n));
            }
        }
    }
    // Confirmation: the best compositions replayed at many fights (one gcsim at a
    // time, each already uses every core); reused like any other measurement.
    let mut order: Vec<usize> = best.keys().copied().collect();
    order.sort_by(|a, b| best[b].1.dps.mean.total_cmp(&best[a].1.dps.mean));
    let targets_of = |g: &usize| best[g].0.target_count.max(1);
    let mut per_targets: BTreeMap<u32, usize> = BTreeMap::new();
    let order: Vec<usize> = order
        .into_iter()
        .filter(|g| {
            let n = per_targets.entry(targets_of(g)).or_default();
            *n += 1;
            *n <= if targets_of(g) == 1 {
                opts.confirm
            } else {
                opts.confirm_multi
            }
        })
        .collect();
    for g in order {
        if stopped() {
            return None;
        }
        let e = best[&g].0;
        if let Some(cfg) = config_of(e, opts.confirm_iterations) {
            let key = config_key(&cfg);
            let m = match opts.known.get(&key) {
                Some(m) if !m.timed_out => Some(m.clone()),
                Some(_) => None,
                None => match crate::run::run_cancellable(
                    gcsim,
                    &cfg,
                    &workdir.join("confirm"),
                    std::time::Duration::from_secs(120),
                    opts.cancel,
                ) {
                    Ok(r) => Some(Measured::from(r)),
                    Err(crate::run::RunError::Timeout(_)) => {
                        measured.insert(key.clone(), Measured::timeout());
                        None
                    }
                    Err(_) => None,
                },
            };
            if let Some(m) = m {
                measured.insert(key, m.clone());
                if let Some(b) = best.get_mut(&g) {
                    b.1 = m;
                }
            }
        }
        progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
    }
    if stopped() {
        return None;
    }
    let good = |k: &String| by_key.get(k).cloned().unwrap_or_else(|| k.clone());
    let mut ranked: Vec<Ranked> = best
        .into_values()
        .map(|(e, m, n)| Ranked {
            team: e.team.iter().map(good).collect(),
            entry_id: e.id.clone(),
            description: e.description.clone(),
            submitter: e.submitter.clone(),
            created: e.created,
            published_dps: e.published_dps,
            variants: n,
            dps: m.dps.mean,
            sd: m.dps.sd,
            character_dps: m.character_dps.iter().map(|(k, v)| (good(k), *v)).collect(),
            waits: m.waits.iter().map(|(k, w)| (good(k), w.clone())).collect(),
            iterations: m.iterations,
            targets: e.target_count.max(1),
            profile: m.profile,
        })
        .collect();
    // Single target first, then 2, 3… targets; best DPS first within each.
    ranked.sort_by(|x, y| x.targets.cmp(&y.targets).then(y.dps.total_cmp(&x.dps)));
    Some((
        Analysis {
            ranked,
            failed,
            timed_out,
            simulated: total,
            reused,
            unequipped,
            seconds: started.elapsed().as_secs_f64(),
        },
        measured,
    ))
}
