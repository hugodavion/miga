//! Account analysis: every published composition the player can field, replayed by
//! gcsim with the player's builds, ranked by the player's own DPS.

use crate::kqm::Entry;
use crate::{SimResult, Stat, with_account_builds, with_duration, with_iterations};
use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Assumptions extracted from a KQM gcsim configuration so the player can judge
/// comparability across rotations (constellations, target level/resist, free energy).
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KqmAssumptions {
    /// GOOD character key → constellation assumed by the published config.
    #[serde(default)]
    pub constellations: BTreeMap<String, u32>,
    #[serde(default)]
    pub target_level: Option<u32>,
    /// Target elemental/physical base resist in percentage points (e.g. `10.0` for 10%).
    #[serde(default)]
    pub target_resist: Option<f64>,
    /// Free energy particles line summary (e.g. `"480-720f, +1"`).
    #[serde(default)]
    pub energy_interval: Option<String>,
    /// GOOD character key → `start_energy` the author wrote for it. Empty = every
    /// character starts with full energy (gcsim's default, measured on v2.50.0).
    #[serde(default)]
    pub start_energy: BTreeMap<String, u32>,
}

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
    /// Published config assumptions (constellations, target level/resist, energy particles).
    #[serde(default)]
    pub assumptions: KqmAssumptions,
    /// Potential only: `dps` was measured with the gear the player wears now, because
    /// it did better than the published build.
    #[serde(default)]
    pub own_gear: bool,
    /// Potential only: what the current gear measured, even when the published build
    /// did better (an optimised build is compared with it).
    #[serde(default)]
    pub own: Option<OwnMeasure>,
}

/// gcsim's measure of a team with the gear the player wears now.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnMeasure {
    pub dps: f64,
    pub sd: f64,
    pub iterations: u64,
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
    /// Compositions measured but left out of the ranking, with the reason.
    #[serde(default)]
    pub excluded: Vec<Excluded>,
    /// Wall-clock seconds of the analysis.
    #[serde(default)]
    pub seconds: f64,
    /// Whether the "my weapons only" box was on for this analysis.
    #[serde(default)]
    pub owned_weapons_only: bool,
}

/// What makes two rotations the same team in the ranking. GOOD keys, so `aether*` and
/// `lumine*` variants of a Traveler team merge; 2 targets are ranked apart from 1.
fn composition(e: &Entry, by_key: &BTreeMap<String, String>) -> Vec<String> {
    let mut k: Vec<String> = e.team.iter().map(|ck| by_key[ck].clone()).collect();
    k.sort();
    k.push(format!("targets={}", e.target_count.max(1)));
    k
}

/// Fully owned, single-target published variants whose members all have a weapon
/// equipped, grouped by composition; and, for compositions left out only because
/// of unequipped members, how many each such member would unlock.
pub fn candidates<'a>(
    entries: &'a [Entry],
    acc: &Account,
) -> (Vec<Vec<&'a Entry>>, BTreeMap<String, usize>) {
    let by_key = crate::owned_key_map(acc);
    let mut groups: BTreeMap<Vec<String>, Vec<&Entry>> = BTreeMap::new();
    let mut blocked: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| e.valid && e.team.iter().all(|k| by_key.contains_key(k)))
    {
        let k = composition(e, &by_key);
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

/// Why an owned character can appear in no ranking, whatever the gear.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Absence {
    /// The gcsim release in use does not know the character.
    UnknownToGcsim,
    /// No rotation (published or custom) holds the character.
    NoRotation,
    /// Every rotation holding the character needs others the player does not own:
    /// `missing` (GOOD keys) is the shortest such list.
    MissingTeammates { missing: Vec<String> },
}

/// The owned characters no rotation can field, with the reason (GOOD key → reason).
/// A character in at least one fully owned team is left out: the ranking, or its
/// lists of excluded and unequipped teams, speaks for them.
pub fn absences(gd: &GameData, acc: &Account, entries: &[Entry]) -> BTreeMap<String, Absence> {
    let by_key = crate::owned_key_map(acc);
    let known = crate::config::keys();
    // gcsim key → GOOD key for characters the player does not own.
    let good_of = |k: &String| {
        gd.characters
            .keys()
            .find(|g| crate::char_keys(g).contains(k))
            .cloned()
            .unwrap_or_else(|| k.clone())
    };
    let mut out = BTreeMap::new();
    for c in &acc.characters {
        let mine = crate::char_keys(&c.key);
        if !mine.iter().any(|k| known.characters.contains(k)) {
            out.insert(c.key.clone(), Absence::UnknownToGcsim);
            continue;
        }
        let shortest = entries
            .iter()
            .filter(|e| e.valid && e.team.iter().any(|k| mine.contains(k)))
            .map(|e| {
                e.team
                    .iter()
                    .filter(|k| !by_key.contains_key(*k))
                    .collect::<Vec<_>>()
            })
            .min_by_key(Vec::len);
        match shortest {
            None => {
                out.insert(c.key.clone(), Absence::NoRotation);
            }
            Some(missing) if !missing.is_empty() => {
                let missing = missing.into_iter().map(good_of).collect();
                out.insert(c.key.clone(), Absence::MissingTeammates { missing });
            }
            Some(_) => {}
        }
    }
    out
}

/// Parses the published constellation (`cons=N`) for each team member in a KQM config.
pub fn entry_constellations(entry: &Entry) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    let aliases: BTreeMap<String, String> = entry
        .team
        .iter()
        .map(|ck| {
            let alias = crate::optimize::alias_in_config(&entry.config, &entry.team, ck);
            (alias, ck.clone())
        })
        .collect();
    for line in entry.config.lines() {
        let trimmed = crate::kqm::strip_comment(line).trim();
        let mut parts = trimmed.split_whitespace();
        let Some(first) = parts.next() else { continue };
        let Some(second) = parts.next() else { continue };
        if second != "char" {
            continue;
        }
        let ck = aliases
            .get(first)
            .cloned()
            .or_else(|| entry.team.iter().find(|k| *k == first).cloned());
        let Some(ck) = ck else { continue };
        for tok in parts {
            let tok = tok.trim_end_matches(';');
            if let Some(v) = tok.strip_prefix("cons=")
                && let Ok(n) = v.parse::<u32>()
            {
                out.insert(ck.clone(), n);
            }
        }
    }
    out
}

/// Total missing constellations across a team relative to what the KQM script assumed.
fn missing_constellations(entry: &Entry, acc: &Account, by_key: &BTreeMap<String, String>) -> u32 {
    let pub_cons = entry_constellations(entry);
    entry
        .team
        .iter()
        .map(|ck| {
            let need = pub_cons.get(ck).copied().unwrap_or(0);
            let have = by_key
                .get(ck)
                .and_then(|good| acc.character(good))
                .map(|c| c.constellation)
                .unwrap_or(0);
            need.saturating_sub(have)
        })
        .sum()
}

/// Fully owned published variants grouped by composition, including compositions
/// whose members lack a weapon (used in potential mode, where missing gear is
/// filled from inventory).
pub fn candidates_all<'a>(entries: &'a [Entry], acc: &Account) -> Vec<Vec<&'a Entry>> {
    let by_key = crate::owned_key_map(acc);
    let mut groups: BTreeMap<Vec<String>, Vec<&Entry>> = BTreeMap::new();
    for e in entries
        .iter()
        .filter(|e| e.valid && e.team.iter().all(|k| by_key.contains_key(k)))
    {
        groups.entry(composition(e, &by_key)).or_default().push(e);
    }
    // Prefer variants whose published constellations the player actually owns
    // (avoiding C1/C2/C6-only rotations that stall at C0), then highest published DPS.
    groups
        .into_values()
        .map(|mut es| {
            es.sort_by(|a, b| {
                let ma = missing_constellations(a, acc, &by_key);
                let mb = missing_constellations(b, acc, &by_key);
                ma.cmp(&mb).then_with(|| b.published_dps.total_cmp(&a.published_dps))
            });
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

/// Share of the published DPS under which a script is considered stalled (percent).
const DEADLOCK_PCT: f64 = 5.0;
/// Share of the published DPS and cooldown wait (s per fight) from which a team
/// missing constellations is left out.
const STALL_PCT: f64 = 50.0;
const STALL_WAIT_S: f64 = 3.0;

/// Why a measured composition is kept out of the ranking.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExclusionReason {
    ScriptStalled,
    MissingConstellation,
    /// The rotation waits on a Favonius / Sacrificial weapon the member does not wear.
    MissingWeapon,
}

/// A weapon family a rotation script waits on (`mods.favonius-cd`) and that the
/// player does not have on that member.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissingWeapon {
    /// GOOD key of the member.
    pub character: String,
    /// `favonius` or `sacrificial`, as the script names it.
    pub family: String,
}

/// A composition left out of the ranking, with what was measured and the limits
/// applied, so the app can say it instead of dropping it silently.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Excluded {
    pub team: Vec<String>,
    pub entry_id: String,
    pub targets: u32,
    pub reason: ExclusionReason,
    /// Total over all targets, like [`Ranked::dps`].
    pub dps: f64,
    /// Per target, like [`Ranked::published_dps`].
    pub published_dps: f64,
    pub iterations: u64,
    pub missing_constellations: u32,
    /// Longest skill or burst cooldown wait of one member, seconds per fight.
    pub cooldown_wait: f64,
    pub limit_pct: f64,
    pub wait_limit: f64,
    /// Filled for [`ExclusionReason::MissingWeapon`]: nothing was measured then, so
    /// `dps`, `iterations` and the limits above are zero.
    #[serde(default)]
    pub missing_weapons: Vec<MissingWeapon>,
}

fn max_cooldown_wait(m: &Measured) -> f64 {
    m.waits
        .values()
        .map(|w| {
            w.get("skill_cd")
                .copied()
                .unwrap_or(0.0)
                .max(w.get("burst_cd").copied().unwrap_or(0.0))
        })
        .fold(0.0_f64, f64::max)
}

/// Applies the two exclusion rules to one measured variant.
pub fn exclusion(
    entry: &Entry,
    acc: &Account,
    by_key: &BTreeMap<String, String>,
    m: &Measured,
) -> Option<Excluded> {
    let (reason, limit_pct) = if is_script_deadlock(entry, m) {
        (ExclusionReason::ScriptStalled, DEADLOCK_PCT)
    } else if is_constellation_stall(entry, acc, by_key, m) {
        (ExclusionReason::MissingConstellation, STALL_PCT)
    } else {
        return None;
    };
    Some(Excluded {
        team: entry
            .team
            .iter()
            .map(|k| by_key.get(k).cloned().unwrap_or_else(|| k.clone()))
            .collect(),
        entry_id: entry.id.clone(),
        targets: entry.target_count.max(1),
        reason,
        dps: m.dps.mean,
        published_dps: entry.published_dps,
        iterations: m.iterations,
        missing_constellations: missing_constellations(entry, acc, by_key),
        cooldown_wait: max_cooldown_wait(m),
        limit_pct,
        wait_limit: STALL_WAIT_S,
        missing_weapons: Vec::new(),
    })
}

/// Weapon families the rotation waits on that the member does not wear. The
/// script loops forever without that weapon's cooldown, so such a variant is not
/// simulated.
fn absent_weapons(
    entry: &Entry,
    acc: &Account,
    by_key: &BTreeMap<String, String>,
) -> Vec<MissingWeapon> {
    script_required_weapons(entry, by_key)
        .into_iter()
        .filter(|(c, needle)| {
            !acc.weapon_of(c)
                .is_some_and(|(_, w)| w.key.to_lowercase().contains(needle))
        })
        .map(|(character, family)| MissingWeapon { character, family: family.to_string() })
        .collect()
}

/// The exclusion record of a variant that was not simulated because the rotation
/// needs a weapon the player does not wear; `None` when nothing is missing.
pub fn missing_weapon_exclusion(
    entry: &Entry,
    acc: &Account,
    by_key: &BTreeMap<String, String>,
) -> Option<Excluded> {
    let missing_weapons = absent_weapons(entry, acc, by_key);
    if missing_weapons.is_empty() {
        return None;
    }
    Some(Excluded {
        team: entry
            .team
            .iter()
            .map(|k| by_key.get(k).cloned().unwrap_or_else(|| k.clone()))
            .collect(),
        entry_id: entry.id.clone(),
        targets: entry.target_count.max(1),
        reason: ExclusionReason::MissingWeapon,
        dps: 0.0,
        published_dps: entry.published_dps,
        iterations: 0,
        missing_constellations: missing_constellations(entry, acc, by_key),
        cooldown_wait: 0.0,
        limit_pct: 0.0,
        wait_limit: 0.0,
        missing_weapons,
    })
}

/// One line per composition that has no ranked variant: its best rejected one.
pub fn excluded_compositions(
    rejected: Vec<(usize, Excluded)>,
    is_ranked: impl Fn(usize) -> bool,
) -> Vec<Excluded> {
    let mut best: BTreeMap<usize, Excluded> = BTreeMap::new();
    for (g, x) in rejected {
        if is_ranked(g) || best.get(&g).is_some_and(|b| b.dps >= x.dps) {
            continue;
        }
        best.insert(g, x);
    }
    let mut out: Vec<Excluded> = best.into_values().collect();
    out.sort_by(|x, y| x.targets.cmp(&y.targets).then(y.dps.total_cmp(&x.dps)));
    out
}

/// Measured DPS per target. `Measured` holds the total over all targets while the
/// published figure is per target, so both limits below compare this value.
fn measured_per_target(entry: &Entry, m: &Measured) -> f64 {
    m.dps.mean / f64::from(entry.target_count.max(1))
}

/// Returns true if a simulation clearly deadlocked inside a KQM script condition
/// (e.g. infinite `while` loop on an unequipped weapon proc): DPS per target
/// collapsed below 5% of the published DPS.
pub fn is_script_deadlock(entry: &Entry, m: &Measured) -> bool {
    entry.published_dps > 1_000.0
        && measured_per_target(entry, m) < entry.published_dps * DEADLOCK_PCT / 100.0
}

/// Returns true if a KQM script assumed higher constellations than the player owns
/// and consequently stalled on skill/burst cooldown (`>= 3s`) with severe DPS loss.
pub fn is_constellation_stall(
    entry: &Entry,
    acc: &Account,
    by_key: &BTreeMap<String, String>,
    m: &Measured,
) -> bool {
    if missing_constellations(entry, acc, by_key) == 0 {
        return false;
    }
    max_cooldown_wait(m) >= STALL_WAIT_S
        && entry.published_dps > 1_000.0
        && measured_per_target(entry, m) < entry.published_dps * STALL_PCT / 100.0
}

/// Extracts published KQM assumptions (constellations, target lvl/resist, free energy)
/// from a gcsim configuration for transparent display.
pub fn entry_assumptions(entry: &Entry, by_key: &BTreeMap<String, String>) -> KqmAssumptions {
    let raw_cons = entry_constellations(entry);
    let constellations = raw_cons
        .into_iter()
        .map(|(ck, n)| (by_key.get(&ck).cloned().unwrap_or(ck), n))
        .collect();
    let mut target_level = None;
    let mut target_resist = None;
    let mut energy_interval = None;
    let start_energy = entry_start_energy(entry, by_key);
    for line in entry.config.lines() {
        let t = line.trim();
        if t.starts_with("target ") && target_level.is_none() {
            for tok in t.split_whitespace() {
                let tok = tok.trim_end_matches(';');
                if let Some(v) = tok.strip_prefix("lvl=")
                    && let Ok(n) = v.parse::<u32>()
                {
                    target_level = Some(n);
                } else if let Some(v) = tok.strip_prefix("resist=")
                    && let Ok(r) = v.parse::<f64>()
                {
                    target_resist = Some((r * 100.0).round());
                }
            }
        } else if t.starts_with("energy every ") && energy_interval.is_none() {
            let mut interval = None;
            let mut amount = None;
            for tok in t.split_whitespace() {
                let tok = tok.trim_end_matches(';');
                if let Some(v) = tok.strip_prefix("interval=") {
                    interval = Some(v.replace(',', "–"));
                } else if let Some(v) = tok.strip_prefix("amount=") {
                    amount = Some(v.to_string());
                }
            }
            if let (Some(iv), Some(am)) = (interval, amount) {
                energy_interval = Some(format!("{iv}f · +{am}"));
            }
        }
    }
    KqmAssumptions {
        constellations,
        target_level,
        target_resist,
        energy_interval,
        start_energy,
    }
}

/// Re-reads the assumptions of each ranked team from its published configuration, so
/// a saved analysis written before a field existed (e.g. `start_energy`) gets it
/// without being run again. Teams whose entry is no longer known are left as saved.
pub fn refresh_assumptions(
    ranked: &mut [Ranked],
    entries: &[Entry],
    by_key: &BTreeMap<String, String>,
) {
    for r in ranked {
        if let Some(e) = entries.iter().find(|e| e.id == r.entry_id) {
            r.assumptions = entry_assumptions(e, by_key);
        }
    }
}

/// `start_energy=N` the author put in a `char` line's `+params=[...]`, per GOOD key.
/// Comments are ignored; a character without the parameter starts full.
fn entry_start_energy(entry: &Entry, by_key: &BTreeMap<String, String>) -> BTreeMap<String, u32> {
    let mut out = BTreeMap::new();
    for line in entry.config.lines() {
        let code = crate::kqm::strip_comment(line);
        let mut words = code.split_whitespace();
        let (Some(key), Some("char")) = (words.next(), words.next()) else {
            continue;
        };
        // gcsim's lexer ignores spaces, so `+params = [ start_energy = 0 ]` is the same
        // as the usual compact form.
        let Some(inner) = code.find("+params").and_then(|start| {
            code[start + "+params".len()..]
                .trim_start()
                .strip_prefix('=')?
                .trim_start()
                .strip_prefix('[')
        }) else {
            continue;
        };
        let inner = inner.split(']').next().unwrap_or("");
        for p in inner.split(',') {
            if let Some((name, v)) = p.split_once('=')
                && name.trim() == "start_energy"
                && let Ok(n) = v.trim().parse::<u32>()
            {
                out.insert(by_key.get(key).cloned().unwrap_or_else(|| key.to_string()), n);
            }
        }
    }
    out
}

/// Returns a copy of `acc` where every member of `team` is raised to level 90 /
/// ascension 6 / talents ≥ 9-9-9, and their equipped weapon is raised to level 90 /
/// ascension 6 (preserving owned constellations, refinements, and crowned 10s).
pub fn with_max_levels(acc: &Account, team: &[String]) -> Account {
    let mut a = acc.clone();
    for ch in &mut a.characters {
        if team.iter().any(|t| t == &ch.key) {
            ch.level = ch.level.max(90);
            ch.ascension = ch.ascension.max(6);
            ch.talents.auto = ch.talents.auto.max(9);
            ch.talents.skill = ch.talents.skill.max(9);
            ch.talents.burst = ch.talents.burst.max(9);
        }
    }
    for w in &mut a.weapons {
        if w.equipped_by
            .as_deref()
            .is_some_and(|h| team.iter().any(|t| t == h))
        {
            w.level = w.level.max(90);
            w.ascension = w.ascension.max(6);
        }
    }
    a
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
    /// gcsim key → weapon and sets gcsim equipped; empty in measurements kept by
    /// older versions (those are measured again where the names are needed).
    #[serde(default)]
    pub gear: BTreeMap<String, crate::result::Gear>,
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
            gear: BTreeMap::new(),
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
            gear: r.gear,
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
    /// Potential mode: every variant is simulated as published (its own gear), with
    /// the player's constellations only (see [`crate::potential`]), and also with
    /// the gear the player wears now; the better measurement is kept.
    pub potential: bool,
    /// With `potential`: fights per variant for the current gear. The same number as
    /// the Current ranking, so both reuse each other's measurements.
    pub own_iterations: u32,
    /// With `potential`: keep only the variants whose weapons the player owns, and
    /// simulate them with the player's weapons (level 90, own refinement).
    pub owned_weapons_only: bool,
}

/// Single target first, then 2, 3… targets; best DPS first within each.
fn sort_ranked(ranked: &mut [Ranked]) {
    ranked.sort_by(|x, y| x.targets.cmp(&y.targets).then(y.dps.total_cmp(&x.dps)));
}

/// Lifts a Potential ranking with a Current ranking of the same export: a team the
/// player already does better with is shown with that measurement. Needed because
/// Current may have been measured (with more fights) after Potential was computed.
/// When both measured the current gear, the number of fights decides, not which came
/// out higher: the two screens must not show two values for the same gear.
pub fn overlay_current(potential: &mut Analysis, current: &Analysis) {
    let same = |a: &Ranked, b: &Ranked| {
        let sorted = |r: &Ranked| {
            let mut t = r.team.clone();
            t.sort();
            t
        };
        a.targets == b.targets && sorted(a) == sorted(b)
    };
    for c in &current.ranked {
        let measure = OwnMeasure {
            dps: c.dps,
            sd: c.sd,
            iterations: c.iterations,
        };
        let mine = Ranked {
            own_gear: true,
            own: Some(measure),
            ..c.clone()
        };
        match potential.ranked.iter_mut().find(|r| same(r, c)) {
            Some(r) => {
                let better = |dps: f64, iterations: u64| c.iterations >= iterations || c.dps > dps;
                if r.own.is_none_or(|o| better(o.dps, o.iterations)) {
                    r.own = Some(measure);
                }
                if c.dps > r.dps || (r.own_gear && c.iterations >= r.iterations) {
                    *r = Ranked {
                        variants: r.variants,
                        ..mine
                    };
                }
            }
            // Fielded with the current gear, absent from Potential (weapons box).
            None => potential.ranked.push(mine),
        }
    }
    sort_ranked(&mut potential.ranked);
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
    let by_key = crate::owned_key_map(acc);
    // Potential: every variant Current would rank is also measured with the gear worn
    // now (not only the published variants kept above), so its best one cannot be
    // missed. Each goes under the group of the same composition.
    let own_jobs: Vec<(usize, &Entry)> = if opts.potential {
        let group_of: BTreeMap<Vec<String>, usize> = groups
            .iter()
            .enumerate()
            .map(|(g, es)| (composition(es[0], &by_key), g))
            .collect();
        candidates(entries, acc)
            .0
            .into_iter()
            .flatten()
            .filter(|e| absent_weapons(e, acc, &by_key).is_empty())
            .filter_map(|e| group_of.get(&composition(e, &by_key)).map(|g| (*g, e)))
            .collect()
    } else {
        Vec::new()
    };
    // Exact confirmation count: top `opts.confirm` for 1-target + `opts.confirm_multi` per
    // multi-target bucket actually present in `groups`.
    let mut target_buckets: BTreeMap<u32, usize> = BTreeMap::new();
    for es in &groups {
        if let Some(e) = es.first() {
            *target_buckets.entry(e.target_count.max(1)).or_default() += 1;
        }
    }
    let confirm_total: usize = target_buckets
        .iter()
        .map(|(&tg, &cnt)| cnt.min(if tg == 1 { opts.confirm } else { opts.confirm_multi }))
        .sum();
    let own_total = if own_jobs.is_empty() {
        0
    } else {
        own_jobs.len() + confirm_total
    };
    let total = (jobs.len() + confirm_total + own_total).max(1);
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let emit_progress = |d: usize| progress(d.min(total), total);
    let results: Mutex<Vec<Outcome>> = Mutex::new(Vec::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));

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
    // Runs (or reuses) one exact configuration; `usable` says whether a kept
    // measurement is good enough to reuse (measurements kept by older versions may
    // lack the gear names).
    let run_cfg = |cfg: &str, w: usize, usable: &dyn Fn(&Measured) -> bool| -> (String, VariantResult) {
        let key = config_key(cfg);
        let r = match opts.known.get(&key) {
            Some(m) if m.timed_out => Err(true),
            Some(m) if usable(m) => Ok((m.clone(), true)),
            _ => crate::run::run_cancellable(
                gcsim,
                cfg,
                &workdir.join(format!("w{w}")),
                std::time::Duration::from_secs(60),
                opts.cancel,
            )
            .map(|r| (Measured::from(r), false))
            .map_err(|e| matches!(e, crate::run::RunError::Timeout(_))),
        };
        (key, r)
    };
    // Measurements made on the way (the published variants of the weapons box) and
    // kept for the next analysis, though they are not ranked themselves.
    let side: Mutex<Vec<(String, Measured)>> = Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for w in 0..opts.workers.max(1) {
            let (jobs, next, done, results, stopped, config_for, by_key, emit_progress, run_cfg, side) = (
                &jobs,
                &next,
                &done,
                &results,
                &stopped,
                &config_for,
                &by_key,
                &emit_progress,
                &run_cfg,
                &side,
            );
            s.spawn(move || {
                while !stopped() {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(g, e)) = jobs.get(i) else { break };
                    if opts.potential {
                        // First sort: the published build as is, the player's
                        // constellations only. With the weapons box, the published
                        // variant is measured first (gcsim names its weapons), and
                        // kept variants are measured again with the player's weapons.
                        let first = crate::potential::published_config(e, acc, opts.iterations);
                        let usable = |m: &Measured| !opts.owned_weapons_only || !m.gear.is_empty();
                        let (key1, r1) = run_cfg(&first, w, &usable);
                        let outcome = if !opts.owned_weapons_only {
                            Some((key1, r1))
                        } else {
                            match r1 {
                                Ok((m1, _)) => {
                                    let own = crate::potential::keep_variant(true, &m1.gear, acc)
                                        .then(|| {
                                            crate::potential::with_owned_weapons(
                                                &first,
                                                &e.team,
                                                &m1.character_dps,
                                                &m1.gear,
                                                acc,
                                            )
                                        });
                                    side.lock().expect("side").push((key1, m1));
                                    own.map(|cfg| run_cfg(&cfg, w, &|_| true))
                                }
                                Err(t) => Some((key1, Err(t))),
                            }
                        };
                        if let Some((key, r)) = outcome {
                            results.lock().expect("results").push((g, e, Some(key), r));
                        }
                        emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
                        continue;
                    }
                    // KQM scripts that loop on `.mods.favonius-cd` / `.mods.sacrificial-cd`
                    // deadlock without that weapon: skipped unless the member wears it.
                    if !absent_weapons(e, acc, by_key).is_empty() {
                        results.lock().expect("results").push((g, e, None, Err(false)));
                        emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
                        continue;
                    }
                    let (key, r) = match config_for(acc, e, opts.iterations) {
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
                        .push((g, e, key, r));
                    emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
                }
            });
        }
    });
    // The current-gear fights (none outside Potential).
    let own_results: Mutex<Vec<Outcome>> = Mutex::new(Vec::new());
    let own_next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for w in 0..opts.workers.max(1) {
            let (own_jobs, own_next, own_results, done) = (&own_jobs, &own_next, &own_results, &done);
            let (stopped, config_for, emit_progress, run_cfg) =
                (&stopped, &config_for, &emit_progress, &run_cfg);
            s.spawn(move || {
                while !stopped() {
                    let i = own_next.fetch_add(1, Ordering::SeqCst);
                    let Some(&(g, e)) = own_jobs.get(i) else { break };
                    if let Some(cfg) = config_for(acc, e, opts.own_iterations) {
                        let (key, r) = run_cfg(&cfg, w, &|_| true);
                        own_results
                            .lock()
                            .expect("own results")
                            .push((g, e, Some(key), r));
                    }
                    emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
                }
            });
        }
    });
    if stopped() {
        return None;
    }
    let results = results.into_inner().expect("results");
    let count = |f: &dyn Fn(&VariantResult) -> bool| {
        results.iter().filter(|(_, _, _, r)| f(r)).count()
    };
    // A variant skipped for a missing weapon is listed with its reason (see below),
    // not counted again among the refused ones.
    let weapon_skipped = results
        .iter()
        .filter(|(_, e, key, r)| {
            key.is_none() && matches!(r, Err(false)) && !absent_weapons(e, acc, &by_key).is_empty()
        })
        .count();
    let failed = count(&|r| matches!(r, Err(false))) - weapon_skipped;
    let timed_out = count(&|r| matches!(r, Err(true)));
    let reused = count(&|r| matches!(r, Ok((_, true))));
    let mut measured = BTreeMap::new();
    for (k, m) in side.into_inner().expect("side") {
        measured.insert(k, m);
    }
    // g → (best entry, measured, variant count)
    type BestEntry<'a> = (&'a Entry, Measured, usize);
    let mut best: BTreeMap<usize, BestEntry> = BTreeMap::new();
    let mut rejected: Vec<(usize, Excluded)> = Vec::new();
    for (g, e, key, r) in results {
        let (Some(key), r) = (key, r) else {
            if let Some(x) = missing_weapon_exclusion(e, acc, &by_key) {
                rejected.push((g, x));
            }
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
        // Variants that deadlocked in a KQM script, or stalled on cooldown without the
        // constellations it relies on, are not ranked but kept to be reported.
        if let Some(x) = exclusion(e, acc, &by_key, &m) {
            rejected.push((g, x));
            continue;
        }
        let n = groups[g].len();
        match best.get(&g) {
            Some((_, b, _)) if b.dps.mean >= m.dps.mean => {}
            _ => {
                best.insert(g, (e, m, n));
            }
        }
    }

    // The current gear's best variant of each composition, chosen as Current does.
    let mut own_best: BTreeMap<usize, (&Entry, Measured)> = BTreeMap::new();
    for (g, e, key, r) in own_results.into_inner().expect("own results") {
        let Some(key) = key else { continue };
        let m = match r {
            Ok((m, _)) => m,
            Err(true) => {
                measured.insert(key, Measured::timeout());
                continue;
            }
            Err(false) => continue,
        };
        measured.insert(key, m.clone());
        if exclusion(e, acc, &by_key, &m).is_some() {
            continue;
        }
        if own_best.get(&g).is_none_or(|(_, b)| b.dps.mean < m.dps.mean) {
            own_best.insert(g, (e, m));
        }
    }

    // Confirmation: the best compositions replayed at many fights (one gcsim at a
    // time, each already uses every core); reused like any other measurement.
    let top_dps = |g: &usize| {
        let published = best.get(g).map(|b| b.1.dps.mean);
        let own = own_best.get(g).map(|b| b.1.dps.mean);
        published.into_iter().chain(own).fold(0.0, f64::max)
    };
    let targets_of = |g: &usize| {
        let e = best.get(g).map(|b| b.0).unwrap_or_else(|| own_best[g].0);
        e.target_count.max(1)
    };
    let mut order: Vec<usize> = best.keys().chain(own_best.keys()).copied().collect();
    order.sort_unstable();
    order.dedup();
    order.sort_by(|a, b| top_dps(b).total_cmp(&top_dps(a)));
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
    let confirm = |cfg: &str, measured: &mut BTreeMap<String, Measured>| -> Option<Measured> {
        let key = config_key(cfg);
        let m = match opts.known.get(&key) {
            Some(m) if !m.timed_out => Some(m.clone()),
            Some(_) => None,
            None => match crate::run::run_cancellable(
                gcsim,
                cfg,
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
        if let Some(m) = &m {
            measured.insert(key, m.clone());
        }
        m
    };
    for g in order {
        if stopped() {
            return None;
        }
        if let Some(e) = best.get(&g).map(|b| b.0) {
            let confirm_cfg = if opts.potential {
                let mut c = crate::potential::published_config(e, acc, opts.confirm_iterations);
                if opts.owned_weapons_only {
                    // Same weapon assignment as the ranking fights: by the damage of the
                    // published variant, which is kept under its own key.
                    let k1 = config_key(&crate::potential::published_config(e, acc, opts.iterations));
                    let m1 = measured.get(&k1).or_else(|| opts.known.get(&k1)).unwrap_or(&best[&g].1);
                    c = crate::potential::with_owned_weapons(&c, &e.team, &m1.character_dps, &m1.gear, acc);
                }
                Some(c)
            } else {
                config_for(acc, e, opts.confirm_iterations)
            };
            if let Some(m) = confirm_cfg.and_then(|cfg| confirm(&cfg, &mut measured))
                && let Some(b) = best.get_mut(&g)
            {
                b.1 = m;
            }
            emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
        }
        if let Some(e) = own_best.get(&g).map(|b| b.0) {
            if let Some(m) = config_for(acc, e, opts.confirm_iterations)
                .and_then(|cfg| confirm(&cfg, &mut measured))
                && let Some(b) = own_best.get_mut(&g)
            {
                b.1 = m;
            }
            emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
        }
    }
    // Keep the better of the two measurements for each composition.
    let own: BTreeMap<usize, OwnMeasure> = own_best
        .iter()
        .map(|(g, (_, m))| {
            let measure = OwnMeasure {
                dps: m.dps.mean,
                sd: m.dps.sd,
                iterations: m.iterations,
            };
            (*g, measure)
        })
        .collect();
    let mut own_wins: std::collections::BTreeSet<usize> = Default::default();
    for (g, (e, m)) in own_best {
        if best.get(&g).is_none_or(|b| b.1.dps.mean < m.dps.mean) {
            best.insert(g, (e, m, groups[g].len()));
            own_wins.insert(g);
        }
    }
    if stopped() {
        return None;
    }
    emit_progress(total);
    let excluded = excluded_compositions(rejected, |g| best.contains_key(&g));
    let good = |k: &String| by_key.get(k).cloned().unwrap_or_else(|| k.clone());
    let mut ranked: Vec<Ranked> = best
        .into_iter()
        .map(|(g, (e, m, n))| {
            Ranked {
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
                assumptions: entry_assumptions(e, &by_key),
                own_gear: own_wins.contains(&g),
                own: own.get(&g).copied(),
            }
        })
        .collect();
    sort_ranked(&mut ranked);
    Some((
        Analysis {
            ranked,
            failed,
            timed_out,
            simulated: total,
            reused,
            unequipped,
            excluded,
            seconds: started.elapsed().as_secs_f64(),
            owned_weapons_only: opts.potential && opts.owned_weapons_only,
        },
        measured,
    ))
}
