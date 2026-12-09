//! Coupled global build optimizer: measures exact per-stat DPS weights and the
//! rotation's energy-recharge threshold via gcsim, solves globally over owned
//! weapons × sets (4pc, 2+2, rainbow) × 5★ artifacts in pure Rust (< 5 ms), and
//! confirms the best concrete builds with gcsim.
//!
//! Every DPS figure returned is a real gcsim measurement of a concrete owned build.

use super::{
    Options, SetPiece, Why, artifact_candidates, fight_config, measure, sets_covering,
    with_set_bonuses,
};
use crate::analysis::script_required_weapons;
use crate::kqm::strip_comment;
use crate::analysis::Measured;
use crate::kqm::Entry;
use crate::{char_key_in_team, char_keys, keys, owned_key_map};
use miga_account::Account;
use miga_account::model::{Artifact, Slot};
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Top confirmed builds kept per member.
pub const CONFIRM_BUILDS: usize = 3;
/// Top candidate weapons carried into the coupled weapon × set × artifact stage.
const TOP_WEAPONS: usize = 3;
/// Top 4-piece sets and 2+2 pairs carried into the coupled stage.
const TOP_4PC: usize = 6;
const TOP_2P2: usize = 4;
/// Maximum Pareto-optimal pieces retained per slot in 3D `(non_cr, cr, er)` search.
const MAX_BUCKET_3D: usize = 24;
/// 4-piece sets whose conditional in-combat CRIT Rate bonus can cause existing
/// artifacts to overcap during initial screening unless re-optimized with a CR cap.
const CR_BONUS_4PC: &[(&str, f64)] = &[
    ("MarechausseeHunter", 36.0),
    ("ObsidianCodex", 40.0),
    ("BlizzardStrayer", 20.0),
];
/// Energy wait (seconds per fight) above which a character is considered ER-starved.
const ER_WAIT_THRESHOLD: f64 = 0.5;

/// Marginal team DPS per unit of each GOOD stat key (fractions for `%` stats, raw for flat/EM).
pub type StatWeights = BTreeMap<String, f64>;

/// Target set bonus configuration for the fast artifact solver.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SetTarget {
    FourPiece(String),
    TwoPlusTwo(String, String),
    Rainbow,
}

/// One complete concrete build (weapon + 5 artifacts) measured by gcsim.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolvedBuild {
    /// Index in the export's weapon list.
    pub weapon: usize,
    pub weapon_key: String,
    pub refinement: u32,
    pub weapon_level: u32,
    /// True when the solver simulated this weapon raised to level 90 (owned level < 90).
    #[serde(default)]
    pub weapon_simulated_at90: bool,
    pub weapon_current: bool,
    pub weapon_held_by: Option<String>,
    /// Active set bonuses of the 5 pieces (1 for 4pc, 2 for 2+2, 0 for rainbow).
    pub sets: Vec<String>,
    /// All 5 equipped artifacts, in `Slot::ALL` order.
    pub pieces: Vec<SetPiece>,
    /// Team DPS with this build, and with the build as exported, at the same fights.
    pub dps: f64,
    pub sd: f64,
    pub base_dps: f64,
    pub base_sd: f64,
    pub iterations: u64,
    #[serde(default)]
    pub before: Option<Why>,
    #[serde(default)]
    pub after: Option<Why>,
}

/// Coupled build optimization result for one team member.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberSolved {
    pub character: String,
    /// ER % target measured for this rotation (percentage points, e.g. 165.0).
    pub er_target: f64,
    /// Character's current ER % in gcsim (percentage points).
    pub base_er: f64,
    /// Seconds waited for energy per fight in the current build.
    pub base_energy_wait: f64,
    /// Optional manual ER % floor requested by the player for this character.
    #[serde(default)]
    pub er_floor_applied: Option<f64>,
    /// Best concrete builds measured, highest DPS first.
    pub builds: Vec<SolvedBuild>,
}

/// Combined conflict-free 4-character result when all winning builds are applied together.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CombinedTeam {
    pub base_dps: f64,
    pub base_sd: f64,
    pub dps: f64,
    pub sd: f64,
    pub iterations: u64,
    /// Members whose build was upgraded in the combined loadout (GOOD keys).
    pub changed: Vec<String>,
}

/// Coupled build optimization result for a whole team (applied jointly, zero conflicts).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SolverAdvice {
    pub measured: usize,
    pub members: Vec<MemberSolved>,
    /// All winning member builds applied together, measured at confirmation fights.
    #[serde(default)]
    pub combined: Option<CombinedTeam>,
    /// Set (and `members` empty) when the team cannot be optimised from what the
    /// player owns; nothing is guessed in its place.
    #[serde(default)]
    pub not_optimizable: Option<NotOptimizable>,
}

/// Why a team cannot be optimised from the owned weapons and artifacts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum NotOptimizable {
    /// The rotation waits on a Favonius / Sacrificial cooldown (`needle`) and the
    /// player owns no such weapon the member can wield.
    NoRequiredWeapon { character: String, needle: String },
    /// No free 5★ piece is left for one of the member's slots.
    NotEnoughArtifacts { character: String },
    /// gcsim could not simulate any owned build of the member (for example no
    /// owned weapon of its type is left).
    NoBuild { character: String },
}

/// Whether a member's best confirmed build is applied to the team. From the player's
/// own gear (`from_published` false) only a clear win is (gain above its 95 % margin
/// `margin`), or one an energy floor demands. From the published build there is no
/// owned gear to compare with and the team must wear owned gear: always.
pub fn applies_best_build(from_published: bool, floor_unmet: bool, gain: f64, margin: f64) -> bool {
    from_published || floor_unmet || gain > margin
}

/// Joint conflict-free optimization of two Spiral Abyss teams (8 characters, zero
/// shared weapons or artifacts across both halves).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbyssPairAdvice {
    pub measured: usize,
    pub entry_a: String,
    pub entry_b: String,
    pub team_a: SolverAdvice,
    pub team_b: SolverAdvice,
    pub base_min_dps: f64,
    pub new_min_dps: f64,
    pub base_total_dps: f64,
    pub new_total_dps: f64,
}

// --- Starting from the published build ---------------------------------------------

/// Sum of the `stat=` values on the `add stats` lines of `alias` in a published
/// configuration. `er` and `cr` are fractions there and come back in percentage
/// points; any other stat is returned as written.
pub fn published_art_stat(config: &str, alias: &str, stat: &str) -> f64 {
    let mut sum = 0.0;
    for line in config.lines() {
        let mut w = strip_comment(line).split_whitespace();
        if w.next() != Some(alias) || w.next() != Some("add") {
            continue;
        }
        if !w.next().is_some_and(|t| t.starts_with("stats")) {
            continue;
        }
        // Tokens may be glued to the `stats` word (`stats=...`) or follow it.
        for tok in strip_comment(line).split_whitespace().skip(3) {
            let tok = tok.trim_end_matches(';');
            if let Some((k, v)) = tok.split_once('=')
                && k == stat
                && let Ok(x) = v.parse::<f64>()
            {
                sum += x;
            }
        }
    }
    if matches!(stat, "er" | "cr") {
        sum * 100.0
    } else {
        sum
    }
}

/// Where a member stands while a team is being optimised from its published build.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MemberState {
    /// Still wears the published weapon and artifacts.
    Published,
    /// Published artifacts, an owned weapon (index into the export).
    PublishedWithWeapon(usize),
    /// Wears owned gear, rendered from the export.
    Own,
}

/// The team being optimised: the export (with the gear of members not yet built
/// freed, so every owned piece is available) and what each member wears in the
/// simulated configuration. Without a published start (`published` false) the
/// configuration is rendered from the export alone, as before.
#[derive(Debug, Clone)]
pub struct Draft {
    acc: Account,
    published: bool,
    lvl90: bool,
    states: BTreeMap<String, MemberState>,
}

impl Draft {
    /// A team that starts from the published build: `team` (GOOD keys) wear the
    /// published gear until a member is built, so their owned gear is freed.
    /// `lvl90`: owned weapons are simulated at level 90.
    pub fn published(mut acc: Account, team: &[String], lvl90: bool) -> Draft {
        for w in acc.weapons.iter_mut() {
            if w.equipped_by.as_ref().is_some_and(|h| team.contains(h)) {
                w.equipped_by = None;
            }
        }
        for x in acc.artifacts.iter_mut() {
            if x.equipped_by.as_ref().is_some_and(|h| team.contains(h)) {
                x.equipped_by = None;
            }
        }
        let states = team
            .iter()
            .map(|c| (c.clone(), MemberState::Published))
            .collect();
        Draft {
            acc,
            published: true,
            lvl90,
            states,
        }
    }

    /// A team rendered from the export alone (the gear each member wears now).
    pub fn own(acc: Account, lvl90: bool) -> Draft {
        Draft {
            acc,
            published: false,
            lvl90,
            states: BTreeMap::new(),
        }
    }

    /// The export as this draft left it.
    pub fn acc(&self) -> &Account {
        &self.acc
    }

    fn is_published(&self, member: &str) -> bool {
        self.published && self.states.get(member) == Some(&MemberState::Published)
    }

    /// Weapon copy `wi` on `member`; the rest of the member's build stays as it is.
    pub fn with_weapon(&self, member: &str, wi: usize) -> Draft {
        let mut d = self.clone();
        d.acc = maybe_weapon_90(super::with_weapon(&self.acc, member, wi), wi, self.lvl90);
        if d.published && d.states.get(member) != Some(&MemberState::Own) {
            d.states
                .insert(member.to_string(), MemberState::PublishedWithWeapon(wi));
        }
        d
    }

    /// Weapon `wi` and the five artifacts `pieces` on `member`.
    pub fn with_build(&self, member: &str, wi: usize, pieces: &[usize; 5]) -> Draft {
        let mut d = self.clone();
        d.acc = maybe_weapon_90(
            with_full_build(&self.acc, member, wi, pieces),
            wi,
            self.lvl90,
        );
        if d.published {
            d.states.insert(member.to_string(), MemberState::Own);
        }
        d
    }

    /// The configuration of `entry` for this draft with `iterations` fights; `None`
    /// when a member cannot be rendered.
    pub fn config(&self, gd: &GameData, entry: &Entry, iterations: u32) -> Option<String> {
        if !self.published {
            return fight_config(gd, &self.acc, entry, iterations).ok();
        }
        let mut cfg = crate::potential::published_config(entry, &self.acc, iterations);
        let own: Vec<String> = self
            .states
            .iter()
            .filter(|(_, s)| **s == MemberState::Own)
            .map(|(c, _)| c.clone())
            .collect();
        if !own.is_empty() {
            cfg = crate::with_builds_in(gd, &self.acc, &cfg, &entry.team, &own).ok()?;
        }
        for (member, state) in &self.states {
            if let MemberState::PublishedWithWeapon(wi) = state {
                let w = self.acc.weapons.get(*wi)?;
                cfg = crate::kqm::with_member_weapon(
                    &cfg,
                    &entry.team,
                    &char_key_in_team(member, &entry.team),
                    Some(&w.key.to_lowercase()),
                    w.refinement,
                );
            }
        }
        Some(cfg)
    }
}

/// Owned weapon copies worth trying on `character`. When the rotation waits on a
/// weapon cooldown, only weapons whose key contains one of `needles` qualify; with
/// none owned, the member cannot be optimised (no weapon is picked in its place).
pub fn weapon_pool(
    gd: &GameData,
    acc: &Account,
    character: &str,
    team: &[String],
    needles: &[&'static str],
) -> Result<Vec<usize>, NotOptimizable> {
    let k = keys();
    let mut pool: Vec<usize> = super::candidates(gd, acc, character, team)
        .into_iter()
        .filter(|&wi| k.weapons.contains(&acc.weapons[wi].key.to_lowercase()))
        .collect();
    if let Some(first) = needles.first() {
        pool.retain(|&wi| {
            let key = acc.weapons[wi].key.to_lowercase();
            needles.iter().any(|n| key.contains(n))
        });
        if pool.is_empty() {
            return Err(NotOptimizable::NoRequiredWeapon {
                character: character.to_string(),
                needle: (*first).to_string(),
            });
        }
    }
    Ok(pool)
}

/// `NotEnoughArtifacts` when some slot has no 5★ piece `character` could wear (not
/// held by a teammate), else `None`.
pub fn artifact_shortage(acc: &Account, character: &str, team: &[String]) -> Option<NotOptimizable> {
    let free = |x: &Artifact| match x.equipped_by.as_deref() {
        Some(h) => h == character || !team.iter().any(|t| t == h),
        None => true,
    };
    let missing = [Slot::Flower, Slot::Plume, Slot::Sands, Slot::Goblet, Slot::Circlet]
        .into_iter()
        .any(|slot| {
            !acc.artifacts
                .iter()
                .any(|x| x.slot == slot && x.rarity == 5 && free(x))
        });
    missing.then(|| NotOptimizable::NotEnoughArtifacts {
        character: character.to_string(),
    })
}

// --- Pure Rust helpers & fast exact artifact solver --------------------------------

/// Resolves the alias used for `gcsim_key` in a gcsim configuration (e.g. `kazuha`
/// for `kaedeharakazuha`), falling back to `gcsim_key`.
pub fn alias_in_config(config: &str, team: &[String], gcsim_key: &str) -> String {
    let mut i = 0usize;
    for line in config.lines() {
        let code = crate::kqm::strip_comment(line);
        let mut w = code.split_whitespace();
        if let (Some(alias), Some("char")) = (w.next(), w.next()) {
            if team.get(i).is_some_and(|k| k == gcsim_key) {
                return alias.to_string();
            }
            i += 1;
        }
    }
    gcsim_key.to_string()
}

/// Appends an extra `add stats` line for `alias` right after its `char` line.
pub fn with_extra_stats(config: &str, alias: &str, stat: &str, delta: f64) -> String {
    let char_prefix = format!("{alias} char ");
    let mut out = String::with_capacity(config.len() + 64);
    let mut inserted = false;
    for line in config.lines() {
        out.push_str(line);
        out.push('\n');
        if !inserted && line.trim_start().starts_with(&char_prefix) {
            out.push_str(&format!("{alias} add stats {stat}={delta:.6};\n"));
            inserted = true;
        }
    }
    out
}

/// Applies a complete build (weapon + 5 artifacts) onto `character`, freeing any
/// previous weapon/artifacts of `character` and taking the chosen ones from their
/// previous non-teammate holders.
pub fn with_full_build(
    acc: &Account,
    character: &str,
    weapon: usize,
    artifacts: &[usize; 5],
) -> Account {
    let mut a = acc.clone();
    for w in a.weapons.iter_mut() {
        if w.equipped_by.as_deref() == Some(character) {
            w.equipped_by = None;
        }
    }
    a.weapons[weapon].equipped_by = Some(character.to_string());
    for x in a.artifacts.iter_mut() {
        if x.equipped_by.as_deref() == Some(character) {
            x.equipped_by = None;
        }
    }
    for &ai in artifacts {
        a.artifacts[ai].equipped_by = Some(character.to_string());
    }
    a
}

/// Returns `(non_cr_score, cr_fraction, er_fraction)` of artifact `a` under `weights`.
fn score_artifact_parts(gd: &GameData, a: &Artifact, weights: &StatWeights) -> (f64, f64, f64) {
    let mut non_cr = 0.0;
    let mut cr = 0.0;
    let mut er = 0.0;
    let main = a.main_stat.good_key();
    if let Some(v) = gd
        .artifact_main
        .get(&a.rarity.to_string())
        .and_then(|m| m.get(main))
        .and_then(|vals| vals.get(a.level as usize))
    {
        // `artifact_main` already stores `%` stats as fractions.
        if main == "enerRech_" {
            er += *v;
        }
        if main == "critRate_" {
            cr += *v;
        } else if let Some(&w) = weights.get(main) {
            non_cr += *v * w;
        }
    }
    for sub in &a.substats {
        let k = sub.key.good_key();
        let v = if k.ends_with('_') {
            sub.value / 100.0
        } else {
            sub.value
        };
        if k == "enerRech_" {
            er += v;
        }
        if k == "critRate_" {
            cr += v;
        } else if let Some(&w) = weights.get(k) {
            non_cr += v * w;
        }
    }
    (non_cr, cr, er)
}

/// Returns `(score, er_fraction)` of artifact `a` under linear `weights`.
pub fn score_artifact(gd: &GameData, a: &Artifact, weights: &StatWeights) -> (f64, f64) {
    let (non_cr, cr, er) = score_artifact_parts(gd, a, weights);
    let w_cr = weights.get("critRate_").copied().unwrap_or(0.0);
    (non_cr + cr * w_cr, er)
}

/// Total artifact ER (percentage points) currently worn by `character`.
pub fn current_artifact_er_pct(gd: &GameData, acc: &Account, character: &str) -> f64 {
    let empty = StatWeights::new();
    let frac: f64 = acc
        .artifacts_of(character)
        .map(|(_, a)| score_artifact_parts(gd, a, &empty).2)
        .sum();
    frac * 100.0
}

/// Total artifact CRIT Rate (percentage points) currently worn by `character`.
pub fn current_artifact_cr_pct(gd: &GameData, acc: &Account, character: &str) -> f64 {
    let empty = StatWeights::new();
    let frac: f64 = acc
        .artifacts_of(character)
        .map(|(_, a)| score_artifact_parts(gd, a, &empty).1)
        .sum();
    frac * 100.0
}

/// One scored piece in the fast solver: `(artifact_index, non_cr_score, cr_fraction, er_fraction)`.
#[derive(Clone, Copy, Debug)]
struct Item {
    idx: usize,
    non_cr: f64,
    cr: f64,
    er: f64,
}

/// Keeps only the 3D Pareto frontier in `(non_cr, cr, er)`: any piece dominated
/// on all three dimensions can never beat the dominating piece under any
/// `(min_er, max_cr)` constraints. Caps huge whale buckets while preserving top
/// scored and top ER pieces.
fn pareto_prune(items: Vec<Item>, w_cr: f64, max_cr: f64) -> Vec<Item> {
    let mut frontier: Vec<Item> = Vec::new();
    for (i, &it) in items.iter().enumerate() {
        let dominated = items.iter().enumerate().any(|(j, other)| {
            if i == j {
                return false;
            }
            let ge_all = other.non_cr + 1e-9 >= it.non_cr
                && other.cr + 1e-9 >= it.cr
                && other.er + 1e-9 >= it.er;
            if !ge_all {
                return false;
            }
            let gt_any = other.non_cr > it.non_cr + 1e-9
                || other.cr > it.cr + 1e-9
                || other.er > it.er + 1e-9;
            gt_any || j < i
        });
        if !dominated {
            frontier.push(it);
        }
    }
    let val = |it: &Item| it.non_cr + w_cr * it.cr.min(max_cr);
    frontier.sort_by(|a, b| val(b).total_cmp(&val(a)).then(b.er.total_cmp(&a.er)));
    if frontier.len() > MAX_BUCKET_3D {
        let mut by_er = frontier.clone();
        by_er.sort_by(|a, b| b.er.total_cmp(&a.er).then(val(b).total_cmp(&val(a))));
        let mut kept: Vec<Item> = frontier.into_iter().take(MAX_BUCKET_3D - 6).collect();
        for it in by_er {
            if kept.len() >= MAX_BUCKET_3D {
                break;
            }
            if !kept.iter().any(|k| k.idx == it.idx) {
                kept.push(it);
            }
        }
        kept.sort_by(|a, b| val(b).total_cmp(&val(a)));
        return kept;
    }
    frontier
}

/// Exact branch-and-bound over 5 Pareto-pruned slot buckets.
/// Maximizes `sum(non_cr) + w_cr * min(sum(cr), max_cr)` subject to `sum(er) >= min_er`.
/// If no combination can reach `min_er`, maximizes `sum(er)`.
fn search_five(
    buckets: &[Vec<Item>; 5],
    w_cr: f64,
    min_er: f64,
    max_cr: f64,
) -> Option<([usize; 5], f64, f64)> {
    if buckets.iter().any(Vec::is_empty) {
        return None;
    }
    let mut max_non_cr = [0.0f64; 6];
    let mut max_rem_cr = [0.0f64; 6];
    let mut max_er = [0.0f64; 6];
    for s in (0..5).rev() {
        let mn = buckets[s]
            .iter()
            .map(|i| i.non_cr)
            .fold(f64::NEG_INFINITY, f64::max);
        let mc = buckets[s]
            .iter()
            .map(|i| i.cr)
            .fold(f64::NEG_INFINITY, f64::max);
        let me = buckets[s]
            .iter()
            .map(|i| i.er)
            .fold(f64::NEG_INFINITY, f64::max);
        max_non_cr[s] = max_non_cr[s + 1] + mn;
        max_rem_cr[s] = max_rem_cr[s + 1] + mc;
        max_er[s] = max_er[s + 1] + me;
    }
    // If even the maximum possible ER across all 5 slots falls short, pick max-ER per slot.
    if max_er[0] + 1e-9 < min_er {
        let mut pick = [0usize; 5];
        let (mut non_cr, mut cr, mut er) = (0.0, 0.0, 0.0);
        for s in 0..5 {
            let best = buckets[s].iter().max_by(|a, b| {
                a.er.total_cmp(&b.er).then(
                    (a.non_cr + w_cr * a.cr.min(max_cr))
                        .total_cmp(&(b.non_cr + w_cr * b.cr.min(max_cr))),
                )
            })?;
            pick[s] = best.idx;
            non_cr += best.non_cr;
            cr += best.cr;
            er += best.er;
        }
        return Some((pick, non_cr + w_cr * cr.min(max_cr), er));
    }

    struct Best {
        pick: [usize; 5],
        score: f64,
        er: f64,
        found: bool,
    }
    #[allow(clippy::too_many_arguments)]
    fn dfs(
        slot: usize,
        buckets: &[Vec<Item>; 5],
        max_non_cr: &[f64; 6],
        max_rem_cr: &[f64; 6],
        max_er: &[f64; 6],
        w_cr: f64,
        min_er: f64,
        max_cr: f64,
        cur_pick: &mut [usize; 5],
        cur_non_cr: f64,
        cur_cr: f64,
        cur_er: f64,
        best: &mut Best,
    ) {
        if cur_er + max_er[slot] + 1e-9 < min_er {
            return;
        }
        let ub = cur_non_cr + max_non_cr[slot] + w_cr * (cur_cr + max_rem_cr[slot]).min(max_cr);
        if best.found && ub <= best.score + 1e-9 {
            return;
        }
        if slot == 5 {
            let score = cur_non_cr + w_cr * cur_cr.min(max_cr);
            if !best.found || score > best.score + 1e-9 {
                best.pick = *cur_pick;
                best.score = score;
                best.er = cur_er;
                best.found = true;
            }
            return;
        }
        for it in &buckets[slot] {
            cur_pick[slot] = it.idx;
            dfs(
                slot + 1,
                buckets,
                max_non_cr,
                max_rem_cr,
                max_er,
                w_cr,
                min_er,
                max_cr,
                cur_pick,
                cur_non_cr + it.non_cr,
                cur_cr + it.cr,
                cur_er + it.er,
                best,
            );
        }
    }

    let mut best = Best {
        pick: [0; 5],
        score: f64::NEG_INFINITY,
        er: 0.0,
        found: false,
    };
    let mut cur = [0usize; 5];
    dfs(
        0,
        buckets,
        &max_non_cr,
        &max_rem_cr,
        &max_er,
        w_cr,
        min_er,
        max_cr,
        &mut cur,
        0.0,
        0.0,
        0.0,
        &mut best,
    );
    best.found.then_some((best.pick, best.score, best.er))
}

/// Finds the globally optimal 5-piece artifact build for `character` matching
/// `target` (4pc, 2+2, or rainbow) and `sum(artifact_er) >= min_artifact_er`.
pub fn solve_artifacts(
    gd: &GameData,
    acc: &Account,
    character: &str,
    team: &[String],
    weights: &StatWeights,
    target: &SetTarget,
    min_artifact_er: f64,
) -> Option<([usize; 5], f64, f64)> {
    solve_artifacts_capped(
        gd,
        acc,
        character,
        team,
        weights,
        target,
        min_artifact_er,
        f64::INFINITY,
    )
}

/// Same as [`solve_artifacts`], capping the score contribution of artifact CRIT Rate
/// at `max_artifact_cr` (fraction, e.g. `0.25` for 25% CR) so builds with high
/// in-combat CR bonuses (Marechaussee Hunter, Blizzard Strayer, Obsidian Codex,
/// Cryo resonance, CR weapons) do not waste substats overcapping 100% CRIT Rate.
#[allow(clippy::too_many_arguments)]
pub fn solve_artifacts_capped(
    gd: &GameData,
    acc: &Account,
    character: &str,
    team: &[String],
    weights: &StatWeights,
    target: &SetTarget,
    min_artifact_er: f64,
    max_artifact_cr: f64,
) -> Option<([usize; 5], f64, f64)> {
    let w_cr = weights.get("critRate_").copied().unwrap_or(0.0);
    let mut all_by_slot: [Vec<Item>; 5] = Default::default();
    let mut by_set: BTreeMap<&str, [Vec<Item>; 5]> = BTreeMap::new();

    for (s_idx, slot) in Slot::ALL.into_iter().enumerate() {
        let mut indices = artifact_candidates(acc, character, slot, team);
        // Include the piece already worn by `character` in this slot (if 5★).
        for (i, a) in acc.artifacts.iter().enumerate() {
            if a.slot == slot && a.rarity == 5 && a.equipped_by.as_deref() == Some(character) {
                indices.push(i);
            }
        }
        for i in indices {
            let a = &acc.artifacts[i];
            let (non_cr, cr, er) = score_artifact_parts(gd, a, weights);
            let item = Item {
                idx: i,
                non_cr,
                cr,
                er,
            };
            all_by_slot[s_idx].push(item);
            by_set.entry(a.set_key.as_str()).or_default()[s_idx].push(item);
        }
    }

    let pruned_all: [Vec<Item>; 5] =
        std::array::from_fn(|s| pareto_prune(all_by_slot[s].clone(), w_cr, max_artifact_cr));
    let pruned_set = |set: &str| -> Option<[Vec<Item>; 5]> {
        let arr = by_set.get(set)?;
        Some(std::array::from_fn(|s| {
            pareto_prune(arr[s].clone(), w_cr, max_artifact_cr)
        }))
    };

    match target {
        SetTarget::Rainbow => search_five(&pruned_all, w_cr, min_artifact_er, max_artifact_cr),
        SetTarget::FourPiece(set) => {
            let set_b = pruned_set(set)?;
            let mut best: Option<([usize; 5], f64, f64)> = None;
            for off in 0..5 {
                let buckets: [Vec<Item>; 5] = std::array::from_fn(|s| {
                    if s == off {
                        pruned_all[s].clone()
                    } else {
                        set_b[s].clone()
                    }
                });
                if let Some(cand) = search_five(&buckets, w_cr, min_artifact_er, max_artifact_cr) {
                    best = pick_better(best, cand, min_artifact_er);
                }
            }
            best
        }
        SetTarget::TwoPlusTwo(set_a, set_b) => {
            let a_b = pruned_set(set_a)?;
            let b_b = pruned_set(set_b)?;
            let mut best: Option<([usize; 5], f64, f64)> = None;
            for off in 0..5 {
                let rem: Vec<usize> = (0..5).filter(|&s| s != off).collect();
                // Choose 2 of the 4 remaining slots for set_a; the other 2 get set_b.
                for i in 0..4 {
                    for j in (i + 1)..4 {
                        let (sa1, sa2) = (rem[i], rem[j]);
                        let buckets: [Vec<Item>; 5] = std::array::from_fn(|s| {
                            if s == off {
                                pruned_all[s].clone()
                            } else if s == sa1 || s == sa2 {
                                a_b[s].clone()
                            } else {
                                b_b[s].clone()
                            }
                        });
                        if let Some(cand) =
                            search_five(&buckets, w_cr, min_artifact_er, max_artifact_cr)
                        {
                            best = pick_better(best, cand, min_artifact_er);
                        }
                    }
                }
            }
            best
        }
    }
}

fn pick_better(
    best: Option<([usize; 5], f64, f64)>,
    cand: ([usize; 5], f64, f64),
    min_er: f64,
) -> Option<([usize; 5], f64, f64)> {
    let Some(b) = best else {
        return Some(cand);
    };
    let b_ok = b.2 + 1e-9 >= min_er;
    let c_ok = cand.2 + 1e-9 >= min_er;
    let better = match (c_ok, b_ok) {
        (true, false) => true,
        (false, true) => false,
        (true, true) => cand.1 > b.1 + 1e-9,
        (false, false) => cand.2 > b.2 + 1e-9 || ((cand.2 - b.2).abs() <= 1e-9 && cand.1 > b.1),
    };
    if better { Some(cand) } else { Some(b) }
}

// --- gcsim-guided coupled optimization ---------------------------------------------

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

fn piece_view(acc: &Account, character: &str, i: usize) -> SetPiece {
    let a = &acc.artifacts[i];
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

fn active_sets_of(acc: &Account, pieces: &[usize; 5]) -> Vec<String> {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for &i in pieces {
        *counts.entry(acc.artifacts[i].set_key.as_str()).or_default() += 1;
    }
    let mut out: Vec<String> = counts
        .into_iter()
        .filter(|(_, n)| *n >= 2)
        .map(|(s, _)| s.to_string())
        .collect();
    out.sort();
    out
}

fn element_stat_of(gd: &GameData, character: &str) -> Option<(&'static str, &'static str)> {
    let ele = gd
        .character(character)
        .and_then(|c| c.element)
        .or_else(|| {
            character
                .strip_prefix("Traveler")
                .and_then(miga_gamedata::Element::parse)
        })?;
    Some(match ele {
        miga_gamedata::Element::Pyro => ("pyro_dmg_", "pyro%"),
        miga_gamedata::Element::Hydro => ("hydro_dmg_", "hydro%"),
        miga_gamedata::Element::Electro => ("electro_dmg_", "electro%"),
        miga_gamedata::Element::Cryo => ("cryo_dmg_", "cryo%"),
        miga_gamedata::Element::Anemo => ("anemo_dmg_", "anemo%"),
        miga_gamedata::Element::Geo => ("geo_dmg_", "geo%"),
        miga_gamedata::Element::Dendro => ("dendro_dmg_", "dendro%"),
    })
}

/// Runs coupled global build optimization (weapon × set × 5★ artifacts under the
/// rotation's ER threshold) for every owned member of `entry`'s team, applying
/// winning builds jointly in carry-first order so no two teammates share a weapon
/// or artifact. `None` when cancelled.
pub fn solve_team(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(SolverAdvice, BTreeMap<String, Measured>)> {
    let (advice, _, measured) =
        solve_team_inner(gd, acc, entry, &[], false, gcsim, workdir, opts, progress)?;
    Some((advice, measured))
}

/// Like [`solve_team`] but every member starts from the build published with the
/// rotation (only constellations are the player's): a member is rebuilt from owned
/// weapons and artifacts one at a time, carry first, while the others keep the
/// published gear. `acc` is the export already raised with `with_max_levels`; the
/// returned account wears the builds kept (members left as published wear nothing).
/// The advice carries `not_optimizable` when the owned gear cannot build the team.
pub fn solve_team_from_published(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(SolverAdvice, Account, BTreeMap<String, Measured>)> {
    solve_team_inner(gd, acc, entry, &[], true, gcsim, workdir, opts, progress)
}

/// Optimizes a pair of Spiral Abyss teams (8 distinct characters) jointly with zero
/// weapon or artifact conflicts across both halves. The weaker half gets first pick
/// of contested gear so the bottleneck half improves as much as possible.
#[allow(clippy::too_many_arguments)]
pub fn solve_abyss_pair(
    gd: &GameData,
    acc: &Account,
    entry_a: &Entry,
    entry_b: &Entry,
    published: bool,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(AbyssPairAdvice, BTreeMap<String, Measured>)> {
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let cfg_a = start_config(gd, acc, entry_a, published, opts)?;
    let cfg_b = start_config(gd, acc, entry_b, published, opts)?;
    let base_a = measure(gcsim, &cfg_a, &workdir.join("pair-base-a"), opts, &new)?;
    let base_b = measure(gcsim, &cfg_b, &workdir.join("pair-base-b"), opts, &new)?;

    // Optimize the weaker half first so it gets priority on contested gear.
    let a_first = base_a.dps.mean <= base_b.dps.mean;
    let (first_entry, second_entry) = if a_first {
        (entry_a, entry_b)
    } else {
        (entry_b, entry_a)
    };

    let (first_adv, acc_after_first, m1) = solve_team_inner(
        gd,
        acc,
        first_entry,
        &[],
        published,
        gcsim,
        &workdir.join("half1"),
        opts,
        &|d, t| progress(d, t * 2),
    )?;

    let first_locked: Vec<String> = first_adv
        .members
        .iter()
        .map(|m| m.character.clone())
        .collect();
    let (second_adv, _, m2) = solve_team_inner(
        gd,
        &acc_after_first,
        second_entry,
        &first_locked,
        published,
        gcsim,
        &workdir.join("half2"),
        opts,
        &|d, t| progress(t + d, t * 2),
    )?;

    let (team_a, team_b) = if a_first {
        (first_adv, second_adv)
    } else {
        (second_adv, first_adv)
    };
    let (base_a_dps, new_a_dps) = team_dps_summary(&team_a, base_a.dps.mean);
    let (base_b_dps, new_b_dps) = team_dps_summary(&team_b, base_b.dps.mean);

    let mut all_measured = new.into_inner().expect("measured");
    all_measured.extend(m1);
    all_measured.extend(m2);
    let measured_count = all_measured.len();

    Some((
        AbyssPairAdvice {
            measured: measured_count,
            entry_a: entry_a.id.clone(),
            entry_b: entry_b.id.clone(),
            team_a,
            team_b,
            base_min_dps: base_a_dps.min(base_b_dps),
            new_min_dps: new_a_dps.min(new_b_dps),
            base_total_dps: base_a_dps + base_b_dps,
            new_total_dps: new_a_dps + new_b_dps,
        },
        all_measured,
    ))
}

/// The configuration a team starts from: its published build (with the player's
/// constellations) when `published`, else the gear the export wears now.
fn start_config(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    published: bool,
    opts: &Options,
) -> Option<String> {
    let owned = owned_key_map(acc);
    let team: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    let draft = if published {
        Draft::published(acc.clone(), &team, opts.weapon_lvl90)
    } else {
        Draft::own(acc.clone(), opts.weapon_lvl90)
    };
    draft.config(gd, entry, opts.iterations)
}

fn team_dps_summary(adv: &SolverAdvice, fallback: f64) -> (f64, f64) {
    if let Some(c) = &adv.combined {
        return (c.base_dps, c.dps);
    }
    let base = adv
        .members
        .first()
        .and_then(|m| m.builds.first())
        .map(|b| b.base_dps)
        .unwrap_or(fallback);
    (base, base)
}

#[allow(clippy::too_many_arguments)]
fn solve_team_inner(
    gd: &GameData,
    acc: &Account,
    entry: &Entry,
    locked_chars: &[String],
    published: bool,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    progress: &(dyn Fn(usize, usize) + Sync),
) -> Option<(SolverAdvice, Account, BTreeMap<String, Measured>)> {
    let owned = owned_key_map(acc);
    let mut team: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    let new: Mutex<BTreeMap<String, Measured>> = Mutex::new(BTreeMap::new());
    let stopped = || opts.cancel.is_some_and(|c| c.load(Ordering::SeqCst));
    let done = AtomicUsize::new(0);
    let total = AtomicUsize::new(team.len() * 25 + 2);
    let tick = || {
        let d = done.fetch_add(1, Ordering::SeqCst) + 1;
        let t = total.load(Ordering::SeqCst).max(d);
        progress(d, t);
    };

    let run_cfg = |cfg: &str, dir: &str| measure(gcsim, cfg, &workdir.join(dir), opts, &new);
    // From the published build, the members' own gear is freed: nothing is worn
    // until a member is built, and only built members hold owned pieces.
    let mut working_draft = if published {
        Draft::published(acc.clone(), &team, opts.weapon_lvl90)
    } else {
        Draft::own(acc.clone(), opts.weapon_lvl90)
    };
    let initial_cfg = working_draft.config(gd, entry, opts.iterations)?;
    let initial_short = run_cfg(&initial_cfg, "base")?;
    tick();
    let initial_confirm_cfg = working_draft.config(gd, entry, opts.confirm_iterations)?;
    let initial_confirm = run_cfg(&initial_confirm_cfg, "base-confirm")?;
    tick();

    // Carry-first order: highest personal DPS gets first pick of shared weapons/artifacts.
    team.sort_by(|a, b| {
        let da = initial_short
            .character_dps
            .get(&char_key_in_team(a, &entry.team))
            .copied()
            .unwrap_or(0.0);
        let db = initial_short
            .character_dps
            .get(&char_key_in_team(b, &entry.team))
            .copied()
            .unwrap_or(0.0);
        db.total_cmp(&da)
    });

    // Exclusion list: all members of this team + any locked characters from another half.
    let mut exclude: Vec<String> = team.clone();
    for c in locked_chars {
        if !exclude.contains(c) {
            exclude.push(c.clone());
        }
    }

    let mut working_cfg = initial_cfg;
    let mut working_short = initial_short;
    let mut working_confirm = initial_confirm.clone();
    let mut changed: Vec<String> = Vec::new();
    let mut members = Vec::new();

    for character in &team {
        if opts
            .only_character
            .as_deref()
            .is_some_and(|only| only != character)
        {
            continue;
        }
        if stopped() {
            return None;
        }
        let m = match solve_member(
            gd,
            &working_draft,
            entry,
            &exclude,
            character,
            &working_cfg,
            &working_short,
            &working_confirm,
            gcsim,
            workdir,
            opts,
            &new,
            &stopped,
            &tick,
        )? {
            Ok(m) => m,
            // One member cannot be built from owned gear: the team is not optimisable.
            Err(why) => {
                let measured = new.into_inner().expect("measured");
                let count = measured.len();
                progress(total.load(Ordering::SeqCst), total.load(Ordering::SeqCst));
                return Some((
                    SolverAdvice {
                        measured: count,
                        members: Vec::new(),
                        combined: None,
                        not_optimizable: Some(why),
                    },
                    working_draft.acc().clone(),
                    measured,
                ));
            }
        };
        // If this member's best confirmed build beats the current working team by more
        // than its 95% confidence margin, apply it to `working_acc` so subsequent
        // teammates build on top of it and cannot steal its weapon or artifacts.
        let mut applied = false;
        if let Some(best) = m.builds.first()
            && best.pieces.len() == 5
        {
            let pm = super::interval(
                best.sd,
                best.iterations,
                working_confirm.dps.sd,
                working_confirm.iterations,
            );
            let must_meet_floor = m
                .er_floor_applied
                .is_some_and(|floor| m.base_er + 0.5 < floor);
            if applies_best_build(
                published,
                must_meet_floor,
                best.dps - working_confirm.dps.mean,
                pm,
            ) {
                let mut pieces = [0usize; 5];
                for (i, p) in best.pieces.iter().enumerate() {
                    pieces[i] = p.artifact;
                }
                let next_draft = working_draft.with_build(character, best.weapon, &pieces);
                if let (Some(next_cfg), Some(next_confirm_cfg)) = (
                    next_draft.config(gd, entry, opts.iterations),
                    next_draft.config(gd, entry, opts.confirm_iterations),
                ) && let (Some(ns), Some(nc)) = (
                    run_cfg(&next_cfg, "step-short"),
                    run_cfg(&next_confirm_cfg, "step-confirm"),
                ) {
                    working_draft = next_draft;
                    working_cfg = next_cfg;
                    working_short = ns;
                    working_confirm = nc;
                    changed.push(character.clone());
                    applied = true;
                }
            }
        }
        // From the published build every member must end up on owned gear: a member
        // that got none leaves the team not optimisable, nothing is guessed.
        if published && !applied {
            let measured = new.into_inner().expect("measured");
            let count = measured.len();
            progress(total.load(Ordering::SeqCst), total.load(Ordering::SeqCst));
            return Some((
                SolverAdvice {
                    measured: count,
                    members: Vec::new(),
                    combined: None,
                    not_optimizable: Some(NotOptimizable::NoBuild {
                        character: character.clone(),
                    }),
                },
                working_draft.acc().clone(),
                measured,
            ));
        }
        members.push(m);
    }

    let combined = (!changed.is_empty()).then_some(CombinedTeam {
        base_dps: initial_confirm.dps.mean,
        base_sd: initial_confirm.dps.sd,
        dps: working_confirm.dps.mean,
        sd: working_confirm.dps.sd,
        iterations: working_confirm.iterations,
        changed,
    });

    let measured = new.into_inner().expect("measured");
    let count = measured.len();
    progress(total.load(Ordering::SeqCst), total.load(Ordering::SeqCst));
    Some((
        SolverAdvice {
            measured: count,
            members,
            combined,
            not_optimizable: None,
        },
        working_draft.acc().clone(),
        measured,
    ))
}

/// Raises weapon `wi` to lvl 90 / asc 6 when `lvl90` is enabled (preserving refinement).
fn maybe_weapon_90(mut acc: Account, wi: usize, lvl90: bool) -> Account {
    if lvl90 && let Some(w) = acc.weapons.get_mut(wi) {
        w.level = w.level.max(90);
        w.ascension = w.ascension.max(6);
    }
    acc
}

#[allow(clippy::too_many_arguments)]
fn solve_member(
    gd: &GameData,
    draft: &Draft,
    entry: &Entry,
    team: &[String],
    character: &str,
    base_cfg: &str,
    base_short: &Measured,
    base_confirm: &Measured,
    gcsim: &Path,
    workdir: &Path,
    opts: &Options,
    new: &Mutex<BTreeMap<String, Measured>>,
    stopped: &(dyn Fn() -> bool + Sync),
    tick: &(dyn Fn() + Sync),
) -> Option<Result<MemberSolved, NotOptimizable>> {
    let acc = draft.acc();
    let from_published = draft.is_published(character);
    let ck = char_key_in_team(character, &entry.team);
    let alias = alias_in_config(base_cfg, &entry.team, &ck);
    // From the published build, the rotation's own wait on a weapon cooldown fixes
    // the weapons allowed, and every slot needs an owned 5★ piece: else no build is
    // guessed and the team is reported as not optimisable.
    let needles: Vec<&'static str> = if from_published {
        script_required_weapons(entry, &owned_key_map(acc))
            .into_iter()
            .filter(|(c, _)| c == character)
            .map(|(_, n)| n)
            .collect()
    } else {
        Vec::new()
    };
    let weapon_cands: Vec<usize> = if from_published {
        match weapon_pool(gd, acc, character, team, &needles) {
            Ok(p) => p,
            Err(why) => return Some(Err(why)),
        }
    } else {
        let k = keys();
        super::candidates(gd, acc, character, team)
            .into_iter()
            .filter(|&wi| k.weapons.contains(&acc.weapons[wi].key.to_lowercase()))
            .collect()
    };
    if from_published && let Some(why) = artifact_shortage(acc, character, team) {
        return Some(Err(why));
    }
    let base_er = base_short
        .final_stats
        .get(&ck)
        .and_then(|s| s.get("enerRech_"))
        .copied()
        .unwrap_or(100.0);
    let base_energy_wait = base_short
        .waits
        .get(&ck)
        .and_then(|w| w.get("insufficient_energy"))
        .copied()
        .unwrap_or(0.0);

    // 1. Detect ER threshold if the character is currently waiting on energy.
    let mut extra_er = 0.0f64;
    let mut weight_cfg = base_cfg.to_string();
    let mut weight_base = base_short.clone();
    if base_energy_wait >= ER_WAIT_THRESHOLD {
        let mut lo = 0.0f64;
        let mut hi = None;
        for step in [0.20, 0.40, 0.60, 0.80, 1.00] {
            if stopped() {
                return None;
            }
            let cfg = with_extra_stats(base_cfg, &alias, "er", step);
            if let Some(m) = measure(gcsim, &cfg, &workdir.join("er-probe"), opts, new) {
                tick();
                let wait = m
                    .waits
                    .get(&ck)
                    .and_then(|w| w.get("insufficient_energy"))
                    .copied()
                    .unwrap_or(0.0);
                if wait < ER_WAIT_THRESHOLD {
                    hi = Some((step, cfg, m));
                    break;
                }
                lo = step;
            }
        }
        if let Some((mut hi_v, mut hi_cfg, mut hi_m)) = hi {
            // 2 bisection steps bring precision to ~5% ER.
            for _ in 0..2 {
                if stopped() {
                    return None;
                }
                let mid = (lo + hi_v) / 2.0;
                let cfg = with_extra_stats(base_cfg, &alias, "er", mid);
                if let Some(m) = measure(gcsim, &cfg, &workdir.join("er-bisect"), opts, new) {
                    tick();
                    let wait = m
                        .waits
                        .get(&ck)
                        .and_then(|w| w.get("insufficient_energy"))
                        .copied()
                        .unwrap_or(0.0);
                    if wait < ER_WAIT_THRESHOLD {
                        hi_v = mid;
                        hi_cfg = cfg;
                        hi_m = m;
                    } else {
                        lo = mid;
                    }
                }
            }
            extra_er = hi_v;
            weight_cfg = hi_cfg;
            weight_base = hi_m;
        }
    }
    let manual_er_floor = opts
        .min_er_floors
        .get(character)
        .copied()
        .filter(|v| v.is_finite() && *v > 100.0);
    let auto_er_target = base_er + extra_er * 100.0;
    let er_target = match manual_er_floor {
        Some(floor) => auto_er_target.max(floor),
        None => auto_er_target,
    };

    // 2. Measure marginal DPS weights per stat on the unstalled config (parallel).
    // Use large (~5-roll) deltas so the DPS signal rises cleanly above 30-fight noise.
    // Cap the CR delta below 100% CR so overcapping does not hide CRIT Rate's value.
    let base_cr = weight_base
        .final_stats
        .get(&ck)
        .and_then(|s| s.get("critRate_"))
        .copied()
        .unwrap_or(50.0);
    let cr_delta = if base_cr < 95.0 {
        ((100.0 - base_cr) / 100.0).clamp(0.05, 0.25)
    } else {
        0.05
    };
    let mut probes: Vec<(&'static str, &'static str, f64)> = vec![
        ("critRate_", "cr", cr_delta),
        ("critDMG_", "cd", 0.40),
        ("atk_", "atk%", 0.40),
        ("hp_", "hp%", 0.40),
        ("def_", "def%", 0.50),
        ("eleMas", "em", 150.0),
        ("enerRech_", "er", 0.40),
        ("physical_dmg_", "phys%", 0.40),
    ];
    if let Some((good_k, gcsim_k)) = element_stat_of(gd, character) {
        probes.push((good_k, gcsim_k, 0.40));
    }
    let probe_res = parallel(&probes, opts.workers, stopped, &|w, &(_, gk, delta)| {
        let cfg = with_extra_stats(&weight_cfg, &alias, gk, delta);
        let r = measure(gcsim, &cfg, &workdir.join(format!("wt{w}")), opts, new);
        tick();
        r
    });
    if stopped() {
        return None;
    }
    let mut weights = StatWeights::new();
    for ((good_k, _, delta), res) in probes.iter().zip(probe_res) {
        if let Some(m) = res {
            let slope = ((m.dps.mean - weight_base.dps.mean) / delta).max(0.0);
            if slope > 0.0 {
                weights.insert((*good_k).to_string(), slope);
            }
        }
    }
    // If the current build is already near/over 100% CR in combat (e.g. Marechaussee
    // Hunter + Cryo resonance), the +CR probe returns ~0 slope. Measure -0.25 CR
    // directly in gcsim to recover the true uncapped marginal weight of CRIT Rate.
    let w_cr_cur = weights.get("critRate_").copied().unwrap_or(0.0);
    let w_cd_cur = weights.get("critDMG_").copied().unwrap_or(0.0);
    if w_cd_cur > 0.0 && w_cr_cur < 0.5 * w_cd_cur && !stopped() {
        let cfg_minus_cr = with_extra_stats(&weight_cfg, &alias, "cr", -0.25);
        if let Some(m) = measure(gcsim, &cfg_minus_cr, &workdir.join("wt-cr-down"), opts, new) {
            tick();
            let slope = ((weight_base.dps.mean - m.dps.mean) / 0.25).max(0.0);
            if slope > w_cr_cur {
                weights.insert("critRate_".to_string(), slope);
            }
        }
    }
    // Derive flat HP/ATK/DEF weights from gcsim's exact base stats (zero extra runs).
    if let Some(fs) = weight_base.final_stats.get(&ck) {
        for (pct_k, flat_k, base_k) in [
            ("hp_", "hp", "base_hp"),
            ("atk_", "atk", "base_atk"),
            ("def_", "def", "base_def"),
        ] {
            if let (Some(&w_pct), Some(&b)) = (weights.get(pct_k), fs.get(base_k))
                && b > 0.0
            {
                weights.insert(flat_k.to_string(), w_pct / b);
            }
        }
    }

    // 3. Screen wearable sets (4pc and 2pc bonus values on `weight_cfg`).
    let wearable_2 = sets_covering(acc, character, team, 2);
    let wearable_4: Vec<String> = wearable_2
        .iter()
        .filter(|(_, slots)| slots.len() >= 4)
        .map(|(s, _)| s.clone())
        .collect();
    let set_jobs: Vec<(String, u32)> = wearable_4
        .iter()
        .map(|s| (s.clone(), 4))
        .chain(wearable_2.keys().map(|s| (s.clone(), 2)))
        .collect();
    let set_res = parallel(&set_jobs, opts.workers, stopped, &|w, (s, count)| {
        let sk = s.to_lowercase();
        let cfg = with_set_bonuses(&weight_cfg, &alias, &[(&sk, *count)]);
        let r = measure(gcsim, &cfg, &workdir.join(format!("set{w}")), opts, new);
        tick();
        r
    });
    if stopped() {
        return None;
    }
    let mut four_scores: Vec<(String, f64)> = Vec::new();
    let mut two_scores: Vec<(String, f64)> = Vec::new();
    for ((s, count), res) in set_jobs.into_iter().zip(set_res) {
        if let Some(m) = res {
            if count == 4 {
                four_scores.push((s, m.dps.mean));
            } else {
                two_scores.push((s, m.dps.mean));
            }
        }
    }
    four_scores.sort_by(|a, b| b.1.total_cmp(&a.1));
    two_scores.sort_by(|a, b| b.1.total_cmp(&a.1));

    let mut targets: Vec<SetTarget> = Vec::new();
    targets.push(SetTarget::Rainbow);
    for (s, _) in four_scores.into_iter().take(TOP_4PC) {
        targets.push(SetTarget::FourPiece(s));
    }
    // Always include the character's currently worn 4pc set and any wearable
    // CR-granting 4pc set (Marechaussee, Blizzard, Obsidian) so CR overcap on
    // existing pieces during Step 3 screening can never eliminate them.
    let mut cur_counts: BTreeMap<String, usize> = BTreeMap::new();
    if from_published {
        // What gcsim says the published build wears (its lower-case set keys).
        if let Some(g) = base_short.gear.get(&ck) {
            for w in &wearable_4 {
                if let Some(&n) = g.sets.get(&w.to_lowercase()) {
                    cur_counts.insert(w.clone(), n as usize);
                }
            }
        }
    } else {
        for (_, a) in acc.artifacts_of(character) {
            *cur_counts.entry(a.set_key.clone()).or_default() += 1;
        }
    }
    for (s, n) in cur_counts {
        if n >= 4 && wearable_4.contains(&s) {
            let t = SetTarget::FourPiece(s.to_string());
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
    }
    for &(cr_set, _) in CR_BONUS_4PC {
        if wearable_4.iter().any(|w| w == cr_set) {
            let t = SetTarget::FourPiece(cr_set.to_string());
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
    }
    let top_two: Vec<String> = two_scores
        .into_iter()
        .take(5)
        .map(|(s, _)| s)
        .collect();
    let mut pair_count = 0usize;
    'pairs: for i in 0..top_two.len() {
        for j in (i + 1)..top_two.len() {
            targets.push(SetTarget::TwoPlusTwo(
                top_two[i].clone(),
                top_two[j].clone(),
            ));
            pair_count += 1;
            if pair_count >= TOP_2P2 {
                break 'pairs;
            }
        }
    }

    // 4. Screen candidate weapons (keeps current weapon + best DPS + best energy weapons).
    // The weapon worn now: none while the member still wears the published one.
    let cur_weapon: Option<usize> = if from_published {
        None
    } else {
        Some(acc.weapon_of(character).map(|(i, _)| i)?)
    };
    // Energy and crit rate the artifacts give now: from the published stats lines
    // while the member wears the published build.
    let (cur_art_er, cur_art_cr) = if from_published {
        (
            published_art_stat(base_cfg, &alias, "er"),
            published_art_stat(base_cfg, &alias, "cr"),
        )
    } else {
        (
            current_artifact_er_pct(gd, acc, character),
            current_artifact_cr_pct(gd, acc, character),
        )
    };
    let wp_res = parallel(&weapon_cands, opts.workers, stopped, &|w, &wi| {
        let d = if Some(wi) == cur_weapon {
            draft.clone()
        } else {
            draft.with_weapon(character, wi)
        };
        let cfg = d.config(gd, entry, opts.iterations)?;
        let r = measure(gcsim, &cfg, &workdir.join(format!("wp{w}")), opts, new);
        tick();
        r
    });
    if stopped() {
        return None;
    }
    struct WpInfo {
        idx: usize,
        dps: f64,
        non_art_er: f64,
        non_art_cr: f64,
        wait: f64,
    }
    let mut wp_infos: Vec<WpInfo> = Vec::new();
    for (&wi, res) in weapon_cands.iter().zip(wp_res) {
        if let Some(m) = res {
            let er = m
                .final_stats
                .get(&ck)
                .and_then(|s| s.get("enerRech_"))
                .copied()
                .unwrap_or(100.0);
            let cr = m
                .final_stats
                .get(&ck)
                .and_then(|s| s.get("critRate_"))
                .copied()
                .unwrap_or(5.0);
            let wait = m
                .waits
                .get(&ck)
                .and_then(|w| w.get("insufficient_energy"))
                .copied()
                .unwrap_or(0.0);
            wp_infos.push(WpInfo {
                idx: wi,
                dps: m.dps.mean,
                non_art_er: (er - cur_art_er).max(0.0),
                non_art_cr: (cr - cur_art_cr).max(0.0),
                wait,
            });
        }
    }
    wp_infos.sort_by(|a, b| b.dps.total_cmp(&a.dps));
    let mut chosen_weapons: Vec<&WpInfo> = wp_infos.iter().take(TOP_WEAPONS).collect();
    if let Some(cw) = cur_weapon
        && !chosen_weapons.iter().any(|w| w.idx == cw)
        && let Some(cur) = wp_infos.iter().find(|w| w.idx == cw)
    {
        chosen_weapons.push(cur);
    }
    // Also keep the lowest-energy-wait weapon (e.g. Favonius) if current build stalled,
    // and the highest-ER weapon when the player requested a manual ER floor above current ER.
    if base_energy_wait >= ER_WAIT_THRESHOLD
        && let Some(low_wait) = wp_infos
            .iter()
            .min_by(|a, b| a.wait.total_cmp(&b.wait).then(b.dps.total_cmp(&a.dps)))
        && !chosen_weapons.iter().any(|w| w.idx == low_wait.idx)
    {
        chosen_weapons.push(low_wait);
    }
    if let Some(floor) = manual_er_floor
        && floor > base_er
        && let Some(high_er) = wp_infos
            .iter()
            .max_by(|a, b| {
                a.non_art_er
                    .total_cmp(&b.non_art_er)
                    .then(b.dps.total_cmp(&a.dps))
            })
        && !chosen_weapons.iter().any(|w| w.idx == high_er.idx)
    {
        chosen_weapons.push(high_er);
    }

    // Team-level conditional in-combat CR bonuses (Cryo resonance +15%, Freeze Blizzard +40%).
    let team_elements: Vec<miga_gamedata::Element> = entry
        .team
        .iter()
        .filter_map(|tk| {
            acc.characters
                .iter()
                .find(|c| char_keys(&c.key).iter().any(|k| k == tk))
                .and_then(|c| {
                    gd.character(&c.key).and_then(|g| g.element).or_else(|| {
                        c.key
                            .strip_prefix("Traveler")
                            .and_then(miga_gamedata::Element::parse)
                    })
                })
        })
        .collect();
    let cryo_res_cr = if team_elements
        .iter()
        .filter(|&&e| e == miga_gamedata::Element::Cryo)
        .count()
        >= 2
    {
        15.0
    } else {
        0.0
    };
    let has_hydro = team_elements.contains(&miga_gamedata::Element::Hydro);

    // 5. Generate globally optimal concrete builds for each (weapon, set) in pure Rust.
    let mut seen: BTreeSet<(usize, [usize; 5])> = BTreeSet::new();
    let mut candidates: Vec<(usize, [usize; 5])> = Vec::new();
    for wp in &chosen_weapons {
        let min_er = ((er_target - wp.non_art_er).max(0.0)) / 100.0;
        // When the player explicitly set a manual ER floor, strictly enforce it
        // instead of also probing a relaxed -15% ER level.
        let er_levels: Vec<f64> =
            if base_energy_wait < ER_WAIT_THRESHOLD && manual_er_floor.is_none() && min_er >= 0.15 {
                vec![min_er, (min_er - 0.15).max(0.0)]
            } else {
                vec![min_er]
            };
        let base_max_cr = (100.0 - wp.non_art_cr - cryo_res_cr).max(0.0) / 100.0;
        for target in &targets {
            let set_bonus_cr = match target {
                SetTarget::FourPiece(s) => match s.as_str() {
                    "BlizzardStrayer" if has_hydro => 40.0,
                    other => CR_BONUS_4PC
                        .iter()
                        .find(|&&(k, _)| k == other)
                        .map(|&(_, b)| b)
                        .unwrap_or(0.0),
                },
                _ => 0.0,
            };
            let cr_caps: Vec<f64> = if set_bonus_cr > 0.0 {
                let capped = (100.0 - wp.non_art_cr - cryo_res_cr - set_bonus_cr).max(0.0) / 100.0;
                vec![capped, base_max_cr]
            } else {
                vec![base_max_cr]
            };
            for &er_req in &er_levels {
                for &max_cr in &cr_caps {
                    if let Some((pieces, _, _)) = solve_artifacts_capped(
                        gd, acc, character, team, &weights, target, er_req, max_cr,
                    ) {
                        let mut sorted_p = pieces;
                        sorted_p.sort();
                        if seen.insert((wp.idx, sorted_p)) {
                            candidates.push((wp.idx, pieces));
                        }
                    }
                }
            }
        }
    }

    // 6. Measure all concrete candidate builds in gcsim (30 fights, parallel).
    let cand_res = parallel(&candidates, opts.workers, stopped, &|w, &(wi, pieces)| {
        let cfg = draft
            .with_build(character, wi, &pieces)
            .config(gd, entry, opts.iterations)?;
        let r = measure(gcsim, &cfg, &workdir.join(format!("cand{w}")), opts, new);
        tick();
        r
    });
    if stopped() {
        return None;
    }

    let mut ranked: Vec<(usize, [usize; 5], Measured)> = candidates
        .into_iter()
        .zip(cand_res)
        .filter_map(|((wi, p), m)| m.map(|m| (wi, p, m)))
        .collect();

    // Adaptive ER retry: if the best candidate for a weapon still stalled on energy
    // (e.g. switched off Favonius), generate one higher-ER build for that weapon.
    let mut retries: Vec<(usize, [usize; 5])> = Vec::new();
    for wp in &chosen_weapons {
        if let Some((_, _, m)) = ranked
            .iter()
            .filter(|(wi, _, _)| *wi == wp.idx)
            .max_by(|a, b| a.2.dps.mean.total_cmp(&b.2.dps.mean))
        {
            let wait = m
                .waits
                .get(&ck)
                .and_then(|w| w.get("insufficient_energy"))
                .copied()
                .unwrap_or(0.0);
            if wait >= ER_WAIT_THRESHOLD {
                let bumped = ((er_target + 25.0 - wp.non_art_er).max(0.0)) / 100.0;
                for target in targets.iter().take(3) {
                    let set_bonus_cr = match target {
                        SetTarget::FourPiece(s) => match s.as_str() {
                            "BlizzardStrayer" if has_hydro => 40.0,
                            other => CR_BONUS_4PC
                                .iter()
                                .find(|&&(k, _)| k == other)
                                .map(|&(_, b)| b)
                                .unwrap_or(0.0),
                        },
                        _ => 0.0,
                    };
                    let max_cr = (100.0 - wp.non_art_cr - cryo_res_cr - set_bonus_cr).max(0.0)
                        / 100.0;
                    if let Some((pieces, _, _)) = solve_artifacts_capped(
                        gd, acc, character, team, &weights, target, bumped, max_cr,
                    ) {
                        let mut sorted_p = pieces;
                        sorted_p.sort();
                        if seen.insert((wp.idx, sorted_p)) {
                            retries.push((wp.idx, pieces));
                        }
                    }
                }
            }
        }
    }
    if !retries.is_empty() {
        let retry_res = parallel(&retries, opts.workers, stopped, &|w, &(wi, pieces)| {
            let cfg = draft
                .with_build(character, wi, &pieces)
                .config(gd, entry, opts.iterations)?;
            let r = measure(gcsim, &cfg, &workdir.join(format!("retry{w}")), opts, new);
            tick();
            r
        });
        if stopped() {
            return None;
        }
        ranked.extend(
            retries
                .into_iter()
                .zip(retry_res)
                .filter_map(|((wi, p), m)| m.map(|m| (wi, p, m))),
        );
    }

    ranked.sort_by(|a, b| b.2.dps.mean.total_cmp(&a.2.dps.mean));

    // 7. Confirm top builds at `confirm_iterations` (1,000 fights).
    let mut builds = Vec::new();
    for (wi, pieces, _) in ranked.into_iter().take(CONFIRM_BUILDS) {
        if stopped() {
            return None;
        }
        let Some(cfg) = draft
            .with_build(character, wi, &pieces)
            .config(gd, entry, opts.confirm_iterations)
        else {
            continue;
        };
        let Some(m) = measure(gcsim, &cfg, &workdir.join("confirm"), opts, new) else {
            continue;
        };
        tick();
        let w = &acc.weapons[wi];
        builds.push(SolvedBuild {
            weapon: wi,
            weapon_key: w.key.clone(),
            refinement: w.refinement,
            weapon_level: w.level,
            weapon_simulated_at90: opts.weapon_lvl90 && w.level < 90,
            weapon_current: Some(wi) == cur_weapon,
            weapon_held_by: w.equipped_by.clone().filter(|h| h != character),
            sets: active_sets_of(acc, &pieces),
            pieces: pieces
                .iter()
                .map(|&pi| piece_view(acc, character, pi))
                .collect(),
            dps: m.dps.mean,
            sd: m.dps.sd,
            base_dps: base_confirm.dps.mean,
            base_sd: base_confirm.dps.sd,
            iterations: m.iterations,
            before: Some(Why::of(base_confirm, acc, character)),
            after: Some(Why::of(&m, acc, character)),
        });
    }
    builds.sort_by(|a, b| b.dps.total_cmp(&a.dps));

    Some(Ok(MemberSolved {
        character: character.to_string(),
        er_target,
        base_er,
        base_energy_wait,
        er_floor_applied: manual_er_floor,
        builds,
    }))
}
