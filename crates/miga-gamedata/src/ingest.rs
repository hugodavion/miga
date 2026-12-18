//! Pure transform from Genshin Optimizer generated data (MIT) to the M.I.G.A. schema.
//!
//! No network access here: the caller supplies the upstream documents. This keeps the
//! transform testable and reusable by both the development CLI and, later, the in-app
//! "update data" button.

use crate::schema::*;
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};

/// GOOD keys of the playable Traveler elements, and the GO skill-param key used for each.
pub const TRAVELER_ELEMENTS: [(&str, Element); 7] = [
    ("TravelerAnemo", Element::Anemo),
    ("TravelerGeo", Element::Geo),
    ("TravelerElectro", Element::Electro),
    ("TravelerDendro", Element::Dendro),
    ("TravelerHydro", Element::Hydro),
    ("TravelerPyro", Element::Pyro),
    ("TravelerCryo", Element::Cryo),
];

/// Upstream documents needed by the transform.
pub struct GoSource<'a> {
    /// `libs/gi/stats/src/allStat_gen.json`
    pub all_stat: &'a Value,
    /// `libs/gi/dm-localization/assets/locales/{en,fr}/{char,weapon,artifact}Names_gen.json`
    pub names_en: NameTables<'a>,
    pub names_fr: NameTables<'a>,
}

pub struct NameTables<'a> {
    pub characters: &'a Value,
    pub weapons: &'a Value,
    pub artifacts: &'a Value,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestReport {
    /// Present upstream but absent from `released.json`: held back pending review.
    pub held_back: Vec<String>,
    /// Listed in `released.json` but absent upstream.
    pub missing_upstream: Vec<String>,
    pub missing_names: Vec<String>,
    pub notes: Vec<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    #[error("upstream format changed: {0}")]
    Format(String),
}

fn fmt_err(msg: impl Into<String>) -> IngestError {
    IngestError::Format(msg.into())
}

fn obj<'a>(v: &'a Value, path: &str) -> Result<&'a Map<String, Value>, IngestError> {
    let mut cur = v;
    for part in path.split('.') {
        cur = cur
            .get(part)
            .ok_or_else(|| fmt_err(format!("missing `{path}`")))?;
    }
    cur.as_object()
        .ok_or_else(|| fmt_err(format!("`{path}` is not an object")))
}

fn f64s(v: &Value) -> Vec<f64> {
    v.as_array()
        .map(|a| a.iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect())
        .unwrap_or_default()
}

fn curves(m: &Map<String, Value>) -> BTreeMap<String, Vec<f64>> {
    m.iter().map(|(k, v)| (k.clone(), f64s(v))).collect()
}

fn name(table: &Value, key: &str) -> Option<String> {
    table.get(key).and_then(|v| v.as_str()).map(str::to_string)
}

/// Runs the transform. With `released = None` every upstream entry is kept
/// (bootstrap mode, used once to seed `released.json`, then reviewed by hand).
pub fn from_genshin_optimizer(
    src: &GoSource,
    released: Option<&Released>,
    meta: Meta,
) -> Result<(GameData, IngestReport), IngestError> {
    let mut report = IngestReport::default();
    let all = src.all_stat;

    let char_data = obj(all, "char.data")?;
    let skill_params = obj(all, "char.skillParam")?;
    let mut characters = BTreeMap::new();

    for (key, c) in char_data {
        let weapon_type = c
            .get("weaponType")
            .and_then(|v| v.as_str())
            .and_then(WeaponType::parse)
            .ok_or_else(|| fmt_err(format!("character {key}: weaponType")))?;
        let rarity = c.get("rarity").and_then(|v| v.as_u64()).unwrap_or(0) as u8;

        if key == "Traveler" {
            // One entry per element, sharing base stats; names are our own labels.
            let (en_m, en_f) = (
                name(src.names_en.characters, "TravelerM"),
                name(src.names_en.characters, "TravelerF"),
            );
            if en_m.is_none() || en_f.is_none() {
                report.missing_names.push("TravelerM/TravelerF".into());
            }
            for (good_key, ele) in TRAVELER_ELEMENTS {
                let m = skill_params.get(&format!("{good_key}M"));
                let f = skill_params.get(&format!("{good_key}F"));
                if f.or(m).is_none() {
                    report
                        .notes
                        .push(format!("{good_key}: no skill params upstream, skipped"));
                    continue;
                }
                let label = |l: &str| {
                    let e = ele.name();
                    let e = format!("{}{}", e[..1].to_uppercase(), &e[1..]);
                    if l == "fr" {
                        format!("Voyageur ({e})")
                    } else {
                        format!("Traveler ({e})")
                    }
                };
                characters.insert(
                    good_key.to_string(),
                    CharacterData {
                        element: Some(ele),
                        weapon_type,
                        rarity,
                        names: Names {
                            en: label("en"),
                            fr: label("fr"),
                        },
                    },
                );
            }
            continue;
        }

        let element = c
            .get("ele")
            .and_then(|v| v.as_str())
            .and_then(Element::parse);
        if element.is_none() {
            report.notes.push(format!("{key}: no element upstream"));
        }
        let names = Names {
            en: name(src.names_en.characters, key).unwrap_or_else(|| {
                report.missing_names.push(format!("character {key} (en)"));
                key.clone()
            }),
            fr: name(src.names_fr.characters, key).unwrap_or_else(|| {
                report.missing_names.push(format!("character {key} (fr)"));
                key.clone()
            }),
        };
        characters.insert(
            key.clone(),
            CharacterData {
                element,
                weapon_type,
                rarity,
                names,
            },
        );
    }

    let mut weapons = BTreeMap::new();
    for (key, w) in obj(all, "weapon.data")? {
        let weapon_type = w
            .get("weaponType")
            .and_then(|v| v.as_str())
            .and_then(WeaponType::parse)
            .ok_or_else(|| fmt_err(format!("weapon {key}: weaponType")))?;
        weapons.insert(
            key.clone(),
            WeaponData {
                weapon_type,
                rarity: w.get("rarity").and_then(|v| v.as_u64()).unwrap_or(0) as u8,
                names: Names {
                    en: name(src.names_en.weapons, key).unwrap_or_else(|| {
                        report.missing_names.push(format!("weapon {key} (en)"));
                        key.clone()
                    }),
                    fr: name(src.names_fr.weapons, key).unwrap_or_else(|| {
                        report.missing_names.push(format!("weapon {key} (fr)"));
                        key.clone()
                    }),
                },
            },
        );
    }

    let mut artifact_sets = BTreeMap::new();
    for (key, set) in obj(all, "art.data")? {
        let mut set_num: Vec<u32> = set
            .get("setNum")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|n| n.as_u64().map(|n| n as u32))
                    .collect()
            })
            .unwrap_or_default();
        set_num.sort_unstable();
        if set_num.is_empty() {
            report
                .notes
                .push(format!("artifact set {key}: no setNum upstream"));
        }
        artifact_sets.insert(
            key.clone(),
            ArtifactSetData {
                set_num,
                names: Names {
                    en: name(src.names_en.artifacts, key).unwrap_or_else(|| {
                        report
                            .missing_names
                            .push(format!("artifact set {key} (en)"));
                        key.clone()
                    }),
                    fr: name(src.names_fr.artifacts, key).unwrap_or_else(|| {
                        report
                            .missing_names
                            .push(format!("artifact set {key} (fr)"));
                        key.clone()
                    }),
                },
            },
        );
    }

    let by_rarity =
        |path: &str| -> Result<BTreeMap<String, BTreeMap<String, Vec<f64>>>, IngestError> {
            Ok(obj(all, path)?
                .iter()
                .map(|(r, m)| (r.clone(), m.as_object().map(curves).unwrap_or_default()))
                .collect())
        };

    let mut data = GameData {
        meta,
        characters,
        weapons,
        artifact_sets,
        artifact_main: by_rarity("art.main")?,
    };

    if let Some(r) = released {
        filter(
            &mut data.characters,
            &r.characters,
            "character",
            &mut report,
        );
        filter(&mut data.weapons, &r.weapons, "weapon", &mut report);
        filter(
            &mut data.artifact_sets,
            &r.artifact_sets,
            "artifact set",
            &mut report,
        );
    }
    Ok((data, report))
}

fn filter<T>(
    map: &mut BTreeMap<String, T>,
    allowed: &[String],
    kind: &str,
    report: &mut IngestReport,
) {
    let allowed: BTreeSet<&str> = allowed.iter().map(String::as_str).collect();
    let upstream: Vec<String> = map.keys().cloned().collect();
    for k in &upstream {
        if !allowed.contains(k.as_str()) {
            map.remove(k);
            report.held_back.push(format!("{kind} {k}"));
        }
    }
    for k in allowed {
        if !map.contains_key(k) {
            report.missing_upstream.push(format!("{kind} {k}"));
        }
    }
}

/// Builds a `released.json` seed listing every key of `data`.
pub fn released_seed(data: &GameData, note: &str) -> Released {
    Released {
        note: note.to_string(),
        characters: data.characters.keys().cloned().collect(),
        weapons: data.weapons.keys().cloned().collect(),
        artifact_sets: data.artifact_sets.keys().cloned().collect(),
        evidence: BTreeMap::new(),
        held_back: BTreeMap::new(),
    }
}

/// Differences between two data sets, for review after each ingestion.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffReport {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
}

impl DiffReport {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty()
    }
}

/// True when two data sets hold the same game data. Which upstream commit they were
/// read at, and when, are provenance, not data: an ingestion that only moves those
/// is not worth a change. The game version and every table (including the artifact
/// main-stat values, which `diff` does not list) do count.
pub fn same_content(a: &GameData, b: &GameData) -> bool {
    fn data_only(d: &GameData) -> serde_json::Value {
        let mut v = serde_json::to_value(d).expect("game data serialises");
        if let Some(meta) = v.get_mut("meta").and_then(|m| m.as_object_mut()) {
            meta.remove("ingestedAt");
            if let Some(src) = meta.get_mut("source").and_then(|s| s.as_object_mut()) {
                src.remove("commit");
                src.remove("commitDate");
            }
        }
        v
    }
    data_only(a) == data_only(b)
}

pub fn diff(old: &GameData, new: &GameData) -> DiffReport {
    let mut d = DiffReport::default();
    diff_map(&old.characters, &new.characters, "character", &mut d);
    diff_map(&old.weapons, &new.weapons, "weapon", &mut d);
    diff_map(
        &old.artifact_sets,
        &new.artifact_sets,
        "artifact set",
        &mut d,
    );
    d
}

fn diff_map<T: Serialize>(
    old: &BTreeMap<String, T>,
    new: &BTreeMap<String, T>,
    kind: &str,
    d: &mut DiffReport,
) {
    for (k, v) in new {
        match old.get(k) {
            None => d.added.push(format!("{kind} {k}")),
            Some(o) if serde_json::to_value(o).ok() != serde_json::to_value(v).ok() => {
                d.changed.push(format!("{kind} {k}"))
            }
            _ => {}
        }
    }
    for k in old.keys() {
        if !new.contains_key(k) {
            d.removed.push(format!("{kind} {k}"));
        }
    }
}
