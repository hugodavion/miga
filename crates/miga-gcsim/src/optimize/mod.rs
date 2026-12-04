//! Advice measured by gcsim: the same published rotation replayed with one thing of
//! the player's build changed. The gain shown is the measured difference, never a
//! score or a weight (docs/PLAN.md, phase 4).
//!
//! - [`weapons`]: every owned weapon on each member.
//! - [`artifacts`]: every owned 5★ piece in each slot, kept one at a time.
//! - [`progression`]: one talent, level or weapon level at a time.
//! - [`sets`]: every 4-piece set a member can wear from owned pieces.

use crate::analysis::{Measured, config_key};
use crate::kqm::Entry;
use crate::{Problem, char_key, with_account_builds, with_duration, with_iterations};
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

mod artifacts;
mod progression;
mod sets;
mod solver;
mod weapons;

pub use artifacts::*;
pub use progression::*;
pub use sets::*;
pub use solver::*;
pub use weapons::*;

/// How an optimization test runs.
pub struct Options<'a> {
    pub iterations: u32,
    pub confirm_iterations: u32,
    pub workers: usize,
    pub cancel: Option<&'a AtomicBool>,
    pub known: &'a BTreeMap<String, Measured>,
    /// When true, candidate weapons below level 90 are simulated at 90/90 in the solver
    /// (preserving owned refinement; `SolvedBuild.weapon_level` still reports owned level).
    pub weapon_lvl90: bool,
    /// When set, `solve_team` optimizes only this GOOD character key (4× faster from character sheets).
    pub only_character: Option<String>,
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

/// What gcsim measured on one side of a comparison, to show why a change gains or
/// loses: DPS of each member, seconds each one waited and why, and the final stats
/// of the member changed. GOOD keys.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Why {
    pub character_dps: BTreeMap<String, f64>,
    pub waits: BTreeMap<String, BTreeMap<String, f64>>,
    /// Final stats of the member changed; empty when the measurement was kept by an
    /// older version.
    pub stats: BTreeMap<String, f64>,
}

impl Why {
    /// `member`: GOOD key of the member changed; `acc`: the account (for keys).
    pub fn of(m: &Measured, acc: &Account, member: &str) -> Why {
        let good: BTreeMap<String, String> = acc
            .characters
            .iter()
            .map(|c| (char_key(&c.key), c.key.clone()))
            .collect();
        let key = |k: &String| good.get(k).cloned().unwrap_or_else(|| k.clone());
        Why {
            character_dps: m.character_dps.iter().map(|(k, v)| (key(k), *v)).collect(),
            waits: m.waits.iter().map(|(k, v)| (key(k), v.clone())).collect(),
            stats: m
                .final_stats
                .get(&char_key(member))
                .cloned()
                .unwrap_or_default(),
        }
    }
}

/// 95 % interval of the difference of two means measured over fights.
pub fn interval(sd_a: f64, n_a: u64, sd_b: f64, n_b: u64) -> f64 {
    let se = |sd: f64, n: u64| sd / (n.max(1) as f64).sqrt();
    1.96 * se(sd_a, n_a).hypot(se(sd_b, n_b))
}
