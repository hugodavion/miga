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

/// Damage of a rotation for a team result (average damage per hit).
pub fn evaluate(team: &TeamResult, r: &Rotation) -> RotationResult {
    let mut per: BTreeMap<String, f64> =
        team.members.iter().map(|m| (m.key.clone(), 0.0)).collect();
    let mut missing = Vec::new();
    for s in &r.steps {
        let hit = team
            .members
            .iter()
            .find(|m| m.key == s.character)
            .and_then(|m| {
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
                    h.average * h.multi as f64 * s.count * s.factor.unwrap_or(1.0)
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
    }
}
