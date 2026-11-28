//! GOOD/Leyline import: parse, validate, normalize.
//!
//! Import never fails on recoverable inconsistencies: it repairs what it can and reports
//! every repair as an [`ImportWarning`] so the UI can show it. It only fails when the
//! file is not a GOOD document at all.

use crate::good::{GoodArtifact, GoodFile, GoodSubstat};
use crate::model::*;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Highest GOOD format version this importer was written against.
pub const SUPPORTED_GOOD_VERSION: u32 = 3;

/// Key used by GOOD in `location` fields for the Traveler, whatever the element.
const TRAVELER_LOCATION: &str = "Traveler";

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not a GOOD document (format = {0:?})")]
    NotGood(String),
}

/// A recoverable problem found during import. Never contains personal data.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum ImportWarning {
    NewerFormatVersion {
        version: u32,
    },
    DuplicateCharacter {
        key: String,
    },
    OutOfRange {
        entity: String,
        key: String,
        field: &'static str,
        value: u32,
    },
    UnknownSlot {
        artifact_index: usize,
        slot: String,
    },
    UnknownStat {
        artifact_index: usize,
        stat: String,
    },
    UnknownLocation {
        entity: String,
        key: String,
        location: String,
    },
    AmbiguousTraveler {
        candidates: Vec<String>,
        chosen: String,
    },
    ExtraWeaponEquipped {
        character: String,
        weapon: String,
    },
    DuplicateArtifactSlot {
        character: String,
        slot: Slot,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub account: Account,
    pub warnings: Vec<ImportWarning>,
}

pub fn import_good_str(json: &str) -> Result<ImportReport, ImportError> {
    let file: GoodFile = serde_json::from_str(json)?;
    normalize(file)
}

pub fn normalize(file: GoodFile) -> Result<ImportReport, ImportError> {
    if file.format != "GOOD" {
        return Err(ImportError::NotGood(file.format));
    }
    let mut w = Vec::new();
    if file.version > SUPPORTED_GOOD_VERSION {
        w.push(ImportWarning::NewerFormatVersion {
            version: file.version,
        });
    }

    // Characters
    let mut characters = Vec::with_capacity(file.characters.len());
    let mut seen = BTreeSet::new();
    for c in file.characters {
        if !seen.insert(c.key.clone()) {
            w.push(ImportWarning::DuplicateCharacter { key: c.key });
            continue;
        }
        let ent = "character";
        range(&mut w, ent, &c.key, "level", c.level, 1, 100);
        range(&mut w, ent, &c.key, "ascension", c.ascension, 0, 6);
        range(&mut w, ent, &c.key, "constellation", c.constellation, 0, 6);
        for (field, v) in [
            ("talent.auto", c.talent.auto),
            ("talent.skill", c.talent.skill),
            ("talent.burst", c.talent.burst),
        ] {
            range(&mut w, ent, &c.key, field, v, 1, 15);
        }
        characters.push(Character {
            key: c.key,
            level: c.level,
            ascension: c.ascension,
            constellation: c.constellation.min(6),
            talents: Talents {
                auto: c.talent.auto,
                skill: c.talent.skill,
                burst: c.talent.burst,
            },
        });
    }

    let resolver = LocationResolver::new(&characters, &mut w);

    // Weapons: at most one equipped weapon per character.
    let mut armed = BTreeSet::new();
    let mut weapons = Vec::with_capacity(file.weapons.len());
    for x in file.weapons {
        let ent = "weapon";
        range(&mut w, ent, &x.key, "level", x.level, 1, 100);
        range(&mut w, ent, &x.key, "ascension", x.ascension, 0, 6);
        range(&mut w, ent, &x.key, "refinement", x.refinement, 1, 5);
        let mut equipped_by = resolver.resolve(&mut w, ent, &x.key, &x.location);
        if let Some(ch) = &equipped_by
            && !armed.insert(ch.clone())
        {
            w.push(ImportWarning::ExtraWeaponEquipped {
                character: ch.clone(),
                weapon: x.key.clone(),
            });
            equipped_by = None;
        }
        weapons.push(Weapon {
            key: x.key,
            level: x.level,
            ascension: x.ascension,
            refinement: x.refinement.clamp(1, 5),
            lock: x.lock,
            equipped_by,
        });
    }

    // Artifacts: at most one piece per slot per character.
    let mut worn: BTreeSet<(String, Slot)> = BTreeSet::new();
    let mut artifacts = Vec::with_capacity(file.artifacts.len());
    for (i, a) in file.artifacts.into_iter().enumerate() {
        let Some(art) = artifact(&mut w, i, a, &resolver) else {
            continue;
        };
        let mut art = art;
        if let Some(ch) = &art.equipped_by
            && !worn.insert((ch.clone(), art.slot))
        {
            w.push(ImportWarning::DuplicateArtifactSlot {
                character: ch.clone(),
                slot: art.slot,
            });
            art.equipped_by = None;
        }
        artifacts.push(art);
    }

    let player = player_info(&file.extra);
    let mut extras = crate::extras::read(&file.extra);
    // Leyline uses the generic `Traveler` key outside `characters`, like GOOD locations.
    if let Some(t) = &resolver.traveler {
        let fix = |k: &mut String| {
            if k == TRAVELER_LOCATION {
                *k = t.clone();
            }
        };
        extras
            .saved_teams
            .iter_mut()
            .flat_map(|x| x.characters.iter_mut())
            .for_each(fix);
        extras
            .expeditions
            .iter_mut()
            .for_each(|x| fix(&mut x.character));
    }

    Ok(ImportReport {
        account: Account {
            source: file.source,
            characters,
            weapons,
            artifacts,
            materials: file.materials,
            player,
            extras,
        },
        warnings: w,
    })
}

fn artifact(
    w: &mut Vec<ImportWarning>,
    index: usize,
    a: GoodArtifact,
    resolver: &LocationResolver,
) -> Option<Artifact> {
    let Some(slot) = Slot::from_good(&a.slot_key) else {
        w.push(ImportWarning::UnknownSlot {
            artifact_index: index,
            slot: a.slot_key,
        });
        return None;
    };
    let Some(main_stat) = StatKey::from_good(&a.main_stat_key) else {
        w.push(ImportWarning::UnknownStat {
            artifact_index: index,
            stat: a.main_stat_key,
        });
        return None;
    };
    let label = format!("{}#{index}", a.set_key);
    range(w, "artifact", &label, "level", a.level, 0, 20);
    range(w, "artifact", &label, "rarity", a.rarity, 1, 5);
    let subs = |w: &mut Vec<ImportWarning>, list: Vec<GoodSubstat>| -> Vec<Substat> {
        list.into_iter()
            .filter(|s| !s.key.is_empty())
            .filter_map(|s| match StatKey::from_good(&s.key) {
                Some(key) => Some(Substat {
                    key,
                    value: s.value,
                    initial_value: s.initial_value,
                }),
                None => {
                    w.push(ImportWarning::UnknownStat {
                        artifact_index: index,
                        stat: s.key,
                    });
                    None
                }
            })
            .collect()
    };
    let substats = subs(w, a.substats);
    let unactivated_substats = subs(w, a.unactivated_substats);
    let equipped_by = resolver.resolve(w, "artifact", &label, &a.location);
    Some(Artifact {
        set_key: a.set_key,
        slot,
        level: a.level,
        rarity: a.rarity,
        main_stat,
        substats,
        unactivated_substats,
        lock: a.lock,
        equipped_by,
    })
}

fn range(
    w: &mut Vec<ImportWarning>,
    entity: &str,
    key: &str,
    field: &'static str,
    value: u32,
    min: u32,
    max: u32,
) {
    if value < min || value > max {
        w.push(ImportWarning::OutOfRange {
            entity: entity.into(),
            key: key.into(),
            field,
            value,
        });
    }
}

/// Reads only non-identifying player fields from the Leyline `gi_player` extension.
fn player_info(extra: &serde_json::Map<String, serde_json::Value>) -> PlayerInfo {
    let Some(p) = extra.get("gi_player").and_then(|v| v.as_object()) else {
        return PlayerInfo::default();
    };
    let num = |k: &str| p.get(k).and_then(|v| v.as_u64()).map(|v| v as u32);
    PlayerInfo {
        adventure_rank: num("ar"),
        world_level: num("wl"),
    }
}

/// Maps GOOD `location` values to character keys present in the account.
struct LocationResolver {
    known: BTreeSet<String>,
    traveler: Option<String>,
}

impl LocationResolver {
    fn new(characters: &[Character], w: &mut Vec<ImportWarning>) -> Self {
        let known: BTreeSet<String> = characters.iter().map(|c| c.key.clone()).collect();
        let travelers: Vec<String> = known
            .iter()
            .filter(|k| k.starts_with(TRAVELER_LOCATION))
            .cloned()
            .collect();
        let traveler = travelers.first().cloned();
        if travelers.len() > 1 {
            w.push(ImportWarning::AmbiguousTraveler {
                candidates: travelers.clone(),
                chosen: traveler.clone().unwrap_or_default(),
            });
        }
        Self { known, traveler }
    }

    fn resolve(
        &self,
        w: &mut Vec<ImportWarning>,
        entity: &str,
        key: &str,
        location: &str,
    ) -> Option<String> {
        if location.is_empty() {
            return None;
        }
        if location == TRAVELER_LOCATION {
            if let Some(t) = &self.traveler {
                return Some(t.clone());
            }
        } else if self.known.contains(location) {
            return Some(location.to_string());
        }
        w.push(ImportWarning::UnknownLocation {
            entity: entity.into(),
            key: key.into(),
            location: location.into(),
        });
        None
    }
}

/// Number of equipped/unequipped items, used by the UI summary.
pub fn summary(account: &Account) -> BTreeMap<&'static str, usize> {
    BTreeMap::from([
        ("characters", account.characters.len()),
        ("weapons", account.weapons.len()),
        (
            "weaponsEquipped",
            account
                .weapons
                .iter()
                .filter(|x| x.equipped_by.is_some())
                .count(),
        ),
        ("artifacts", account.artifacts.len()),
        (
            "artifactsEquipped",
            account
                .artifacts
                .iter()
                .filter(|x| x.equipped_by.is_some())
                .count(),
        ),
        ("materials", account.materials.len()),
    ])
}
