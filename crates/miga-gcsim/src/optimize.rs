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

// --- artifacts ---------------------------------------------------------------------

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

/// 95 % interval of the difference of two means measured over fights.
pub fn interval(sd_a: f64, n_a: u64, sd_b: f64, n_b: u64) -> f64 {
    let se = |sd: f64, n: u64| sd / (n.max(1) as f64).sqrt();
    1.96 * se(sd_a, n_a).hypot(se(sd_b, n_b))
}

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
    let jobs: Vec<(String, Slot, usize)> = team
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

// --- progression -------------------------------------------------------------------

/// One way to raise a member, as gcsim can simulate it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Step {
    /// One more level of the normal-attack, skill or burst talent (up to 10).
    Attack,
    Skill,
    Burst,
    /// Character to level 90 (ascension 6).
    Level90,
    /// Equipped weapon to level 90 (ascension 6).
    WeaponLevel90,
}

/// A step measured on a team: its DPS against the build as exported.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StepGain {
    pub character: String,
    pub step: Step,
    /// The value before and after (talent level, or level).
    pub from: u32,
    pub to: u32,
    pub dps: f64,
    pub sd: f64,
    pub base_dps: f64,
    pub base_sd: f64,
    pub iterations: u64,
}

/// The account with `step` applied to `character`, or `None` when it is already at
/// the top (talent 10, level 90, no weapon or weapon at 90).
pub fn with_step(acc: &Account, character: &str, step: Step) -> Option<(Account, u32, u32)> {
    let mut a = acc.clone();
    if step == Step::WeaponLevel90 {
        let (i, w) = acc.weapon_of(character)?;
        if w.level >= 90 {
            return None;
        }
        let from = w.level;
        a.weapons[i].level = 90;
        a.weapons[i].ascension = 6;
        return Some((a, from, 90));
    }
    let c = a.characters.iter_mut().find(|c| c.key == character)?;
    let talent = match step {
        Step::Attack => Some(&mut c.talents.auto),
        Step::Skill => Some(&mut c.talents.skill),
        Step::Burst => Some(&mut c.talents.burst),
        _ => None,
    };
    match talent {
        Some(t) if *t < 10 => {
            let from = *t;
            *t += 1;
            Some((a, from, from + 1))
        }
        Some(_) => None,
        None if c.level < 90 => {
            let from = c.level;
            c.level = 90;
            c.ascension = 6;
            Some((a, from, 90))
        }
        None => None,
    }
}

/// Every step of every owned member of `entry`'s team, each measured alone against
/// the build as exported at `confirm_iterations` fights. `None` when cancelled.
pub fn progression(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(Vec<StepGain>, BTreeMap<String, Measured>)> {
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
    let steps = [
        Step::Attack,
        Step::Skill,
        Step::Burst,
        Step::Level90,
        Step::WeaponLevel90,
    ];
    let jobs: Vec<(String, Step, Account, u32, u32)> = team
        .iter()
        .flat_map(|c| {
            steps.iter().filter_map(move |s| {
                with_step(acc, c, *s).map(|(a, from, to)| (c.clone(), *s, a, from, to))
            })
        })
        .collect();
    let total = jobs.len() + 1;
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    let tick = || progress(done.fetch_add(1, Ordering::SeqCst) + 1, total);
    let base = fight_config(gd, acc, entry, opts.confirm_iterations)
        .ok()
        .and_then(|cfg| measure(gcsim, &cfg, &workdir.join("base"), opts, &new))?;
    tick();
    let gains: Mutex<Vec<StepGain>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, new, gains, stopped, tick, base) =
                (&jobs, &next, &new, &gains, &stopped, &tick, &base);
            sc.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some((c, s, a, from, to)) = jobs.get(i) else {
                        break;
                    };
                    let m = fight_config(gd, a, entry, opts.confirm_iterations)
                        .ok()
                        .and_then(|cfg| {
                            measure(gcsim, &cfg, &workdir.join(format!("w{w}")), opts, new)
                        });
                    if let Some(m) = m {
                        gains.lock().expect("gains").push(StepGain {
                            character: c.clone(),
                            step: *s,
                            from: *from,
                            to: *to,
                            dps: m.dps.mean,
                            sd: m.dps.sd,
                            base_dps: base.dps.mean,
                            base_sd: base.dps.sd,
                            iterations: m.iterations,
                        });
                    }
                    tick();
                }
            });
        }
    });
    if stopped() {
        return None;
    }
    let mut gains = gains.into_inner().expect("gains");
    gains.sort_by(|a, b| (b.dps - b.base_dps).total_cmp(&(a.dps - a.base_dps)));
    progress(total, total);
    Some((gains, new.into_inner().expect("measured")))
}
