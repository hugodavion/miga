//! Account audit (F1), first layer: what the account contains, resolved against game
//! data, plus factual flags. Recommendations ("best weapon", "best set") need the
//! damage engine and come later; nothing here is an opinion.
//!
//! Levels and talent levels are deliberately not flagged (product requirement).

pub mod insights;

use miga_account::Account;
use miga_gamedata::{Element, GameData, Lang, WeaponType};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum Issue {
    /// Owned content absent from the shipped game data (unreleased upstream, new
    /// patch, or exporter-specific key). Shown, never guessed.
    UnknownCharacter {
        key: String,
    },
    UnknownWeapon {
        key: String,
    },
    UnknownArtifactSet {
        key: String,
    },
    /// Equipped weapon type differs from the character's: corrupt export or bad key.
    WeaponTypeMismatch {
        character: String,
        weapon: String,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterRow {
    pub key: String,
    pub name: String,
    pub known: bool,
    pub element: Option<Element>,
    pub rarity: Option<u8>,
    pub weapon_type: Option<WeaponType>,
    pub constellation: u32,
    pub weapon: Option<WeaponRef>,
    /// Equipped sets (localized name, pieces), most pieces first.
    pub sets: Vec<(String, usize)>,
    /// Set bonuses currently active, e.g. `("Noblesse Oblige", 4)`.
    pub active_bonuses: Vec<(String, u8)>,
    pub artifact_count: usize,
    pub flags: Vec<Flag>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponRef {
    pub key: String,
    pub name: String,
    pub rarity: Option<u8>,
    pub refinement: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Flag {
    NoWeapon,
    NoArtifacts,
    IncompleteArtifacts,
}

/// Unequipped copies of one weapon, grouped by refinement.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpareWeapon {
    pub key: String,
    pub name: String,
    pub rarity: Option<u8>,
    pub weapon_type: Option<WeaponType>,
    pub best_refinement: u32,
    pub copies: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audit {
    pub characters: Vec<CharacterRow>,
    pub spare_weapons: Vec<SpareWeapon>,
    pub issues: Vec<Issue>,
}

pub fn audit(account: &Account, gd: &GameData, lang: Lang) -> Audit {
    let mut issues = Vec::new();
    let weapon_name = |key: &str| {
        gd.weapon(key)
            .map(|w| w.names.get(lang).to_string())
            .unwrap_or_else(|| key.to_string())
    };
    let set_name = |key: &str| {
        gd.artifact_set(key)
            .map(|s| s.names.get(lang).to_string())
            .unwrap_or_else(|| key.to_string())
    };

    let mut characters = Vec::with_capacity(account.characters.len());
    for c in &account.characters {
        let data = gd.character(&c.key);
        if data.is_none() {
            issues.push(Issue::UnknownCharacter { key: c.key.clone() });
        }
        let weapon = account.weapon_of(&c.key).map(|(_, w)| {
            let wd = gd.weapon(&w.key);
            if let (Some(cd), Some(wd)) = (data, wd)
                && cd.weapon_type != wd.weapon_type
            {
                issues.push(Issue::WeaponTypeMismatch {
                    character: c.key.clone(),
                    weapon: w.key.clone(),
                });
            }
            WeaponRef {
                key: w.key.clone(),
                name: weapon_name(&w.key),
                rarity: wd.map(|x| x.rarity),
                refinement: w.refinement,
            }
        });
        let raw_sets = account.equipped_sets(&c.key);
        let active_bonuses = raw_sets
            .iter()
            .filter_map(|(k, n)| {
                let s = gd.artifact_set(k)?;
                let best = s
                    .set_bonus_counts
                    .iter()
                    .copied()
                    .filter(|t| (*t as usize) <= *n)
                    .max()?;
                Some((set_name(k), best))
            })
            .collect();
        let artifact_count = account.artifacts_of(&c.key).count();
        let mut flags = Vec::new();
        if weapon.is_none() {
            flags.push(Flag::NoWeapon);
        }
        match artifact_count {
            0 => flags.push(Flag::NoArtifacts),
            1..=4 => flags.push(Flag::IncompleteArtifacts),
            _ => {}
        }
        characters.push(CharacterRow {
            key: c.key.clone(),
            name: data
                .map(|d| d.names.get(lang).to_string())
                .unwrap_or_else(|| c.key.clone()),
            known: data.is_some(),
            element: data.and_then(|d| d.element),
            rarity: data.map(|d| d.rarity),
            weapon_type: data.map(|d| d.weapon_type),
            constellation: c.constellation,
            weapon,
            sets: raw_sets.iter().map(|(k, n)| (set_name(k), *n)).collect(),
            active_bonuses,
            artifact_count,
            flags,
        });
    }
    characters.sort_by(|a, b| {
        b.rarity
            .cmp(&a.rarity)
            .then(b.constellation.cmp(&a.constellation))
            .then_with(|| a.name.cmp(&b.name))
    });

    let mut spare: BTreeMap<String, (u32, usize)> = BTreeMap::new();
    for w in account.weapons.iter().filter(|w| w.equipped_by.is_none()) {
        let e = spare.entry(w.key.clone()).or_insert((0, 0));
        e.0 = e.0.max(w.refinement);
        e.1 += 1;
    }
    let mut unknown_weapons: Vec<&str> = account
        .weapons
        .iter()
        .map(|w| w.key.as_str())
        .filter(|k| gd.weapon(k).is_none())
        .collect();
    unknown_weapons.sort();
    unknown_weapons.dedup();
    issues.extend(
        unknown_weapons
            .into_iter()
            .map(|k| Issue::UnknownWeapon { key: k.into() }),
    );
    let mut unknown_sets: Vec<&str> = account
        .artifacts
        .iter()
        .map(|a| a.set_key.as_str())
        .filter(|k| gd.artifact_set(k).is_none())
        .collect();
    unknown_sets.sort();
    unknown_sets.dedup();
    issues.extend(
        unknown_sets
            .into_iter()
            .map(|k| Issue::UnknownArtifactSet { key: k.into() }),
    );

    let mut spare_weapons: Vec<SpareWeapon> = spare
        .into_iter()
        .map(|(key, (best_refinement, copies))| {
            let wd = gd.weapon(&key);
            SpareWeapon {
                name: weapon_name(&key),
                rarity: wd.map(|w| w.rarity),
                weapon_type: wd.map(|w| w.weapon_type),
                key,
                best_refinement,
                copies,
            }
        })
        .collect();
    spare_weapons.sort_by(|a, b| {
        b.rarity
            .cmp(&a.rarity)
            .then(b.best_refinement.cmp(&a.best_refinement))
            .then_with(|| a.name.cmp(&b.name))
    });

    Audit {
        characters,
        spare_weapons,
        issues,
    }
}
