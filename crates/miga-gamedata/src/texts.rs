//! Localized game texts (talents, passives, constellations, weapon passives, set
//! effects), one file per language: `gamedata/texts/<lang>.json`.
//!
//! Text keeps a small whitelist of inline tags from the source (`<strong>`, and one
//! tag per element such as `<pyro>`) so the UI can colour it; the UI must escape
//! everything else.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const TALENT_KEYS: [&str; 12] = [
    "auto",
    "skill",
    "burst",
    "passive1",
    "passive2",
    "passive3",
    "constellation1",
    "constellation2",
    "constellation3",
    "constellation4",
    "constellation5",
    "constellation6",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Texts {
    pub lang: String,
    pub characters: BTreeMap<String, CharacterText>,
    pub weapons: BTreeMap<String, WeaponText>,
    pub artifact_sets: BTreeMap<String, SetText>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterText {
    pub title: String,
    pub description: String,
    pub constellation_name: String,
    /// Keyed by [`TALENT_KEYS`].
    pub talents: BTreeMap<String, TalentText>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TalentText {
    pub name: String,
    /// Paragraphs, in game order.
    pub lines: Vec<String>,
    /// Labels of the talent scaling rows (index-aligned with the upstream table
    /// layout); only trailing blank labels are dropped.
    pub params: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponText {
    pub description: String,
    pub passive_name: String,
    /// Passive text per refinement: index 0 = R1 … index 4 = R5.
    pub passive_by_refinement: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetText {
    /// Piece count → effect text.
    pub effects: BTreeMap<String, String>,
    /// Slot → piece name.
    pub pieces: BTreeMap<String, String>,
}

/// Flattens the upstream nested text layout (strings, arrays, objects with numeric or
/// named keys, in document order) into paragraphs.
pub fn flatten(v: &Value) -> Vec<String> {
    let mut out = Vec::new();
    walk(v, &mut out);
    out.into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s != "<br/>")
        .collect()
}

fn walk(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => {
            // Arrays hold fragments of one paragraph (e.g. split around a value).
            let mut joined = String::new();
            for x in a {
                let mut inner = Vec::new();
                walk(x, &mut inner);
                joined.push_str(&inner.join(" "));
            }
            out.push(joined);
        }
        Value::Object(m) => m.values().for_each(|x| walk(x, out)),
        _ => {}
    }
}

fn text(v: Option<&Value>) -> String {
    v.map(flatten).unwrap_or_default().join("\n")
}

/// Transform for one character file (`char_<Key>_gen.json`).
pub fn character_text(v: &Value) -> CharacterText {
    let mut talents = BTreeMap::new();
    for key in TALENT_KEYS {
        let Some(t) = v.get(key) else { continue };
        let mut lines = Vec::new();
        for field in ["description", "fields"] {
            if let Some(x) = t.get(field) {
                lines.extend(flatten(x));
            }
        }
        let mut params: Vec<String> = t
            .get("skillParams")
            .and_then(|p| p.as_object())
            .map(|m| {
                m.values()
                    .map(|x| x.as_str().unwrap_or_default().to_string())
                    .collect()
            })
            .unwrap_or_default();
        // Keep positions (labels align with upstream rows); drop only trailing blanks.
        while params.last().is_some_and(|s| s.is_empty()) {
            params.pop();
        }
        talents.insert(
            key.to_string(),
            TalentText {
                name: t
                    .get("name")
                    .and_then(|x| x.as_str())
                    .unwrap_or_default()
                    .to_string(),
                lines,
                params,
            },
        );
    }
    CharacterText {
        title: text(v.get("title")),
        description: text(v.get("description")),
        constellation_name: text(v.get("constellationName")),
        talents,
    }
}

/// Transform for one weapon file (`weapon_<Key>_gen.json`).
pub fn weapon_text(v: &Value) -> WeaponText {
    let passive_by_refinement = v
        .get("passiveDescription")
        .and_then(|p| p.as_object())
        .map(|m| m.values().map(|r| flatten(r).join("\n")).collect())
        .unwrap_or_default();
    WeaponText {
        description: text(v.get("description")),
        passive_name: text(v.get("passiveName")),
        passive_by_refinement,
    }
}

/// Transform for one artifact set file (`artifact_<Key>_gen.json`).
pub fn set_text(v: &Value) -> SetText {
    let effects = v
        .get("setEffects")
        .and_then(|e| e.as_object())
        .map(|m| {
            m.iter()
                .map(|(k, x)| (k.clone(), flatten(x).join("\n")))
                .collect()
        })
        .unwrap_or_default();
    let pieces = v
        .get("pieces")
        .and_then(|e| e.as_object())
        .map(|m| {
            m.iter()
                .filter_map(|(slot, p)| Some((slot.clone(), p.get("name")?.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default();
    SetText { effects, pieces }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn flatten_keeps_order_and_joins_arrays() {
        let v = json!({"0": "A", "1": "<br/>", "2": ["B ", {"0": "C"}], "fields": {"z": "D", "a": "E"}});
        assert_eq!(flatten(&v), vec!["A", "B C", "D", "E"]);
    }

    #[test]
    fn weapon_refinements_are_ordered() {
        let v =
            json!({"passiveName": "P", "passiveDescription": {"0": {"0": "r1"}, "1": {"0": "r2"}}});
        let t = weapon_text(&v);
        assert_eq!(t.passive_by_refinement, vec!["r1", "r2"]);
    }
}
