//! Layer 4: in-combat stats — final stats plus weapon passives and artifact-set
//! effects (`gamedata/buffs.json`), under explicit assumptions. Then comparisons:
//! the same character with another weapon or another set, expressed as a
//! percentage of a reference, like community comparison charts.

use crate::damage::{Enemy, HitDamage, character_hits};
use crate::stats::{Contribution, FinalStats, Source, final_stats};
use miga_account::model::{Artifact, Character, Weapon};
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "k", rename_all = "camelCase")]
pub enum BuffValue {
    Num {
        v: f64,
    },
    Ref {
        v: Vec<f64>,
    },
    Cond {
        name: String,
        inner: Box<BuffValue>,
    },
    Stack {
        name: String,
        max: Option<u32>,
        inner: Box<BuffValue>,
    },
    AtLeast {
        name: String,
        n: f64,
        max: Option<u32>,
        inner: Box<BuffValue>,
    },
    Pieces {
        n: u8,
        inner: Box<BuffValue>,
    },
    OwnEle {
        inner: Box<BuffValue>,
    },
    TravelerOnly {
        inner: Box<BuffValue>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Buff {
    /// self, team (everyone including the wearer), others (team minus the wearer)
    pub scope: String,
    pub stat: String,
    #[serde(default)]
    pub once: bool,
    pub value: BuffValue,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Unmodelled {
    pub what: String,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct BuffSource {
    pub buffs: Vec<Buff>,
    #[serde(default)]
    pub unmodelled: Vec<Unmodelled>,
}

#[derive(Deserialize)]
struct BuffFile {
    weapons: BTreeMap<String, BuffSource>,
    sets: BTreeMap<String, BuffSource>,
}

fn buff_file() -> &'static BuffFile {
    static F: OnceLock<BuffFile> = OnceLock::new();
    F.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/buffs.json"))
            .expect("buffs.json is valid")
    })
}

#[derive(Deserialize)]
struct StackOverride {
    stacks: u32,
}

#[derive(Deserialize)]
struct StackOverrideFile {
    weapons: BTreeMap<String, StackOverride>,
}

/// Weapons whose stacks are lost in normal play: stacks used instead of "max".
fn stack_override(key: &str) -> Option<u32> {
    static F: OnceLock<StackOverrideFile> = OnceLock::new();
    F.get_or_init(|| {
        serde_json::from_str(include_str!(
            "../../../gamedata/manual/stack_overrides.json"
        ))
        .expect("stack_overrides.json is valid")
    })
    .weapons
    .get(key)
    .map(|o| o.stacks)
}

pub fn weapon_buffs(key: &str) -> Option<&'static BuffSource> {
    buff_file().weapons.get(key)
}

/// True when some effect of this weapon/set depends on a condition or on stacks.
pub fn is_conditional(src: Option<&BuffSource>) -> bool {
    fn walk(v: &BuffValue) -> bool {
        match v {
            BuffValue::Cond { .. } | BuffValue::Stack { .. } | BuffValue::AtLeast { .. } => true,
            BuffValue::Pieces { inner, .. }
            | BuffValue::OwnEle { inner }
            | BuffValue::TravelerOnly { inner } => walk(inner),
            _ => false,
        }
    }
    src.is_some_and(|s| s.buffs.iter().any(|b| walk(&b.value)))
}

pub fn set_buffs(key: &str) -> Option<&'static BuffSource> {
    buff_file().sets.get(key)
}

/// How conditional effects are treated. Community comparisons assume passives
/// active at full stacks unless stated otherwise; that is the default here and it is
/// always shown to the player.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assumptions {
    pub conditions_on: bool,
    pub max_stacks: bool,
}

impl Default for Assumptions {
    fn default() -> Self {
        Assumptions {
            conditions_on: true,
            max_stacks: true,
        }
    }
}

/// Buff stats the damage layer does not use yet (reaction-specific bonuses). They are
/// reported as not modelled instead of being silently dropped.
fn unused_stat(stat: &str) -> bool {
    const REACTIONS: [&str; 18] = [
        "vaporize",
        "melt",
        "overloaded",
        "superconduct",
        "electrocharged",
        "shattered",
        "swirl",
        "burning",
        "bloom",
        "hyperbloom",
        "burgeon",
        "aggravate",
        "spread",
        "crystallize",
        "lunarcharged",
        "lunarbloom",
        "lunarcrystallize",
        "stellar",
    ];
    REACTIONS.iter().any(|r| stat.starts_with(r))
}

struct Ctx<'a> {
    character: &'a str,
    /// "Wearer/ItemKey": names this effect in a timeline state.
    owner: String,
    refinement: u32,
    /// Fixed stack count replacing the "max stacks" assumption.
    stacks: Option<u32>,
    pieces: u8,
    element: Option<&'a str>,
    stat: &'a str,
    a: Assumptions,
}

fn eval(v: &BuffValue, c: &Ctx) -> Option<f64> {
    match v {
        BuffValue::Num { v } => Some(*v),
        BuffValue::Ref { v } => v.get(c.refinement.clamp(1, 5) as usize - 1).copied(),
        BuffValue::Cond { name, inner } => {
            let on = match crate::state::lookup(&c.owner, name) {
                Some(v) => v != 0.0,
                None => c.a.conditions_on,
            };
            if on { eval(inner, c) } else { Some(0.0) }
        }
        BuffValue::Stack { name, max, inner } => {
            let timed = crate::state::lookup(&c.owner, name)
                .map(|v| max.map(|m| v.min(m as f64)).unwrap_or(v) as u32);
            let n = match timed.or(c.stacks) {
                Some(fixed) => fixed,
                None if c.a.max_stacks => max.unwrap_or(1),
                None => 0,
            } as f64;
            eval(inner, c).map(|x| x * n)
        }
        BuffValue::AtLeast {
            name,
            n,
            max,
            inner,
        } => {
            let have = if let Some(v) = crate::state::lookup(&c.owner, name) {
                v
            } else if c.a.max_stacks {
                max.unwrap_or(0) as f64
            } else {
                0.0
            };
            if have >= *n {
                eval(inner, c)
            } else {
                Some(0.0)
            }
        }
        BuffValue::Pieces { n, inner } => {
            if c.pieces >= *n {
                eval(inner, c)
            } else {
                Some(0.0)
            }
        }
        BuffValue::TravelerOnly { inner } => {
            if c.character.starts_with("Traveler") {
                eval(inner, c)
            } else {
                Some(0.0)
            }
        }
        BuffValue::OwnEle { inner } => {
            let ele = c.stat.strip_suffix("_dmg_").unwrap_or("");
            if c.element == Some(ele) {
                eval(inner, c)
            } else {
                Some(0.0)
            }
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CombatStats {
    #[serde(flatten)]
    pub stats: FinalStats,
    /// Effects of the equipped weapon and sets that are not modelled yet.
    pub unmodelled: Vec<String>,
    pub assumptions: Assumptions,
}

/// Final stats plus self-applied weapon passives and set effects (2 and 4 pieces).
pub fn combat_stats(
    gd: &GameData,
    ch: &Character,
    weapon: Option<&Weapon>,
    artifacts: &[&Artifact],
    a: Assumptions,
) -> CombatStats {
    let mut base = final_stats(gd, ch, weapon, artifacts);
    // Set effects come from buffs.json here (2pc and 4pc together), so the
    // out-of-combat 2pc table is removed to avoid counting it twice.
    base.contributions
        .retain(|c| !matches!(c.source, Source::SetBonus { .. }));
    let element = gd
        .character(&ch.key)
        .and_then(|c| c.element)
        .map(|e| e.name());
    let mut extra: Vec<Contribution> = Vec::new();
    let mut unmodelled = Vec::new();

    if let Some(w) = weapon {
        if let Some(src) = weapon_buffs(&w.key) {
            let static_bonus = gd.weapon(&w.key).map(|d| &d.refinement_bonus);
            for b in src.buffs.iter().filter(|b| b.scope != "others") {
                if unused_stat(&b.stat) {
                    unmodelled.push(format!("{}: {}", w.key, b.stat));
                    continue;
                }
                // Skip unconditional values already counted as static refinement stats.
                if matches!(b.value, BuffValue::Ref { .. } | BuffValue::Num { .. })
                    && static_bonus.is_some_and(|s| s.contains_key(&b.stat))
                {
                    continue;
                }
                let ctx = Ctx {
                    character: &ch.key,
                    refinement: w.refinement,
                    stacks: stack_override(&w.key),
                    owner: format!("{}/{}", ch.key, w.key),
                    pieces: 0,
                    element,
                    stat: &b.stat,
                    a,
                };
                if let Some(v) = eval(&b.value, &ctx) {
                    if v != 0.0 {
                        extra.push(Contribution {
                            source: Source::WeaponPassive {
                                refinement: w.refinement,
                            },
                            stat: b.stat.clone(),
                            value: v,
                        });
                    }
                }
            }
            unmodelled.extend(
                src.unmodelled
                    .iter()
                    .map(|u| format!("{}: {}", w.key, u.what)),
            );
        }
    }

    let mut counts: BTreeMap<&str, u8> = BTreeMap::new();
    for x in artifacts {
        *counts.entry(x.set_key.as_str()).or_default() += 1;
    }
    for (set, n) in counts {
        let Some(src) = set_buffs(set) else { continue };
        for b in src.buffs.iter().filter(|b| b.scope != "others") {
            if unused_stat(&b.stat) {
                if n >= 2 {
                    unmodelled.push(format!("{set}: {}", b.stat));
                }
                continue;
            }
            let ctx = Ctx {
                character: &ch.key,
                refinement: 1,
                stacks: None,
                owner: format!("{}/{set}", ch.key),
                pieces: n,
                element,
                stat: &b.stat,
                a,
            };
            if let Some(v) = eval(&b.value, &ctx) {
                if v != 0.0 {
                    let pieces = if n >= 4 { 4 } else { 2 };
                    extra.push(Contribution {
                        source: Source::SetBonus {
                            set: set.to_string(),
                            pieces,
                        },
                        stat: b.stat.clone(),
                        value: v,
                    });
                }
            }
        }
        if n >= 2 {
            unmodelled.extend(src.unmodelled.iter().map(|u| format!("{set}: {}", u.what)));
        }
    }

    base.contributions.extend(extra);
    let stats = recompute(base);
    CombatStats {
        stats,
        unmodelled,
        assumptions: a,
    }
}

/// Re-sums contributions into totals (same rules as the stats layer).
fn recompute(mut s: FinalStats) -> FinalStats {
    let mut sums: BTreeMap<String, f64> = BTreeMap::new();
    for x in &s.contributions {
        *sums.entry(x.stat.clone()).or_default() += x.value;
    }
    let get = |k: &str| sums.get(k).copied().unwrap_or(0.0);
    let mut totals: BTreeMap<String, f64> = sums
        .iter()
        .filter(|(k, _)| !matches!(k.as_str(), "hp" | "atk" | "def" | "hp_" | "atk_" | "def_"))
        .map(|(k, v)| (k.clone(), *v))
        .collect();
    totals.insert("hp".into(), s.base_hp * (1.0 + get("hp_")) + get("hp"));
    totals.insert("atk".into(), s.base_atk * (1.0 + get("atk_")) + get("atk"));
    totals.insert("def".into(), s.base_def * (1.0 + get("def_")) + get("def"));
    s.totals = totals;
    s
}

/// What a comparison measures: the sum of average damage of the selected hits.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    /// Hit ids (with multiplicity). Empty = the strongest Skill/Burst hit.
    pub hits: Vec<String>,
}

pub fn metric_value(hits: &[HitDamage], m: &Metric) -> f64 {
    if m.hits.is_empty() {
        // Default: the strongest Elemental Skill or Burst hit (plunges excluded, they
        // would favour plunge sets for nearly everyone).
        let usable = |h: &&HitDamage| !h.conditional && !h.unverified_mechanic;
        let best = hits
            .iter()
            .filter(usable)
            .filter(|h| h.move_ == "skill" || h.move_ == "burst")
            .map(|h| h.average)
            .fold(0.0, f64::max);
        if best > 0.0 {
            return best;
        }
        return hits
            .iter()
            .filter(usable)
            .filter(|h| h.move_ != "plunging")
            .map(|h| h.average)
            .fold(0.0, f64::max);
    }
    m.hits
        .iter()
        .filter_map(|id| hits.iter().find(|h| &h.id == id))
        .map(|h| h.average)
        .sum()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponRow {
    pub key: String,
    pub refinement: u32,
    pub owned: bool,
    pub current: bool,
    pub value: f64,
    /// Value relative to the reference row (1.0 = 100 %).
    pub relative: f64,
    pub unmodelled: Vec<String>,
    /// Part of the value depends on conditions/stacks being met.
    pub conditional: bool,
}

/// Compares every weapon of the character's type (3★+, level 90), keeping the
/// artifacts. Refinement: owned copies at their best refinement; others at R1 for
/// 5★ and R5 for 3–4★ (community convention), always shown.
pub fn compare_weapons(
    gd: &GameData,
    ch: &Character,
    current: Option<&Weapon>,
    owned: &BTreeMap<String, u32>,
    artifacts: &[&Artifact],
    metric: &Metric,
    enemy: Enemy,
    a: Assumptions,
) -> Vec<WeaponRow> {
    let Some(cd) = gd.character(&ch.key) else {
        return vec![];
    };
    let mut rows: Vec<WeaponRow> = gd
        .weapons
        .iter()
        .filter(|(_, w)| w.weapon_type == cd.weapon_type && w.rarity >= 3)
        .map(|(key, w)| {
            let is_current = current.is_some_and(|c| &c.key == key);
            let refinement = if is_current {
                current.map(|c| c.refinement).unwrap_or(1)
            } else if let Some(r) = owned.get(key) {
                *r
            } else if w.rarity == 5 {
                1
            } else {
                5
            };
            let weapon = Weapon {
                key: key.clone(),
                level: 90,
                ascension: 6,
                refinement,
                lock: false,
                equipped_by: Some(ch.key.clone()),
            };
            let cs = combat_stats(gd, ch, Some(&weapon), artifacts, a);
            let hits = character_hits(gd, ch, &cs.stats, enemy);
            WeaponRow {
                key: key.clone(),
                refinement,
                owned: is_current || owned.contains_key(key),
                current: is_current,
                value: metric_value(&hits, metric),
                relative: 0.0,
                unmodelled: cs
                    .unmodelled
                    .into_iter()
                    .filter(|u| u.starts_with(&format!("{key}:")))
                    .collect(),
                conditional: is_conditional(weapon_buffs(key)),
            }
        })
        .collect();
    let reference = rows
        .iter()
        .find(|r| r.current)
        .map(|r| r.value)
        .unwrap_or_else(|| rows.iter().map(|r| r.value).fold(0.0, f64::max));
    for r in &mut rows {
        r.relative = if reference > 0.0 {
            r.value / reference
        } else {
            0.0
        };
    }
    rows.sort_by(|x, y| y.value.total_cmp(&x.value));
    rows
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetRow {
    pub set: String,
    pub current: bool,
    pub value: f64,
    pub relative: f64,
    pub unmodelled: Vec<String>,
    pub conditional: bool,
}

/// Compares 4-piece sets with the same artifact stats (only the set effects change),
/// the usual community method for set comparisons.
pub fn compare_sets(
    gd: &GameData,
    ch: &Character,
    weapon: Option<&Weapon>,
    artifacts: &[&Artifact],
    metric: &Metric,
    enemy: Enemy,
    a: Assumptions,
) -> Vec<SetRow> {
    let mut current_set: Option<String> = None;
    let mut counts: BTreeMap<&str, u8> = BTreeMap::new();
    for x in artifacts {
        *counts.entry(x.set_key.as_str()).or_default() += 1;
    }
    if let Some((s, n)) = counts.iter().max_by_key(|(_, n)| **n) {
        if *n >= 4 {
            current_set = Some(s.to_string());
        }
    }
    let mut rows: Vec<SetRow> = gd
        .artifact_sets
        .iter()
        .filter(|(_, s)| s.rarities.contains(&5) && s.set_bonus_counts.contains(&4))
        .map(|(key, _)| {
            let swapped: Vec<Artifact> = artifacts
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let mut y = (*x).clone();
                    if i < 4 {
                        y.set_key = key.clone();
                    }
                    y
                })
                .collect();
            let refs: Vec<&Artifact> = swapped.iter().collect();
            let cs = combat_stats(gd, ch, weapon, &refs, a);
            let hits = character_hits(gd, ch, &cs.stats, enemy);
            SetRow {
                set: key.clone(),
                current: current_set.as_deref() == Some(key),
                value: metric_value(&hits, metric),
                relative: 0.0,
                unmodelled: cs
                    .unmodelled
                    .into_iter()
                    .filter(|u| u.starts_with(&format!("{key}:")))
                    .collect(),
                conditional: is_conditional(set_buffs(key)),
            }
        })
        .collect();
    let reference = rows
        .iter()
        .find(|r| r.current)
        .map(|r| r.value)
        .unwrap_or_else(|| rows.iter().map(|r| r.value).fold(0.0, f64::max));
    for r in &mut rows {
        r.relative = if reference > 0.0 {
            r.value / reference
        } else {
            0.0
        };
    }
    rows.sort_by(|x, y| y.value.total_cmp(&x.value));
    rows
}

/// A buff an equipped item gives to teammates.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outgoing {
    /// "team" (everyone, the wearer already counted) or "others".
    pub scope: String,
    pub stat: String,
    pub value: f64,
    /// Weapon or set key.
    pub source: String,
    /// Non-stacking effect (same source key applies once per team).
    pub once: bool,
}

/// Team/others-scoped effects of a member's weapon and sets.
pub fn outgoing_equipment_buffs(
    gd: &GameData,
    ch: &Character,
    weapon: Option<&Weapon>,
    artifacts: &[&Artifact],
    a: Assumptions,
) -> Vec<Outgoing> {
    let element = gd
        .character(&ch.key)
        .and_then(|c| c.element)
        .map(|e| e.name());
    let mut out = Vec::new();
    if let Some(w) = weapon {
        if let Some(src) = weapon_buffs(&w.key) {
            for b in src
                .buffs
                .iter()
                .filter(|b| b.scope != "self" && !unused_stat(&b.stat))
            {
                let ctx = Ctx {
                    character: &ch.key,
                    refinement: w.refinement,
                    stacks: stack_override(&w.key),
                    owner: format!("{}/{}", ch.key, w.key),
                    pieces: 0,
                    element,
                    stat: &b.stat,
                    a,
                };
                if let Some(v) = eval(&b.value, &ctx).filter(|v| *v != 0.0) {
                    out.push(Outgoing {
                        scope: b.scope.clone(),
                        stat: b.stat.clone(),
                        value: v,
                        source: w.key.clone(),
                        once: b.once,
                    });
                }
            }
        }
    }
    let mut counts: BTreeMap<&str, u8> = BTreeMap::new();
    for x in artifacts {
        *counts.entry(x.set_key.as_str()).or_default() += 1;
    }
    for (set, n) in counts {
        let Some(src) = set_buffs(set) else { continue };
        for b in src
            .buffs
            .iter()
            .filter(|b| b.scope != "self" && !unused_stat(&b.stat))
        {
            let ctx = Ctx {
                character: &ch.key,
                refinement: 1,
                stacks: None,
                owner: format!("{}/{set}", ch.key),
                pieces: n,
                element,
                stat: &b.stat,
                a,
            };
            if let Some(v) = eval(&b.value, &ctx).filter(|v| *v != 0.0) {
                out.push(Outgoing {
                    scope: b.scope.clone(),
                    stat: b.stat.clone(),
                    value: v,
                    source: set.to_string(),
                    once: b.once,
                });
            }
        }
    }
    out
}

/// Re-sums contributions into totals.
pub fn resum(s: FinalStats) -> FinalStats {
    recompute(s)
}
