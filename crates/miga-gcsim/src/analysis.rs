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
    /// Members auto-equipped from inventory in potential mode (missing weapon or pieces).
    #[serde(default)]
    pub auto_equipped: Vec<String>,
    /// Whether an ER-stalled member was rescued with owned ER gear in potential mode.
    #[serde(default)]
    pub er_rescued: bool,
    /// Members who received an owned ER Sands (and optionally an ER weapon) during ER rescue.
    #[serde(default)]
    pub er_rescue_stalled: Vec<String>,
    /// True when the winning ER rescue also equipped an owned ER weapon (Favonius/Sacrificial…).
    #[serde(default)]
    pub er_rescue_fav: bool,
    /// Published config assumptions (constellations, target level/resist, energy particles).
    #[serde(default)]
    pub assumptions: KqmAssumptions,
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
    /// Whether potential mode simulated team members and weapons at lvl 90 / talents 9-9-9.
    #[serde(default)]
    pub max_levels: bool,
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
        // Group by canonical GOOD keys so `aether*` and `lumine*` variants of
        // the same Traveler team merge into one composition entry.
        let mut k: Vec<String> = e.team.iter().map(|ck| by_key[ck].clone()).collect();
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
        let mut k: Vec<String> = e.team.iter().map(|ck| by_key[ck].clone()).collect();
        k.sort();
        k.push(format!("targets={}", e.target_count.max(1)));
        groups.entry(k).or_default().push(e);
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

/// Returns true if a simulation clearly deadlocked inside a KQM script condition
/// (e.g. infinite `while` loop on an unequipped weapon proc): DPS collapsed below
/// 5% of the published DPS.
pub fn is_script_deadlock(entry: &Entry, m: &Measured) -> bool {
    entry.published_dps > 1_000.0 && m.dps.mean < entry.published_dps * DEADLOCK_PCT / 100.0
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
        && m.dps.mean < entry.published_dps * STALL_PCT / 100.0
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
    }
}

/// Published gear/stat hints parsed from a KQM gcsim config for one character.
#[derive(Debug, Default, Clone)]
pub struct KqmBuildHint {
    /// Lowercase gcsim weapon key (e.g. `"favoniuswarbow"`).
    pub weapon: Option<String>,
    /// Lowercase gcsim 4-piece artifact set key (e.g. `"viridescentvenerer"`).
    pub set4: Option<String>,
    pub em_focus: bool,
    pub hp_focus: bool,
    pub def_focus: bool,
    pub er_focus: bool,
}

/// Extracts quoted value after `prefix` (e.g. `weapon="ironsting"` → `"ironsting"`).
fn quoted_attr(line: &str, prefix: &str) -> Option<String> {
    let rest = line.split_once(prefix)?.1;
    let end = rest.find('"')?;
    Some(rest[..end].to_lowercase())
}

/// Parses each team member's published weapon, 4-piece set, and stat focus from a KQM config.
pub fn entry_build_hints(entry: &Entry) -> BTreeMap<String, KqmBuildHint> {
    let mut out: BTreeMap<String, KqmBuildHint> = BTreeMap::new();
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
        if second != "add" {
            continue;
        }
        let ck = aliases
            .get(first)
            .cloned()
            .or_else(|| entry.team.iter().find(|k| *k == first).cloned());
        let Some(ck) = ck else { continue };
        let hint = out.entry(ck).or_default();
        if let Some(wp) = quoted_attr(trimmed, "weapon=\"") {
            hint.weapon = Some(crate::kqm::canonical_weapon_key(&wp));
        } else if let Some(set) = quoted_attr(trimmed, "set=\"") {
            if trimmed.contains("count=4") || trimmed.contains("count=5") {
                hint.set4 = Some(crate::kqm::canonical_set_key(&set));
            }
        } else if trimmed.contains(" stats ") {
            let mut em = 0.0;
            let mut hp_p = 0.0;
            let mut def_p = 0.0;
            let mut er = 0.0;
            for tok in trimmed.split_whitespace() {
                let tok = tok.trim_end_matches(';');
                if let Some((k, v)) = tok.split_once('=')
                    && let Ok(n) = v.parse::<f64>()
                {
                    match k {
                        "em" => em += n,
                        "hp%" => hp_p += n,
                        "def%" => def_p += n,
                        "er" => er += n,
                        _ => {}
                    }
                }
            }
            if em >= 200.0 {
                hint.em_focus = true;
            }
            if hp_p >= 0.40 {
                hint.hp_focus = true;
            }
            if def_p >= 0.40 {
                hint.def_focus = true;
            }
            if er >= 0.35 {
                hint.er_focus = true;
            }
        }
    }
    out
}

/// Scores an artifact for auto-equip using the character's KQM build hint (main stat + substats).
fn score_artifact_for_hint(art: &miga_account::model::Artifact, hint: &KqmBuildHint) -> f64 {
    use miga_account::model::Slot;
    let main_bonus = match art.slot {
        Slot::Flower | Slot::Plume => 0.0,
        Slot::Sands => match art.main_stat.good_key() {
            "eleMas" if hint.em_focus => 80.0,
            "hp_" if hint.hp_focus => 55.0,
            "def_" if hint.def_focus => 55.0,
            "enerRech_" if hint.er_focus => 50.0,
            "atk_" if !hint.em_focus && !hint.hp_focus && !hint.def_focus => 40.0,
            _ => 0.0,
        },
        Slot::Goblet => match art.main_stat.good_key() {
            "eleMas" if hint.em_focus => 80.0,
            "hp_" if hint.hp_focus => 50.0,
            "def_" if hint.def_focus => 50.0,
            k if k.ends_with("_dmg_") && !hint.em_focus => 45.0,
            _ => 0.0,
        },
        Slot::Circlet => match art.main_stat.good_key() {
            "eleMas" if hint.em_focus => 80.0,
            "critRate_" | "critDMG_" if !hint.em_focus => 50.0,
            "hp_" if hint.hp_focus => 40.0,
            "def_" if hint.def_focus => 40.0,
            "heal_" if hint.hp_focus => 30.0,
            _ => 0.0,
        },
    };
    let sub_score: f64 = art
        .substats
        .iter()
        .map(|s| match s.key.good_key() {
            "critRate_" => s.value * if hint.em_focus { 0.8 } else { 2.0 },
            "critDMG_" => s.value * if hint.em_focus { 0.4 } else { 1.0 },
            "enerRech_" => s.value * if hint.er_focus { 1.2 } else { 0.5 },
            "eleMas" => s.value * if hint.em_focus { 0.5 } else { 0.1 },
            "hp_" if hint.hp_focus => s.value * 1.2,
            "def_" if hint.def_focus => s.value * 1.2,
            "atk_" if !hint.hp_focus && !hint.def_focus => s.value * 0.6,
            _ => 0.0,
        })
        .sum();
    (art.level as f64) * 10.0 + main_bonus + sub_score
}

/// Equips concrete owned gear from inventory onto any member of `team` missing a
/// weapon or artifact slots — or holding placeholder gear (< lvl 70 weapon other than
/// TTDS, or < 4 leveled 5★ artifacts) — guided by KQM build hints. When
/// `ignore_weapon_level` is true (e.g. `max_levels` mode), candidate weapons are ranked
/// by relevance/rarity/refinement rather than current level.
pub fn auto_equip_for_entry_opts(
    gd: &GameData,
    acc: &Account,
    team: &[String],
    entry: Option<&Entry>,
    ignore_weapon_level: bool,
) -> (Account, Vec<String>) {
    use miga_account::model::Slot;
    let mut a = acc.clone();
    let mut touched = Vec::new();
    let k = crate::keys();
    let hints = entry.map(entry_build_hints).unwrap_or_default();

    for c in team {
        let mut changed = false;
        let hint = crate::char_keys(c)
            .into_iter()
            .find_map(|gk| hints.get(&gk).cloned())
            .unwrap_or_default();
        // Treat missing weapon OR unleveled placeholder weapon (< 70, except TTDS or exact KQM match)
        // as eligible for replacement from inventory.
        let need_weapon = match a.weapon_of(c) {
            None => true,
            Some((_, w)) => {
                w.level < 70
                    && w.key != "ThrillingTalesOfDragonSlayers"
                    && hint.weapon.as_deref() != Some(w.key.to_lowercase().as_str())
            }
        };
        if need_weapon
            && let Some(kind) = gd.character(c).map(|d| d.weapon_type)
        {
            let want_fav_or_sac = hint
                .weapon
                .as_deref()
                .is_some_and(|w| w.contains("favonius") || w.contains("sacrificial"));
            let best_wp = a
                .weapons
                .iter()
                .enumerate()
                .filter(|(_, w)| {
                    gd.weapon(&w.key).is_some_and(|d| d.weapon_type == kind)
                        && k.weapons.contains(&w.key.to_lowercase())
                        && w.equipped_by
                            .as_deref()
                            .is_none_or(|h| h == c || !team.iter().any(|t| t == h))
                })
                .max_by_key(|(_, w)| {
                    let wl = w.key.to_lowercase();
                    let exact = hint.weapon.as_deref() == Some(wl.as_str());
                    let er_match =
                        want_fav_or_sac && (wl.contains("favonius") || wl.contains("sacrificial"));
                    let rar = u32::from(gd.weapon(&w.key).map(|d| d.rarity).unwrap_or(0));
                    if ignore_weapon_level {
                        (
                            exact,
                            er_match,
                            rar,
                            w.refinement,
                            w.level,
                            w.equipped_by.is_none(),
                        )
                    } else {
                        (
                            exact,
                            er_match,
                            w.level,
                            rar,
                            w.refinement,
                            w.equipped_by.is_none(),
                        )
                    }
                })
                .map(|(i, _)| i);
            if let Some(wi) = best_wp {
                let already = a.weapon_of(c).map(|(i, _)| i);
                if already != Some(wi) {
                    if let Some(old) = already {
                        a.weapons[old].equipped_by = None;
                    }
                    a.weapons[wi].equipped_by = Some(c.clone());
                    changed = true;
                }
            }
        }

        // Treat unleveled (< +16) or sub-5★ artifacts as placeholder gear so potential mode
        // replaces them with leveled 5★ pieces (and can assemble a 4pc KQM set).
        for art in &mut a.artifacts {
            if art.equipped_by.as_deref() == Some(c.as_str())
                && (art.rarity < 5 || art.level < 16)
            {
                art.equipped_by = None;
            }
        }

        let missing_slots: Vec<Slot> = Slot::ALL
            .into_iter()
            .filter(|slot| !a.artifacts_of(c).any(|(_, art)| art.slot == *slot))
            .collect();
        if missing_slots.is_empty() {
            if changed {
                touched.push(c.clone());
            }
            continue;
        }

        // When equipping a full (or 4+ slot) character and the KQM config specifies a 4pc set,
        // assemble a real 4-piece set + best off-piece from inventory if 4+ slots are covered.
        let mut equipped_set4 = false;
        if missing_slots.len() >= 4
            && let Some(target_set) = hint.set4.as_deref()
            && k.sets.contains(target_set)
        {
            let mut best_in_set: BTreeMap<Slot, (usize, f64)> = BTreeMap::new();
            let mut best_any: BTreeMap<Slot, (usize, f64)> = BTreeMap::new();
            for &slot in &missing_slots {
                for (i, art) in a.artifacts.iter().enumerate() {
                    if art.slot != slot
                        || art.rarity != 5
                        || !k.sets.contains(&art.set_key.to_lowercase())
                        || art
                            .equipped_by
                            .as_deref()
                            .is_some_and(|h| team.iter().any(|t| t == h))
                    {
                        continue;
                    }
                    let sc = score_artifact_for_hint(art, &hint);
                    if best_any.get(&slot).is_none_or(|&(_, b)| sc > b) {
                        best_any.insert(slot, (i, sc));
                    }
                    if art.set_key.to_lowercase() == target_set
                        && best_in_set.get(&slot).is_none_or(|&(_, b)| sc > b)
                    {
                        best_in_set.insert(slot, (i, sc));
                    }
                }
            }
            if best_in_set.len() >= 4 {
                // Choose which slot (if 5 are covered) gets the off-piece for max total score.
                let off_slot = if best_in_set.len() == 5 && missing_slots.len() == 5 {
                    missing_slots
                        .iter()
                        .copied()
                        .max_by(|s1, s2| {
                            let gain = |s: Slot| {
                                best_any.get(&s).map(|x| x.1).unwrap_or(0.0)
                                    - best_in_set.get(&s).map(|x| x.1).unwrap_or(0.0)
                            };
                            gain(*s1).total_cmp(&gain(*s2))
                        })
                } else {
                    missing_slots
                        .iter()
                        .copied()
                        .find(|s| !best_in_set.contains_key(s))
                };
                for &slot in &missing_slots {
                    let pick = if Some(slot) == off_slot {
                        best_any.get(&slot).or_else(|| best_in_set.get(&slot))
                    } else {
                        best_in_set.get(&slot).or_else(|| best_any.get(&slot))
                    };
                    if let Some(&(ai, _)) = pick {
                        a.artifacts[ai].equipped_by = Some(c.clone());
                        changed = true;
                    }
                }
                equipped_set4 = true;
            }
        }

        if !equipped_set4 {
            for slot in missing_slots {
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
                        score_artifact_for_hint(x, &hint)
                            .total_cmp(&score_artifact_for_hint(y, &hint))
                    })
                    .map(|(i, _)| i);
                if let Some(ai) = best_art {
                    a.artifacts[ai].equipped_by = Some(c.clone());
                    changed = true;
                }
            }
        }
        if changed {
            touched.push(c.clone());
        }
    }
    (a, touched)
}

/// Equips concrete owned gear from inventory onto any member of `team` missing a
/// weapon or artifact slots, guided by KQM build hints.
pub fn auto_equip_for_entry(
    gd: &GameData,
    acc: &Account,
    team: &[String],
    entry: Option<&Entry>,
) -> (Account, Vec<String>) {
    auto_equip_for_entry_opts(gd, acc, team, entry, false)
}

/// Equips concrete owned gear from inventory onto any member of `team` missing a
/// weapon or artifact slots (never stealing from a teammate).
pub fn auto_equip_team(gd: &GameData, acc: &Account, team: &[String]) -> (Account, Vec<String>) {
    auto_equip_for_entry_opts(gd, acc, team, None, false)
}

/// Prepares the concrete account used to simulate or optimize `entry` under the
/// selected mode (`potential`, `max_levels`), including KQM-guided auto-equip,
/// script-required Favonius/Sacrificial weapons, and optional lvl 90 / 9-9-9 scaling.
pub fn prepare_entry_account(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    potential: bool,
    max_levels: bool,
) -> Account {
    if !potential {
        return acc.clone();
    }
    let by_key = crate::owned_key_map(acc);
    let mine: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| by_key.get(k).cloned())
        .collect();
    let (mut a, _) = auto_equip_for_entry_opts(gd, acc, &mine, Some(entry), max_levels);
    let k = crate::keys();
    for (c, needle) in script_required_weapons(entry, &by_key) {
        let has_it = a
            .weapon_of(&c)
            .is_some_and(|(_, w)| w.key.to_lowercase().contains(needle));
        if has_it {
            continue;
        }
        let Some(kind) = gd.character(&c).map(|d| d.weapon_type) else {
            continue;
        };
        if let Some(wi) = a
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
            .map(|(idx, _)| idx)
        {
            a = crate::optimize::with_weapon(&a, &c, wi);
        }
    }
    if max_levels {
        a = with_max_levels(&a, &mine);
    }
    a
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
        let cur_sands_set = sands_acc
            .artifacts_of(c)
            .find(|(_, a)| a.slot == Slot::Sands)
            .map(|(_, a)| a.set_key.clone());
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
            .max_by_key(|(_, art)| {
                let on_set = cur_sands_set.as_deref() == Some(art.set_key.as_str());
                (on_set, art.level)
            })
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
        let er_wp = fav_acc
            .weapons
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                let wl = w.key.to_lowercase();
                let is_er_wp = wl.contains("favonius")
                    || wl.contains("sacrificial")
                    || wl.contains("thecatch")
                    || wl.contains("fleuve")
                    || wl.contains("festering")
                    || wl.contains("skywardblade")
                    || wl.contains("skywardspine");
                gd.weapon(&w.key).is_some_and(|d| d.weapon_type == kind)
                    && is_er_wp
                    && k.weapons.contains(&wl)
                    && w.equipped_by
                        .as_deref()
                        .is_none_or(|h| h != c && !team.iter().any(|t| t == h))
            })
            .max_by_key(|(_, w)| {
                let is_fav = w.key.to_lowercase().contains("favonius");
                (is_fav, w.refinement, w.level)
            })
            .map(|(i, _)| i);
        if let Some(wi) = er_wp {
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

/// Re-applies the winning ER-rescue swap (ER sands, and optionally ER weapon) onto `acc`
/// so `Config gcsim`, `gcsim -s` viewer, and precise runs match the ranked potential build.
pub fn apply_er_rescue(
    gd: &GameData,
    acc: &Account,
    team: &[String],
    stalled: &[String],
    with_fav: bool,
    max_levels: bool,
) -> Account {
    if stalled.is_empty() {
        return acc.clone();
    }
    let variants = er_rescue_variants(gd, acc, team, stalled);
    let picked = if with_fav && variants.len() > 1 {
        variants.into_iter().nth(1)
    } else {
        variants.into_iter().next()
    };
    let mut a = picked.unwrap_or_else(|| acc.clone());
    if max_levels {
        a = with_max_levels(&a, team);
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
    /// When true, unequipped members are auto-equipped with concrete owned gear from
    /// inventory and ER-stalled teams get a concrete ER-sands / Favonius rescue pass.
    pub potential: bool,
    /// When true (with `potential`), team members and their equipped weapons are
    /// simulated at level 90 / ascension 6 / talents ≥ 9-9-9 (owned cons/refinements kept).
    pub max_levels: bool,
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
    let total = (jobs.len() + confirm_total).max(1);
    let next = AtomicUsize::new(0);
    let done = AtomicUsize::new(0);
    let emit_progress = |d: usize| progress(d.min(total), total);
    let results: Mutex<Vec<Outcome>> = Mutex::new(Vec::new());
    let by_key = crate::owned_key_map(acc);
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));

    // In potential mode, precompute one concrete auto-equipped account per composition,
    // guided by the top KQM variant's weapon/set/stat hints (and optionally lvl 90 / 9-9-9).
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
                let (mut a, touched) =
                    auto_equip_for_entry_opts(gd, acc, &mine, Some(e), opts.max_levels);
                if opts.max_levels {
                    a = with_max_levels(&a, &mine);
                }
                Some((a, touched))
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
            let (jobs, next, done, results, stopped, config_for, group_accounts, by_key, emit_progress) = (
                &jobs,
                &next,
                &done,
                &results,
                &stopped,
                &config_for,
                &group_accounts,
                &by_key,
                &emit_progress,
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
                            emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
                            continue;
                        }
                        if opts.max_levels {
                            a = with_max_levels(&a, &mine);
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
        results.iter().filter(|(_, _, _, _, r)| f(r)).count()
    };
    let failed = count(&|r| matches!(r, Err(false)));
    let timed_out = count(&|r| matches!(r, Err(true)));
    let reused = count(&|r| matches!(r, Ok((_, true))));
    let mut measured = BTreeMap::new();
    // g → (best entry, measured, variant count, optional rescued/override account, er_rescue_info)
    type ErRescueInfo = Option<(Vec<String>, bool)>;
    type BestEntry<'a> = (&'a Entry, Measured, usize, Option<Account>, ErRescueInfo);
    let mut best: BTreeMap<usize, BestEntry> = BTreeMap::new();
    let mut rejected: Vec<(usize, Excluded)> = Vec::new();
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
        // Variants that deadlocked in a KQM script, or stalled on cooldown without the
        // constellations it relies on, are not ranked but kept to be reported.
        if let Some(x) = exclusion(e, acc, &by_key, &m) {
            rejected.push((g, x));
            continue;
        }
        let n = groups[g].len();
        match best.get(&g) {
            Some((_, b, _, _, _)) if b.dps.mean >= m.dps.mean => {}
            _ => {
                best.insert(g, (e, m, n, owned_override, None));
            }
        }
    }

    // Potential mode: quick concrete ER-rescue pass for compositions stalling on energy.
    if opts.potential {
        let mut rescue_jobs: Vec<(usize, &Entry, Account, Vec<String>, bool)> = Vec::new();
        for (&g, (e, m, _, override_acc, _)) in &best {
            let stalled: Vec<String> = m
                .waits
                .iter()
                .filter(|(_, w)| w.get("insufficient_energy").copied().unwrap_or(0.0) >= 3.0)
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
            for (vi, mut rescued) in er_rescue_variants(gd, base_acc, &mine, &stalled)
                .into_iter()
                .enumerate()
            {
                if opts.max_levels {
                    rescued = with_max_levels(&rescued, &mine);
                }
                rescue_jobs.push((g, *e, rescued, stalled.clone(), vi > 0));
            }
        }
        if !rescue_jobs.is_empty() {
            let r_next = AtomicUsize::new(0);
            type RescueOut = (usize, Account, String, Measured, Vec<String>, bool);
            let r_out: Mutex<Vec<RescueOut>> = Mutex::new(Vec::new());
            std::thread::scope(|s| {
                for w in 0..opts.workers.max(1) {
                    let (rescue_jobs, r_next, r_out, stopped, config_for) =
                        (&rescue_jobs, &r_next, &r_out, &stopped, &config_for);
                    s.spawn(move || {
                        while !stopped() {
                            let i = r_next.fetch_add(1, Ordering::SeqCst);
                            let Some((g, e, r_acc, stalled, with_fav)) = rescue_jobs.get(i) else {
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
                                r_out.lock().expect("rescue").push((
                                    *g,
                                    r_acc.clone(),
                                    key,
                                    m,
                                    stalled.clone(),
                                    *with_fav,
                                ));
                            }
                        }
                    });
                }
            });
            if stopped() {
                return None;
            }
            for (g, r_acc, key, m, stalled, with_fav) in r_out.into_inner().expect("rescue") {
                measured.insert(key, m.clone());
                if let Some(b) = best.get_mut(&g)
                    && m.dps.mean > b.1.dps.mean
                {
                    b.1 = m;
                    b.3 = Some(r_acc);
                    b.4 = Some((stalled, with_fav));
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
        emit_progress(done.fetch_add(1, Ordering::SeqCst) + 1);
    }
    if stopped() {
        return None;
    }
    emit_progress(total);
    let excluded = excluded_compositions(rejected, |g| best.contains_key(&g));
    let good = |k: &String| by_key.get(k).cloned().unwrap_or_else(|| k.clone());
    let mut ranked: Vec<Ranked> = best
        .into_iter()
        .map(|(g, (e, m, n, _, er_info))| {
            let er_rescued = er_info.is_some();
            let (er_rescue_stalled, er_rescue_fav) = er_info.unwrap_or_default();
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
                auto_equipped: group_accounts[g]
                    .as_ref()
                    .map(|(_, who)| who.clone())
                    .unwrap_or_default(),
                er_rescued,
                er_rescue_stalled,
                er_rescue_fav,
                assumptions: entry_assumptions(e, &by_key),
            }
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
            excluded,
            seconds: started.elapsed().as_secs_f64(),
            max_levels: opts.potential && opts.max_levels,
        },
        measured,
    ))
}
