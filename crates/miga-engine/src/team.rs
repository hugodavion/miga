//! Layer 5: a team of up to four characters. Applies, under explicit assumptions:
//! each member's own passives/constellations, team buffs from characters
//! (`gamedata/char_buffs.json`), weapons and sets, elemental resonances, enemy
//! debuffs (RES/DEF), and an optional reaction per member.

use crate::combat::{Assumptions, CombatStats, combat_stats, outgoing_equipment_buffs, resum};
use crate::damage::{
    Enemy, HitContext, HitDamage, ReactionMode, character_hits_in, effective_talents, kits,
};
use crate::stats::{Contribution, FinalStats, Source};
use miga_account::model::{Artifact, Character, Weapon};
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(tag = "k", rename_all = "camelCase")]
pub enum CValue {
    Num {
        v: f64,
    },
    Scalar {
        talent: String,
        index: usize,
        #[serde(default)]
        neg: bool,
    },
    Talent {
        talent: String,
        row: Row,
    },
    Stat {
        of: String,
    },
    Prod {
        factors: Vec<CValue>,
    },
    Sum {
        terms: Vec<CValue>,
    },
    Min {
        a: Box<CValue>,
        b: Box<CValue>,
    },
    Max {
        a: Box<CValue>,
        b: Box<CValue>,
    },
    Cons {
        n: f64,
        inner: Box<CValue>,
    },
    Asc {
        n: f64,
        inner: Box<CValue>,
    },
    Cond {
        name: String,
        inner: Box<CValue>,
        /// For a list conditional (mutually exclusive states): the state this value
        /// belongs to, and all states in source order. Only one state can hold at a
        /// time: with conditions on, the last one (the strongest: e.g. 3 Void Rifts).
        #[serde(default)]
        opt: Option<String>,
        #[serde(default)]
        opts: Vec<String>,
    },
    Gate {
        name: String,
        inner: Box<CValue>,
    },
    StackCount {
        name: String,
        max: Option<u32>,
    },
    AtLeast {
        name: String,
        n: f64,
        max: Option<u32>,
        inner: Box<CValue>,
    },
    TargetEle {
        ele: String,
        inner: Box<CValue>,
    },
    TeamCount {
        ele: String,
        n: f64,
        #[serde(default)]
        eq: bool,
        inner: Box<CValue>,
    },
    IndexByCount {
        eles: Vec<String>,
        table: Vec<CValue>,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Row {
    pub talent: String,
    pub index: usize,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CharBuff {
    /// self, team, others, enemy
    pub scope: String,
    pub stat: String,
    pub value: CValue,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CharBuffSource {
    pub buffs: Vec<CharBuff>,
    #[serde(default)]
    pub unmodelled: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct CharBuffFile {
    characters: BTreeMap<String, CharBuffSource>,
}

#[derive(Deserialize)]
struct LimitedBuff {
    character: String,
    stat: String,
    reason: String,
}

/// Buffs limited to a number of triggers by the game: not applied (see the file).
fn limited_buff(character: &str, stat: &str) -> Option<&'static str> {
    #[derive(Deserialize)]
    struct F {
        buffs: Vec<LimitedBuff>,
    }
    static L: OnceLock<F> = OnceLock::new();
    L.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/manual/limited_buffs.json"))
            .expect("limited_buffs.json is valid")
    })
    .buffs
    .iter()
    .find(|b| b.character == character && b.stat == stat)
    .map(|b| b.reason.as_str())
}

pub fn char_buffs(key: &str) -> Option<&'static CharBuffSource> {
    static F: OnceLock<CharBuffFile> = OnceLock::new();
    F.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/char_buffs.json"))
            .expect("char_buffs.json is valid")
    })
    .characters
    .get(key)
}

#[derive(Debug, Clone, Deserialize)]
struct ResEffect {
    stat: String,
    value: f64,
    conditional: bool,
}

#[derive(Debug, Clone, Deserialize)]
struct Resonance {
    element: String,
    effects: Vec<ResEffect>,
}

#[derive(Deserialize)]
struct ResFile {
    resonances: BTreeMap<String, Resonance>,
}

fn resonances() -> &'static BTreeMap<String, Resonance> {
    static F: OnceLock<ResFile> = OnceLock::new();
    &F.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/manual/resonances.json"))
            .expect("resonances.json is valid")
    })
    .resonances
}

pub struct Member<'a> {
    pub ch: &'a Character,
    pub weapon: Option<&'a Weapon>,
    pub artifacts: Vec<&'a Artifact>,
    pub reaction: Option<ReactionMode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Received {
    /// Character, weapon, set or resonance key that gave the buff.
    pub from: String,
    pub stat: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberResult {
    pub key: String,
    pub stats: FinalStats,
    pub hits: Vec<HitDamage>,
    /// The same hits with this member's trigger-limited buffs applied (see
    /// `gamedata/manual/limited_buffs.json`). Only rotation steps that say which
    /// hits receive such a buff use these; empty when the member has none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub limited_hits: Vec<HitDamage>,
    pub received: Vec<Received>,
    pub reaction: Option<ReactionMode>,
    /// Needed by rotations: some summons last longer at a given constellation.
    pub constellation: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamResult {
    pub members: Vec<MemberResult>,
    pub resonances: Vec<String>,
    /// Enemy RES change per element and DEF reduction applied.
    pub res_change: BTreeMap<String, f64>,
    /// Who changes the enemy RES (stat = "<element>_enemyRes_").
    pub res_sources: Vec<Received>,
    pub unmodelled: Vec<String>,
    pub assumptions: Assumptions,
    pub enemy: Enemy,
}

struct EvalCtx<'a> {
    gd: &'a GameData,
    source: &'a Character,
    source_stats: &'a FinalStats,
    target_element: Option<&'a str>,
    team_elements: &'a [String],
    a: Assumptions,
}

fn scalar_of(gd: &GameData, key: &str, talent: &str, index: usize) -> Option<f64> {
    let v = gd.character(key)?.skill_params.get(talent)?.get(index)?;
    v.as_f64().or_else(|| v.as_array()?.first()?.as_f64())
}

fn eval(v: &CValue, c: &EvalCtx) -> Option<f64> {
    eval_raw(v, c).filter(|x| x.is_finite())
}

fn eval_raw(v: &CValue, c: &EvalCtx) -> Option<f64> {
    use CValue::*;
    Some(match v {
        Num { v } => *v,
        Scalar { talent, index, neg } => {
            let x = scalar_of(c.gd, &c.source.key, talent, *index)?;
            if *neg { -x } else { x }
        }
        Talent { talent, row } => {
            let levels = effective_talents(c.source, kits().get(&c.source.key));
            let lvl = levels.get(talent.as_str()).copied().unwrap_or(1).max(1) as usize;
            let r =
                c.gd.character(&c.source.key)?
                    .skill_params
                    .get(&row.talent)?
                    .get(row.index)?
                    .as_array()?;
            r.get(lvl - 1).or_else(|| r.last())?.as_f64()?
        }
        Stat { of } => {
            let s = c.source_stats;
            match of.as_str() {
                "base_atk" => s.base_atk,
                "base_hp" => s.base_hp,
                "base_def" => s.base_def,
                other => s
                    .totals
                    .get(other.trim_start_matches("final_"))
                    .copied()
                    .unwrap_or(0.0),
            }
        }
        Prod { factors } => {
            let mut p = 1.0;
            for f in factors {
                p *= eval_raw(f, c)?;
            }
            p
        }
        Sum { terms } => terms.iter().map(|t| eval_raw(t, c)).sum::<Option<f64>>()?,
        Min { a, b } => eval_raw(a, c)?.min(eval_raw(b, c)?),
        Max { a, b } => eval_raw(a, c)?.max(eval_raw(b, c)?),
        Cons { n, inner } => {
            if c.source.constellation as f64 >= *n {
                eval_raw(inner, c)?
            } else {
                0.0
            }
        }
        Asc { n, inner } => {
            if c.source.ascension as f64 >= *n {
                eval_raw(inner, c)?
            } else {
                0.0
            }
        }
        Cond {
            name,
            inner,
            opt,
            opts,
        } => {
            // Timeline state: 0 = off, 1 = on; for a list condition, the 1-based index
            // of the state that holds.
            let on = match crate::state::lookup(&c.source.key, name) {
                Some(v) if opt.is_some() => v >= 1.0 && opts.get(v as usize - 1) == opt.as_ref(),
                Some(v) => v != 0.0,
                None => c.a.conditions_on && (opt.is_none() || opts.last() == opt.as_ref()),
            };
            if on { eval_raw(inner, c)? } else { 0.0 }
        }
        Gate { inner, .. } => eval_raw(inner, c)?,
        // Unknown max (an expression upstream): unbounded here; the buff is expected
        // to cap it with a min(...). An uncapped result is rejected by `eval`.
        StackCount { name, max } => {
            if let Some(v) = crate::state::lookup(&c.source.key, name) {
                max.map(|m| v.min(m as f64)).unwrap_or(v)
            } else if c.a.max_stacks {
                max.map(|m| m as f64).unwrap_or(f64::INFINITY)
            } else {
                0.0
            }
        }
        AtLeast {
            name,
            n,
            max,
            inner,
        } => {
            let have = if let Some(v) = crate::state::lookup(&c.source.key, name) {
                v
            } else if c.a.max_stacks {
                max.unwrap_or(0) as f64
            } else {
                0.0
            };
            if have >= *n { eval_raw(inner, c)? } else { 0.0 }
        }
        TargetEle { ele, inner } => {
            if c.target_element == Some(ele.as_str()) {
                eval_raw(inner, c)?
            } else {
                0.0
            }
        }
        TeamCount { ele, n, eq, inner } => {
            let count = c.team_elements.iter().filter(|e| *e == ele).count() as f64;
            let ok = if *eq { count == *n } else { count >= *n };
            if ok { eval_raw(inner, c)? } else { 0.0 }
        }
        IndexByCount { eles, table } => {
            let count = c.team_elements.iter().filter(|e| eles.contains(e)).count();
            eval_raw(table.get(count.min(table.len().saturating_sub(1)))?, c)?
        }
    })
}

/// Evaluates a team. `members[0]` is not special: every member gets the buffs.
pub fn evaluate(gd: &GameData, members: &[Member], enemy: Enemy, a: Assumptions) -> TeamResult {
    let elements: Vec<String> = members
        .iter()
        .map(|m| {
            gd.character(&m.ch.key)
                .and_then(|c| c.element)
                .map(|e| e.name().to_string())
                .unwrap_or_default()
        })
        .collect();

    // 1. Each member alone, with own equipment.
    let own: Vec<CombatStats> = members
        .iter()
        .map(|m| combat_stats(gd, m.ch, m.weapon, &m.artifacts, a))
        .collect();
    let mut extra: Vec<Vec<Contribution>> = vec![Vec::new(); members.len()];
    let mut received: Vec<Vec<Received>> = vec![Vec::new(); members.len()];
    // Trigger-limited self buffs, kept apart: applied only to the hits a rotation marks.
    let mut limited: Vec<Vec<Contribution>> = vec![Vec::new(); members.len()];
    let mut unmodelled: Vec<String> = own.iter().flat_map(|c| c.unmodelled.clone()).collect();
    let mut res_change: BTreeMap<String, f64> = BTreeMap::new();
    let mut enemy_def_red = 0.0;
    let mut res_sources: Vec<Received> = Vec::new();

    let give = |extra: &mut Vec<Vec<Contribution>>,
                received: &mut Vec<Vec<Received>>,
                t: usize,
                from: &str,
                stat: &str,
                v: f64,
                source: Source| {
        extra[t].push(Contribution {
            source,
            stat: stat.to_string(),
            value: v,
        });
        received[t].push(Received {
            from: from.to_string(),
            stat: stat.to_string(),
            value: v,
        });
    };

    // 2. Character buffs (self, team, others, enemy).
    for (si, m) in members.iter().enumerate() {
        let Some(src) = char_buffs(&m.ch.key) else {
            continue;
        };
        unmodelled.extend(
            src.unmodelled
                .iter()
                .filter_map(|u| u.get("what").and_then(|w| w.as_str()))
                .map(|w| format!("{}: {w}", m.ch.key)),
        );
        for b in &src.buffs {
            let limited_now = crate::state::limited_active(&m.ch.key, &b.stat);
            if let Some(reason) = limited_buff(&m.ch.key, &b.stat).filter(|_| !limited_now) {
                unmodelled.push(format!("{}: {reason}", m.ch.key));
                if b.scope == "self" {
                    let ctx = EvalCtx {
                        gd,
                        source: m.ch,
                        source_stats: &own[si].stats,
                        target_element: Some(elements[si].as_str()),
                        team_elements: &elements,
                        a,
                    };
                    if let Some(v) = eval(&b.value, &ctx).filter(|v| *v != 0.0) {
                        limited[si].push(Contribution {
                            source: Source::Character,
                            stat: b.stat.clone(),
                            value: v,
                        });
                    }
                }
                continue;
            }
            let targets: Vec<usize> = match b.scope.as_str() {
                "self" => vec![si],
                "team" => (0..members.len()).collect(),
                "others" => (0..members.len()).filter(|t| *t != si).collect(),
                _ => vec![],
            };
            if b.scope == "enemy" {
                let ctx = EvalCtx {
                    gd,
                    source: m.ch,
                    source_stats: &own[si].stats,
                    target_element: None,
                    team_elements: &elements,
                    a,
                };
                if let Some(v) = eval(&b.value, &ctx) {
                    if let Some(ele) = b.stat.strip_suffix("_enemyRes_") {
                        *res_change.entry(ele.to_string()).or_default() += v;
                        res_sources.push(Received {
                            from: m.ch.key.clone(),
                            stat: b.stat.clone(),
                            value: v,
                        });
                    } else if b.stat == "enemyDefRed_" {
                        enemy_def_red += v;
                    }
                }
                continue;
            }
            for t in targets {
                let ctx = EvalCtx {
                    gd,
                    source: m.ch,
                    source_stats: &own[si].stats,
                    target_element: Some(elements[t].as_str()),
                    team_elements: &elements,
                    a,
                };
                if let Some(v) = eval(&b.value, &ctx).filter(|v| *v != 0.0) {
                    if let Some(ele) = b.stat.strip_suffix("_enemyRes_") {
                        *res_change.entry(ele.to_string()).or_default() += v;
                        continue;
                    }
                    give(
                        &mut extra,
                        &mut received,
                        t,
                        &m.ch.key,
                        &b.stat,
                        v,
                        Source::Character,
                    );
                }
            }
        }
    }

    // 3. Weapon and set effects shared with the team (non-stacking effects once).
    let mut once_seen: BTreeSet<(String, String)> = BTreeSet::new();
    for (si, m) in members.iter().enumerate() {
        for o in outgoing_equipment_buffs(gd, m.ch, m.weapon, &m.artifacts, a) {
            if o.once && !once_seen.insert((o.source.clone(), o.stat.clone())) {
                continue;
            }
            for t in 0..members.len() {
                // "team" effects are already counted on the wearer by combat_stats.
                if t == si {
                    continue;
                }
                if let Some(ele) = o.stat.strip_suffix("_enemyRes_") {
                    *res_change.entry(ele.to_string()).or_default() += o.value;
                    break;
                }
                give(
                    &mut extra,
                    &mut received,
                    t,
                    &o.source,
                    &o.stat,
                    o.value,
                    Source::WeaponPassive { refinement: 0 },
                );
            }
        }
    }

    // 4. Elemental resonances (4-member teams).
    let mut active_res = Vec::new();
    if members.len() == 4 {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for e in &elements {
            *counts.entry(e.as_str()).or_default() += 1;
        }
        for (key, r) in resonances() {
            if counts.get(r.element.as_str()).copied().unwrap_or(0) >= 2 {
                active_res.push(key.clone());
                for eff in &r.effects {
                    if eff.conditional && !a.conditions_on {
                        continue;
                    }
                    if let Some(ele) = eff.stat.strip_suffix("_enemyRes_") {
                        *res_change.entry(ele.to_string()).or_default() += eff.value;
                        res_sources.push(Received {
                            from: key.clone(),
                            stat: eff.stat.clone(),
                            value: eff.value,
                        });
                        continue;
                    }
                    for t in 0..members.len() {
                        give(
                            &mut extra,
                            &mut received,
                            t,
                            key,
                            &eff.stat,
                            eff.value,
                            Source::Baseline,
                        );
                    }
                }
            }
        }
    }

    // 5. Final stats and hits.
    let results = members
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut s = own[i].stats.clone();
            s.contributions.extend(extra[i].iter().cloned());
            let s = resum(s);
            let ctx = HitContext {
                enemy: Enemy {
                    def_reduction: enemy.def_reduction + enemy_def_red,
                    ..enemy
                },
                res_change: res_change.clone(),
                reaction: m.reaction,
            };
            let hits = character_hits_in(gd, m.ch, &s, &ctx);
            let limited_hits = if limited[i].is_empty() {
                Vec::new()
            } else {
                let mut l = s.clone();
                l.contributions.extend(limited[i].iter().cloned());
                character_hits_in(gd, m.ch, &resum(l), &ctx)
            };
            MemberResult {
                key: m.ch.key.clone(),
                stats: s,
                hits,
                limited_hits,
                constellation: m.ch.constellation,
                received: received[i].clone(),
                reaction: m.reaction,
            }
        })
        .collect();
    unmodelled.sort();
    unmodelled.dedup();
    TeamResult {
        members: results,
        resonances: active_res,
        res_change,
        res_sources,
        unmodelled,
        assumptions: a,
        enemy,
    }
}

/// What to compare for one member inside a team.
pub enum Swap<'a> {
    Weapon(&'a Weapon),
    /// 4-piece set key: the first four artifacts take this set.
    Set(&'a str),
}

/// Re-evaluates the team with one member's weapon or set swapped and returns that
/// member's hits (personal damage in the team context).
pub fn member_hits_with(
    gd: &GameData,
    members: &[Member],
    subject: usize,
    swap: Swap,
    enemy: Enemy,
    a: Assumptions,
) -> Vec<HitDamage> {
    let swapped_arts: Vec<Artifact>;
    let mut ms: Vec<Member> = members
        .iter()
        .map(|m| Member {
            ch: m.ch,
            weapon: m.weapon,
            artifacts: m.artifacts.clone(),
            reaction: m.reaction,
        })
        .collect();
    match swap {
        Swap::Weapon(w) => ms[subject].weapon = Some(w),
        Swap::Set(key) => {
            swapped_arts = members[subject]
                .artifacts
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let mut y = (*x).clone();
                    if i < 4 {
                        y.set_key = key.to_string();
                    }
                    y
                })
                .collect();
            ms[subject].artifacts = swapped_arts.iter().collect();
            return evaluate(gd, &ms, enemy, a)
                .members
                .swap_remove(subject)
                .hits;
        }
    }
    evaluate(gd, &ms, enemy, a)
        .members
        .swap_remove(subject)
        .hits
}

/// Localized resonance names (game text), keyed by resonance key.
pub fn resonance_name(key: &str, french: bool) -> Option<String> {
    #[derive(Deserialize)]
    struct N {
        en: String,
        fr: String,
    }
    #[derive(Deserialize)]
    struct F {
        names: BTreeMap<String, N>,
    }
    static NAMES: OnceLock<F> = OnceLock::new();
    let f = NAMES.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/manual/resonances.json"))
            .expect("resonances.json is valid")
    });
    f.names
        .get(key)
        .map(|n| if french { n.fr.clone() } else { n.en.clone() })
}

/// Full team re-evaluation with one member's weapon or set swapped.
pub fn evaluate_with_swap(
    gd: &GameData,
    members: &[Member],
    subject: usize,
    swap: Swap,
    enemy: Enemy,
    a: Assumptions,
) -> TeamResult {
    let swapped_arts: Vec<Artifact>;
    let mut ms: Vec<Member> = members
        .iter()
        .map(|m| Member {
            ch: m.ch,
            weapon: m.weapon,
            artifacts: m.artifacts.clone(),
            reaction: m.reaction,
        })
        .collect();
    match swap {
        Swap::Weapon(w) => ms[subject].weapon = Some(w),
        Swap::Set(key) => {
            swapped_arts = members[subject]
                .artifacts
                .iter()
                .enumerate()
                .map(|(i, x)| {
                    let mut y = (*x).clone();
                    if i < 4 {
                        y.set_key = key.to_string();
                    }
                    y
                })
                .collect();
            ms[subject].artifacts = swapped_arts.iter().collect();
            return evaluate(gd, &ms, enemy, a);
        }
    }
    evaluate(gd, &ms, enemy, a)
}
