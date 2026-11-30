//! What the export contains, resolved against the game data (names, elements,
//! rarities), and what in it the game data does not know. Facts only.

pub mod insights;

use miga_account::Account;
use miga_gamedata::{Element, GameData, Lang, WeaponType};
use serde::Serialize;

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
    pub artifact_count: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponRef {
    pub key: String,
    pub name: String,
    pub rarity: Option<u8>,
    pub refinement: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Audit {
    pub characters: Vec<CharacterRow>,
    pub issues: Vec<Issue>,
}

pub fn audit(account: &Account, gd: &GameData, lang: Lang) -> Audit {
    let mut issues = Vec::new();
    let weapon_name = |key: &str| {
        gd.weapon(key)
            .map(|w| w.names.get(lang).to_string())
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
        let artifact_count = account.artifacts_of(&c.key).count();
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
            artifact_count,
        });
    }
    characters.sort_by(|a, b| {
        b.rarity
            .cmp(&a.rarity)
            .then(b.constellation.cmp(&a.constellation))
            .then_with(|| a.name.cmp(&b.name))
    });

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

    Audit { characters, issues }
}
