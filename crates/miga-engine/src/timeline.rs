//! Layer 7: timeline engine — the damage matrix, hit by hit.
//!
//! A timeline lists every damage instance at its frame (60 per second), plus the
//! windows during which each named condition holds (a buff's uptime, a stack count)
//! and the trigger-limited buffs (N triggers, at most one per ICD). Each instance is
//! evaluated with exactly the state active at its frame, by the same formulas as
//! the rest of the engine (see `state`). This is the method of frame-based
//! community simulators: buffs only touch the hits they cover.
//!
//! Expected values: CRIT is counted as its expectation (average), as community
//! calculators do. Conditions a timeline does not name use the global assumptions
//! and are listed in `Matrix::assumed`.

use crate::combat::Assumptions;
use crate::damage::{Enemy, kits};
use crate::state::{State, take_fallbacks, with_state};
use crate::team::{Member, TeamResult, evaluate as team_evaluate};
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One damage instance.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TimedHit {
    pub frame: f64,
    pub character: String,
    /// Kit hit id; one instance of it (a "×2" attack is two timed hits).
    pub hit: String,
    /// Game multiplier on this instance (e.g. Salon Members' 140 %).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factor: Option<f64>,
}

/// A named condition holding `value` on frames [start, end).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    /// Character key, or "Wearer/ItemKey" for weapon and set effects.
    pub owner: String,
    pub cond: String,
    pub start: f64,
    pub end: f64,
    /// 1 for an on/off condition, the stack count, or the 1-based state index of a
    /// list condition.
    #[serde(default = "one")]
    pub value: f64,
    /// Inside the window the value is the global assumption (e.g. Fanfare at its
    /// maximum while its build-up is not modelled); outside it, off.
    #[serde(default)]
    pub assumed: bool,
    /// Only the character on the field benefits (e.g. standing in a field).
    #[serde(default)]
    pub active_only: bool,
}

fn one() -> f64 {
    1.0
}

/// A buff limited to `triggers` hits of its owner (at most one per `icd_frames`),
/// available on frames [start, end), on hits whose move is in `moves`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TriggerBuff {
    pub owner: String,
    pub stat: String,
    pub start: f64,
    pub end: f64,
    pub triggers: u32,
    pub icd_frames: f64,
    pub moves: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub duration_frames: f64,
    pub hits: Vec<TimedHit>,
    #[serde(default)]
    pub windows: Vec<Window>,
    #[serde(default)]
    pub trigger_buffs: Vec<TriggerBuff>,
    /// Conditions ruled by this timeline even without any window (then off).
    #[serde(default)]
    pub declared: Vec<(String, String)>,
    /// Who is on the field, frame spans [start, end).
    #[serde(default)]
    pub active: Vec<ActiveSpan>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ActiveSpan {
    pub character: String,
    pub start: f64,
    pub end: f64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatrixRow {
    pub frame: f64,
    pub character: String,
    pub hit: String,
    pub damage: f64,
    /// Conditions and trigger buffs active on this instance ("owner:cond=value").
    pub active: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Matrix {
    pub rows: Vec<MatrixRow>,
    pub total: f64,
    pub dps: f64,
    pub per_character: BTreeMap<String, f64>,
    /// Instances whose hit does not exist for that character.
    pub missing: Vec<TimedHit>,
    /// Conditions met but not named by the timeline (global assumption used).
    pub assumed: Vec<String>,
    /// Distinct combat states evaluated.
    pub states: usize,
}

fn move_of(character: &str, hit: &str) -> Option<&'static str> {
    kits()
        .get(character)?
        .hits
        .iter()
        .find(|h| h.id == hit)
        .map(|h| h.move_.as_str())
}

/// Evaluates every instance of the timeline with the state active at its frame.
pub fn evaluate(
    gd: &GameData,
    members: &[Member],
    enemy: Enemy,
    a: Assumptions,
    tl: &Timeline,
) -> Matrix {
    let mut order: Vec<usize> = (0..tl.hits.len()).collect();
    order.sort_by(|x, y| tl.hits[*x].frame.total_cmp(&tl.hits[*y].frame));

    // Trigger bookkeeping: remaining triggers and last trigger frame per buff.
    let mut left: Vec<u32> = tl.trigger_buffs.iter().map(|t| t.triggers).collect();
    let mut last: Vec<Option<f64>> = vec![None; tl.trigger_buffs.len()];

    let declared: BTreeSet<(String, String)> = tl
        .windows
        .iter()
        .map(|w| (w.owner.clone(), w.cond.clone()))
        .chain(tl.declared.iter().cloned())
        .collect();
    let is_active = |c: &str, f: f64| {
        tl.active
            .iter()
            .any(|a| a.character == c && a.start <= f && f < a.end)
    };
    let mut cache: BTreeMap<String, TeamResult> = BTreeMap::new();
    let mut assumed: BTreeSet<(String, String)> = BTreeSet::new();
    let mut rows = Vec::with_capacity(order.len());
    let mut per: BTreeMap<String, f64> = members.iter().map(|m| (m.ch.key.clone(), 0.0)).collect();
    let mut missing = Vec::new();

    for i in order {
        let h = &tl.hits[i];
        // A condition the timeline declares is off outside its windows.
        let mut st = State {
            values: declared.iter().map(|k| (k.clone(), 0.0)).collect(),
            ..State::default()
        };
        let mut active = Vec::new();
        for w in tl
            .windows
            .iter()
            .filter(|w| w.start <= h.frame && h.frame < w.end)
            .filter(|w| !w.active_only || is_active(&h.character, h.frame))
        {
            let key = (w.owner.clone(), w.cond.clone());
            if w.assumed {
                // Let the condition fall back to the global assumption.
                st.values.remove(&key);
                active.push(format!("{}:{} (assumed)", w.owner, w.cond));
                continue;
            }
            // Overlapping windows of one condition: the latest one wins.
            st.values.insert(key, w.value);
        }
        for ((o, c), v) in st.values.iter().filter(|(_, v)| **v != 0.0) {
            active.push(format!("{o}:{c}={v}"));
        }
        let mv = move_of(&h.character, &h.hit);
        for (k, t) in tl.trigger_buffs.iter().enumerate() {
            let usable = t.owner == h.character
                && t.start <= h.frame
                && h.frame < t.end
                && left[k] > 0
                && mv.is_some_and(|m| t.moves.iter().any(|x| x == m))
                && last[k].is_none_or(|l| h.frame - l >= t.icd_frames);
            if usable {
                left[k] -= 1;
                last[k] = Some(h.frame);
                st.limited_on.insert((t.owner.clone(), t.stat.clone()));
                active.push(format!(
                    "{}:{} ({}/{})",
                    t.owner,
                    t.stat,
                    t.triggers - left[k],
                    t.triggers
                ));
            }
        }
        let sig = st.signature();
        if !cache.contains_key(&sig) {
            let r = with_state(&st, || team_evaluate(gd, members, enemy, a));
            assumed.extend(take_fallbacks());
            cache.insert(sig.clone(), r);
        }
        let r = &cache[&sig];
        let dmg = r
            .members
            .iter()
            .find(|m| m.key == h.character)
            .and_then(|m| m.hits.iter().find(|x| x.id == h.hit))
            .map(|x| x.average * h.factor.unwrap_or(1.0));
        match dmg {
            Some(d) => {
                *per.entry(h.character.clone()).or_default() += d;
                rows.push(MatrixRow {
                    frame: h.frame,
                    character: h.character.clone(),
                    hit: h.hit.clone(),
                    damage: d,
                    active,
                });
            }
            None => missing.push(h.clone()),
        }
    }
    let total: f64 = per.values().sum();
    Matrix {
        rows,
        total,
        dps: if tl.duration_frames > 0.0 {
            total / (tl.duration_frames / 60.0)
        } else {
            0.0
        },
        per_character: per,
        missing,
        assumed: assumed
            .into_iter()
            .map(|(o, c)| format!("{o}:{c}"))
            .collect(),
        states: cache.len(),
    }
}
