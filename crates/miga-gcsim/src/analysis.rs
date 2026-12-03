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
    /// Members auto-equipped from inventory in potential mode (missing weapon or pieces).
    #[serde(default)]
    pub auto_equipped: Vec<String>,
    /// Whether an ER-stalled member was rescued with owned ER gear in potential mode.
    #[serde(default)]
    pub er_rescued: bool,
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

/// Fully owned published variants grouped by composition, including compositions
/// whose members lack a weapon (used in potential mode, where missing gear is
/// filled from inventory).
pub fn candidates_all<'a>(entries: &'a [Entry], acc: &Account) -> Vec<Vec<&'a Entry>> {
    let by_key: BTreeMap<String, String> = acc
        .characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect();
    let mut groups: BTreeMap<Vec<String>, Vec<&Entry>> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| e.valid && e.team.iter().all(|k| by_key.contains_key(k)))
    {
        let mut k = e.team.clone();
        k.sort();
        k.push(format!("targets={}", e.target_count.max(1)));
        groups.entry(k).or_default().push(e);
    }
    // Keep at most the 2 highest-published-DPS variants per composition so potential
    // mode stays fast instead of simulating 8 redundant variants of the same team.
    groups
        .into_values()
        .map(|mut es| {
            es.sort_by(|a, b| b.published_dps.total_cmp(&a.published_dps));
            es.truncate(2);
            es
        })
        .collect()
}

/// Detects characters whose KQM rotation script explicitly loops/waits on a
/// Favonius or Sacrificial weapon cooldown (`mods.favonius-cd` / `mods.sacrificial-cd`).
/// Returns `(GOOD character key, required weapon substring)` pairs.
pub fn script_required_weapons(
    entry: &Entry,
    by_key: &BTreeMap<String, String>,
) -> Vec<(String, &'static str)> {
    let mut out = Vec::new();
    for ck in &entry.team {
        let Some(good) = by_key.get(ck) else {
            continue;
        };
        let alias = crate::optimize::alias_in_config(&entry.config, &entry.team, ck);
        for needle in ["favonius", "sacrificial"] {
            let pat = format!(".{alias}.mods.{needle}-cd");
            let pat_ck = format!(".{ck}.mods.{needle}-cd");
            if entry.config.contains(&pat) || entry.config.contains(&pat_ck) {
                out.push((good.clone(), needle));
            }
        }
    }
    out
}

/// Returns true if a simulation clearly deadlocked inside a KQM script condition
/// (e.g. infinite `while` loop on an unequipped weapon proc): DPS collapsed below
/// 5% of the published DPS.
pub fn is_script_deadlock(entry: &Entry, m: &Measured) -> bool {
    entry.published_dps > 1_000.0 && m.dps.mean < entry.published_dps * 0.05
}

/// Equips concrete owned gear from inventory onto any member of `team` missing a
/// weapon or artifact slots (never stealing from a teammate). Returns the updated
/// account and the GOOD keys of members who received gear.
pub fn auto_equip_team(gd: &GameData, acc: &Account, team: &[String]) -> (Account, Vec<String>) {
    use miga_account::model::Slot;
    let mut a = acc.clone();
    let mut touched = Vec::new();
    let k = crate::keys();

    for c in team {
        let mut changed = false;
        if a.weapon_of(c).is_none()
            && let Some(kind) = gd.character(c).map(|d| d.weapon_type)
        {
            let best_wp = a
                .weapons
                .iter()
                .enumerate()
                .filter(|(_, w)| {
                    gd.weapon(&w.key).is_some_and(|d| d.weapon_type == kind)
                        && k.weapons.contains(&w.key.to_lowercase())
                        && w.equipped_by
                            .as_deref()
                            .is_none_or(|h| !team.iter().any(|t| t == h))
                })
                .max_by_key(|(_, w)| {
                    let rar = gd.weapon(&w.key).map(|d| d.rarity).unwrap_or(0);
                    (w.level, rar, w.refinement, w.equipped_by.is_none())
                })
                .map(|(i, _)| i);
            if let Some(wi) = best_wp {
                a.weapons[wi].equipped_by = Some(c.clone());
                changed = true;
            }
        }
        for slot in Slot::ALL {
            let has_slot = a.artifacts_of(c).any(|(_, art)| art.slot == slot);
            if has_slot {
                continue;
            }
            let best_art = a
                .artifacts
                .iter()
                .enumerate()
                .filter(|(_, art)| {
                    art.slot == slot
                        && art.rarity == 5
                        && k.sets.contains(&art.set_key.to_lowercase())
                        && art
                            .equipped_by
                            .as_deref()
                            .is_none_or(|h| !team.iter().any(|t| t == h))
                })
                .max_by(|(_, x), (_, y)| {
                    let score = |art: &miga_account::model::Artifact| -> f64 {
                        let cv: f64 = art
                            .substats
                            .iter()
                            .map(|s| match s.key.good_key() {
                                "critRate_" => s.value * 2.0,
                                "critDMG_" => s.value,
                                "enerRech_" => s.value * 0.5,
                                _ => 0.0,
                            })
                            .sum();
                        (art.level as f64) * 10.0 + cv
                    };
                    score(x).total_cmp(&score(y))
                })
                .map(|(i, _)| i);
            if let Some(ai) = best_art {
                a.artifacts[ai].equipped_by = Some(c.clone());
                changed = true;
            }
        }
        if changed {
            touched.push(c.clone());
        }
    }
    (a, touched)
}

/// Builds up to 2 concrete ER-rescue variants for members stalling on energy
/// (`energy_wait >= 3.0s`): (1) highest-ER owned 5★ Sands on each stalled member,
/// (2) owned Favonius weapon (plus ER Sands) on each stalled member.
pub fn er_rescue_variants(
    gd: &GameData,
    acc: &Account,
    team: &[String],
    stalled: &[String],
) -> Vec<Account> {
    use miga_account::model::Slot;
    let k = crate::keys();
    let mut sands_acc = acc.clone();
    let mut sands_changed = false;
    for c in stalled {
        let best_er_sands = sands_acc
            .artifacts
            .iter()
            .enumerate()
            .filter(|(_, art)| {
                art.slot == Slot::Sands
                    && art.rarity == 5
                    && art.main_stat.good_key() == "enerRech_"
                    && k.sets.contains(&art.set_key.to_lowercase())
                    && art
                        .equipped_by
                        .as_deref()
                        .is_none_or(|h| h != c && !team.iter().any(|t| t == h))
            })
            .max_by_key(|(_, art)| art.level)
            .map(|(i, _)| i);
        if let Some(ai) = best_er_sands {
            sands_acc = crate::optimize::with_artifact(&sands_acc, c, ai);
            sands_changed = true;
        }
    }

    let mut fav_acc = sands_acc.clone();
    let mut fav_changed = false;
    for c in stalled {
        let Some(kind) = gd.character(c).map(|d| d.weapon_type) else {
            continue;
        };
        let fav = fav_acc
            .weapons
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                gd.weapon(&w.key).is_some_and(|d| d.weapon_type == kind)
                    && w.key.to_lowercase().contains("favonius")
                    && k.weapons.contains(&w.key.to_lowercase())
                    && w.equipped_by
                        .as_deref()
                        .is_none_or(|h| h != c && !team.iter().any(|t| t == h))
            })
            .max_by_key(|(_, w)| (w.refinement, w.level))
            .map(|(i, _)| i);
        if let Some(wi) = fav {
            fav_acc = crate::optimize::with_weapon(&fav_acc, c, wi);
            fav_changed = true;
        }
    }

    let mut out = Vec::new();
    if sands_changed {
        out.push(sands_acc);
    }
    if fav_changed {
        out.push(fav_acc);
    }
    out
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
    /// When true, unequipped members are auto-equipped with concrete owned gear from
    /// inventory and ER-stalled teams get a concrete ER-sands / Favonius rescue pass.
    pub potential: bool,
}

/// Result of one variant: measured (and whether reused), or `true` if too long.
type VariantResult = Result<(Measured, bool), bool>;

/// Outcome of one variant: `Ok((measured, reused))`, `Err(true)` stopped for taking
/// too long, `Err(false)` refused, plus any per-variant account override (e.g. Favonius).
type Outcome<'a> = (usize, &'a Entry, Option<String>, Option<Account>, VariantResult);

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
    let (groups, unequipped) = if opts.potential {
        (candidates_all(entries, acc), BTreeMap::new())
    } else {
        candidates(entries, acc)
    };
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

    // In potential mode, precompute one concrete auto-equipped account per composition.
    let group_accounts: Vec<Option<(Account, Vec<String>)>> = if opts.potential {
        groups
            .iter()
            .map(|es| {
                let e = es.first()?;
                let mine: Vec<String> = e
                    .team
                    .iter()
                    .filter_map(|k| by_key.get(k).cloned())
                    .collect();
                Some(auto_equip_team(gd, acc, &mine))
            })
            .collect()
    } else {
        vec![None; groups.len()]
    };

    // The variant's exact gcsim configuration with `use_acc`'s builds, as a
    // fixed-length fight (published length, or 90 s when unknown).
    let config_for = |use_acc: &Account, e: &Entry, iterations: u32| -> Option<String> {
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
        with_account_builds(gd, use_acc, e, &mine)
            .ok()
            .map(|cfg| with_iterations(&with_duration(&cfg, secs), iterations))
    };
    std::thread::scope(|s| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, done, results, stopped, config_for, group_accounts, by_key) = (
                &jobs,
                &next,
                &done,
                &results,
                &stopped,
                &config_for,
                &group_accounts,
                &by_key,
            );
            s.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(g, e)) = jobs.get(i) else { break };
                    let use_acc = group_accounts[g].as_ref().map_or(acc, |(a, _)| a);
                    // Handle KQM scripts that loop on `.mods.favonius-cd` / `.mods.sacrificial-cd`:
                    // in potential mode, equip an owned matching weapon; otherwise skip deadlocked scripts.
                    let reqs = script_required_weapons(e, by_key);
                    let mut owned_override: Option<Account> = None;
                    if !reqs.is_empty() {
                        let mut a = use_acc.clone();
                        let mine: Vec<String> = e
                            .team
                            .iter()
                            .filter_map(|k| by_key.get(k).cloned())
                            .collect();
                        let mut ok = true;
                        for (c, needle) in &reqs {
                            let has_it = a
                                .weapon_of(c)
                                .is_some_and(|(_, w)| w.key.to_lowercase().contains(needle));
                            if has_it {
                                continue;
                            }
                            if !opts.potential {
                                ok = false;
                                break;
                            }
                            let Some(kind) = gd.character(c).map(|d| d.weapon_type) else {
                                ok = false;
                                break;
                            };
                            let k = crate::keys();
                            let found = a
                                .weapons
                                .iter()
                                .enumerate()
                                .filter(|(_, w)| {
                                    gd.weapon(&w.key).is_some_and(|d| d.weapon_type == kind)
                                        && w.key.to_lowercase().contains(needle)
                                        && k.weapons.contains(&w.key.to_lowercase())
                                        && w.equipped_by
                                            .as_deref()
                                            .is_none_or(|h| h != c && !mine.iter().any(|t| t == h))
                                })
                                .max_by_key(|(_, w)| (w.refinement, w.level))
                                .map(|(idx, _)| idx);
                            match found {
                                Some(wi) => a = crate::optimize::with_weapon(&a, c, wi),
                                None => {
                                    ok = false;
                                    break;
                                }
                            }
                        }
                        if !ok {
                            results
                                .lock()
                                .expect("results")
                                .push((g, e, None, None, Err(false)));
                            progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
                            continue;
                        }
                        owned_override = Some(a);
                    }
                    let final_acc = owned_override.as_ref().unwrap_or(use_acc);
                    let (key, r) = match config_for(final_acc, e, opts.iterations) {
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
                    results
                        .lock()
                        .expect("results")
                        .push((g, e, key, owned_override, r));
                    progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
                }
            });
        }
    });
    if stopped() {
        return None;
    }
    let results = results.into_inner().expect("results");
    let count = |f: &dyn Fn(&VariantResult) -> bool| {
        results.iter().filter(|(_, _, _, _, r)| f(r)).count()
    };
    let failed = count(&|r| matches!(r, Err(false)));
    let timed_out = count(&|r| matches!(r, Err(true)));
    let reused = count(&|r| matches!(r, Ok((_, true))));
    let mut measured = BTreeMap::new();
    // g → (best entry, measured, variant count, optional rescued/override account, er_rescued)
    type BestEntry<'a> = (&'a Entry, Measured, usize, Option<Account>, bool);
    let mut best: BTreeMap<usize, BestEntry> = BTreeMap::new();
    for (g, e, key, owned_override, r) in results {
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
        // Reject variants that deadlocked in a KQM script condition (< 5% published DPS).
        if is_script_deadlock(e, &m) {
            continue;
        }
        let n = groups[g].len();
        match best.get(&g) {
            Some((_, b, _, _, _)) if b.dps.mean >= m.dps.mean => {}
            _ => {
                best.insert(g, (e, m, n, owned_override, false));
            }
        }
    }

    // Potential mode: quick concrete ER-rescue pass for compositions stalling on energy.
    if opts.potential {
        let mut rescue_jobs: Vec<(usize, &Entry, Account)> = Vec::new();
        for (&g, (e, m, _, override_acc, _)) in &best {
            let stalled: Vec<String> = m
                .waits
                .iter()
                .filter(|(_, w)| w.get("energy").copied().unwrap_or(0.0) >= 3.0)
                .filter_map(|(ck, _)| by_key.get(ck).cloned())
                .collect();
            if stalled.is_empty() {
                continue;
            }
            let base_acc = override_acc
                .as_ref()
                .or_else(|| group_accounts[g].as_ref().map(|(a, _)| a))
                .unwrap_or(acc);
            let mine: Vec<String> = e
                .team
                .iter()
                .filter_map(|k| by_key.get(k).cloned())
                .collect();
            for rescued in er_rescue_variants(gd, base_acc, &mine, &stalled) {
                rescue_jobs.push((g, *e, rescued));
            }
        }
        if !rescue_jobs.is_empty() {
            let r_next = AtomicUsize::new(0);
            let r_out: Mutex<Vec<(usize, Account, String, Measured)>> = Mutex::new(Vec::new());
            std::thread::scope(|s| {
                for w in 0..opts.workers.max(1) {
                    let (rescue_jobs, r_next, r_out, stopped, config_for) =
                        (&rescue_jobs, &r_next, &r_out, &stopped, &config_for);
                    s.spawn(move || {
                        while !stopped() {
                            let i = r_next.fetch_add(1, Ordering::SeqCst);
                            let Some((g, e, r_acc)) = rescue_jobs.get(i) else {
                                break;
                            };
                            let Some(cfg) = config_for(r_acc, e, opts.iterations) else {
                                continue;
                            };
                            let key = config_key(&cfg);
                            let m = match opts.known.get(&key) {
                                Some(m) if !m.timed_out => Some(m.clone()),
                                Some(_) => None,
                                None => crate::run::run_cancellable(
                                    gcsim,
                                    &cfg,
                                    &workdir.join(format!("er{w}")),
                                    std::time::Duration::from_secs(60),
                                    opts.cancel,
                                )
                                .ok()
                                .map(Measured::from),
                            };
                            if let Some(m) = m {
                                r_out
                                    .lock()
                                    .expect("rescue")
                                    .push((*g, r_acc.clone(), key, m));
                            }
                        }
                    });
                }
            });
            if stopped() {
                return None;
            }
            for (g, r_acc, key, m) in r_out.into_inner().expect("rescue") {
                measured.insert(key, m.clone());
                if let Some(b) = best.get_mut(&g)
                    && m.dps.mean > b.1.dps.mean
                {
                    b.1 = m;
                    b.3 = Some(r_acc);
                    b.4 = true;
                }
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
        let use_acc = best[&g]
            .3
            .as_ref()
            .or_else(|| group_accounts[g].as_ref().map(|(a, _)| a))
            .unwrap_or(acc);
        if let Some(cfg) = config_for(use_acc, e, opts.confirm_iterations) {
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
        .into_iter()
        .map(|(g, (e, m, n, _, er_rescued))| Ranked {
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
            auto_equipped: group_accounts[g]
                .as_ref()
                .map(|(_, who)| who.clone())
                .unwrap_or_default(),
            er_rescued,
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
