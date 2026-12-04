//! Progression: each member raised one step at a time (talent, level, weapon level).

use super::{Options, fight_config, measure};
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
    /// What gcsim measured before and after this step.
    #[serde(default)]
    pub before: Option<super::Why>,
    #[serde(default)]
    pub after: Option<super::Why>,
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
    let targets: Vec<String> = team
        .iter()
        .filter(|c| {
            opts.only_character
                .as_deref()
                .is_none_or(|o| o.is_empty() || o == c.as_str())
        })
        .cloned()
        .collect();
    let steps = [
        Step::Attack,
        Step::Skill,
        Step::Burst,
        Step::Level90,
        Step::WeaponLevel90,
    ];
    let jobs: Vec<(String, Step, Account, u32, u32)> = targets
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
                            before: Some(super::Why::of(base, acc, c)),
                            after: Some(super::Why::of(&m, a, c)),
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
