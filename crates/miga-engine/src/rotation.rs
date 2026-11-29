//! Layer 6: rotations → damage per second (team and personal).
//!
//! A rotation is a list of (character, hit, count) over a duration. Only two kinds
//! exist: sourced (a named community source with a link and a date, from
//! `gamedata/rotations.json`) and the player's own. The engine never generates a
//! rotation: without one of these, a team has per-hit damage but no DPS.

use crate::team::TeamResult;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub character: String,
    pub hit: String,
    /// Times the attack is used over the rotation; may be an average (e.g. an
    /// off-field summon attacking every 3.2 s over 21 s: 21 / 3.2).
    pub count: f64,
    /// These hits receive the character's trigger-limited buff (e.g. the first 10
    /// Normal Attack hits after Skirk's Havoc: Extinction). The rotation's source
    /// note must say how the hits were counted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub limited: bool,
    /// Multiplier on the whole hit set by the game (e.g. Furina's Salon Members deal
    /// 110–140 % of their DMG when consuming party HP). The note gives the rule and
    /// the assumption; exact as long as the hit has no flat additive DMG bonus.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub factor: Option<f64>,
    /// Off-field hits of a sourced summon (`gamedata/manual/mechanics.json`, key
    /// "Character.summon"): the engine computes `count` from its timings, the
    /// rotation duration, the number of casts and the constellation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    /// Casts of that summon per rotation (default 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casts: Option<f64>,
    /// Where the count comes from, when it is not a player input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<Localized>,
}

/// A short explanation in both UI languages (official game names only).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Localized {
    pub fr: String,
    pub en: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum RotationKind {
    /// From a named community source (guide, video, config).
    Sourced,
    /// Entered by the player.
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SourceRef {
    pub title: String,
    pub url: Option<String>,
    pub date: Option<String>,
    /// The published notation, copied as written (e.g. "Furina ED Q > …").
    #[serde(default)]
    pub notation: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rotation {
    pub kind: RotationKind,
    /// Seconds.
    pub duration: f64,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub source: Option<SourceRef>,
    /// Damage that the rotation produces but that cannot be counted yet (for
    /// example off-field summons whose number of hits the source does not give).
    /// A non-empty list makes the DPS a partial figure.
    #[serde(default)]
    pub not_counted: Vec<Localized>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RotationResult {
    pub total: f64,
    pub dps: f64,
    /// Damage per character over the rotation.
    pub per_character: BTreeMap<String, f64>,
    /// Steps whose hit does not exist for that character (ignored).
    pub missing: Vec<Step>,
    /// Count used for each step, in order (computed for summon steps).
    pub step_counts: Vec<f64>,
}

/// Sourced community rotations shipped with the app (`gamedata/rotations.json`).
#[derive(Debug, Clone, Deserialize)]
pub struct SourcedRotation {
    /// Team members (any order).
    pub team: Vec<String>,
    pub rotation: Rotation,
}

pub fn sourced_rotations() -> &'static [SourcedRotation] {
    #[derive(Deserialize)]
    struct F {
        rotations: Vec<SourcedRotation>,
    }
    static R: std::sync::OnceLock<F> = std::sync::OnceLock::new();
    &R.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/rotations.json"))
            .expect("rotations.json is valid")
    })
    .rotations
}

/// The sourced rotation for exactly this team, if one exists.
pub fn sourced_for(team: &[String]) -> Option<&'static Rotation> {
    let mut want = team.to_vec();
    want.sort();
    sourced_rotations()
        .iter()
        .find(|s| {
            let mut t = s.team.clone();
            t.sort();
            t == want
        })
        .map(|s| &s.rotation)
}

/// Timings of one summon's hit (frames at 60 per second from the cast).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummonHit {
    #[serde(default)]
    pub first_hit_frame: Option<f64>,
    #[serde(default)]
    pub interval_frames: Option<f64>,
    #[serde(default)]
    pub max_hits: Option<u32>,
    /// Explicit hit frames, when the interval is not regular.
    #[serde(default)]
    pub hit_frames: Vec<f64>,
    /// Overrides from a constellation on (key = constellation number).
    #[serde(default)]
    pub cons: BTreeMap<String, ConsOverride>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsOverride {
    pub max_hits: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Summon {
    pub character: String,
    /// "skill" or "burst".
    pub cast: String,
    pub name: Localized,
    /// A new cast removes the previous summon.
    pub replaced_on_recast: bool,
    #[serde(default)]
    pub duration_frames: Option<f64>,
    pub hits: BTreeMap<String, SummonHit>,
    pub source: String,
    pub file: String,
}

/// Sourced summons and fields, keyed "Character.summon".
pub fn summons() -> &'static BTreeMap<String, Summon> {
    #[derive(Deserialize)]
    struct F {
        summons: BTreeMap<String, Summon>,
    }
    static S: std::sync::OnceLock<F> = std::sync::OnceLock::new();
    &S.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/manual/mechanics.json"))
            .expect("mechanics.json is valid")
    })
    .summons
}

/// Hits of one cast that land before `window` frames (when the next cast removes the
/// summon) and within the summon's duration and hit cap.
pub fn hits_per_cast(s: &Summon, h: &SummonHit, constellation: u32, window: Option<f64>) -> u32 {
    let mut max = h.max_hits;
    for (c, o) in &h.cons {
        if c.parse::<u32>().is_ok_and(|c| constellation >= c) && o.max_hits.is_some() {
            max = o.max_hits;
        }
    }
    let end = match (window, s.duration_frames) {
        (Some(w), Some(d)) => w.min(d),
        (Some(w), None) => w,
        (None, Some(d)) => d,
        (None, None) => f64::INFINITY,
    };
    let mut n = 0u32;
    loop {
        if max.is_some_and(|m| n >= m) {
            break;
        }
        let frame = if !h.hit_frames.is_empty() {
            match h.hit_frames.get(n as usize) {
                Some(f) => *f,
                None => break,
            }
        } else {
            match (h.first_hit_frame, h.interval_frames) {
                (Some(f), Some(i)) if i > 0.0 => f + (i * n as f64).ceil(),
                _ => break,
            }
        };
        if frame >= end {
            break;
        }
        n += 1;
    }
    n
}

/// Number of hits of a summon step over a rotation of `duration` seconds.
pub fn summon_count(
    from: &str,
    hit: &str,
    duration: f64,
    casts: f64,
    constellation: u32,
) -> Option<f64> {
    let s = summons().get(from)?;
    let h = s.hits.get(hit)?;
    let casts = if casts > 0.0 { casts } else { 1.0 };
    let window = s.replaced_on_recast.then(|| duration * 60.0 / casts);
    Some(casts * hits_per_cast(s, h, constellation, window) as f64)
}

/// Damage of a rotation for a team result (average damage per hit).
pub fn evaluate(team: &TeamResult, r: &Rotation) -> RotationResult {
    let mut per: BTreeMap<String, f64> =
        team.members.iter().map(|m| (m.key.clone(), 0.0)).collect();
    let mut missing = Vec::new();
    let mut step_counts = Vec::with_capacity(r.steps.len());
    for s in &r.steps {
        let member = team.members.iter().find(|m| m.key == s.character);
        let count = match (&s.from, member) {
            (Some(from), Some(m)) => summon_count(
                from,
                &s.hit,
                r.duration,
                s.casts.unwrap_or(1.0),
                m.constellation,
            )
            .unwrap_or(s.count),
            _ => s.count,
        };
        step_counts.push(count);
        let hit = member.and_then(|m| {
            let list = if s.limited && !m.limited_hits.is_empty() {
                &m.limited_hits
            } else {
                &m.hits
            };
            list.iter().find(|h| h.id == s.hit)
        });
        match hit {
            Some(h) => {
                *per.entry(s.character.clone()).or_default() +=
                    h.average * h.multi as f64 * count * s.factor.unwrap_or(1.0)
            }
            None => missing.push(s.clone()),
        }
    }
    let total: f64 = per.values().sum();
    RotationResult {
        total,
        dps: if r.duration > 0.0 {
            total / r.duration
        } else {
            0.0
        },
        per_character: per,
        missing,
        step_counts,
    }
}
