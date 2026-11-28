//! Knowledge-base commands: read-only views over the embedded game data and texts.

use miga_gamedata::stats::{character_base, weapon_base};
use miga_gamedata::texts::{TALENT_KEYS, TalentText};
use miga_gamedata::{Element, Lang, WeaponType, embedded, embedded_texts};
use serde::Serialize;
use std::collections::BTreeMap;

pub fn lang(s: &str) -> Lang {
    if s == "en" { Lang::En } else { Lang::Fr }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterSummary {
    key: String,
    name: String,
    title: String,
    element: Option<Element>,
    rarity: u8,
    weapon_type: WeaponType,
    region: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Talent {
    key: &'static str,
    #[serde(flatten)]
    text: TalentText,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterDetail {
    #[serde(flatten)]
    summary: CharacterSummary,
    description: String,
    constellation_name: String,
    /// Base stats at level 90, ascension 6 (no weapon/artifacts).
    base_stats_90: BTreeMap<String, f64>,
    talents: Vec<Talent>,
}

fn summary(key: &str, l: Lang) -> Option<CharacterSummary> {
    let c = embedded().character(key)?;
    let t = embedded_texts(l).characters.get(key);
    Some(CharacterSummary {
        key: key.to_string(),
        name: c.names.get(l).to_string(),
        title: t.map(|t| t.title.clone()).unwrap_or_default(),
        element: c.element,
        rarity: c.rarity,
        weapon_type: c.weapon_type,
        region: c.region.clone(),
    })
}

#[tauri::command]
pub fn list_characters(lang: String) -> Vec<CharacterSummary> {
    let l = self::lang(&lang);
    let mut v: Vec<_> = embedded()
        .characters
        .keys()
        .filter_map(|k| summary(k, l))
        .collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

#[tauri::command]
pub fn character_detail(key: String, lang: String) -> Result<CharacterDetail, String> {
    let l = self::lang(&lang);
    let gd = embedded();
    let c = gd
        .character(&key)
        .ok_or_else(|| format!("unknown character {key}"))?;
    let t = embedded_texts(l).characters.get(&key);
    let talents = TALENT_KEYS
        .iter()
        .filter_map(|k| {
            Some(Talent {
                key: k,
                text: t?.talents.get(*k)?.clone(),
            })
        })
        .collect();
    Ok(CharacterDetail {
        summary: summary(&key, l).unwrap(),
        description: t.map(|t| t.description.clone()).unwrap_or_default(),
        constellation_name: t.map(|t| t.constellation_name.clone()).unwrap_or_default(),
        base_stats_90: character_base(gd, c, 90, 6),
        talents,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponSummary {
    key: String,
    name: String,
    rarity: u8,
    weapon_type: WeaponType,
    /// Main stat and substat at level 90 (or max level for low rarities).
    stats: BTreeMap<String, f64>,
    passive_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponDetail {
    #[serde(flatten)]
    summary: WeaponSummary,
    description: String,
    passive_by_refinement: Vec<String>,
    max_level: u32,
}

fn weapon_max_level(rarity: u8) -> (u32, u32) {
    // 1★ and 2★ weapons stop at 70 (ascension 4); others at 90 (ascension 6).
    if rarity <= 2 { (70, 4) } else { (90, 6) }
}

fn weapon_summary(key: &str, l: Lang) -> Option<WeaponSummary> {
    let gd = embedded();
    let w = gd.weapon(key)?;
    let (lvl, asc) = weapon_max_level(w.rarity);
    Some(WeaponSummary {
        key: key.to_string(),
        name: w.names.get(l).to_string(),
        rarity: w.rarity,
        weapon_type: w.weapon_type,
        stats: weapon_base(gd, w, lvl, asc),
        passive_name: embedded_texts(l)
            .weapons
            .get(key)
            .map(|t| t.passive_name.clone())
            .unwrap_or_default(),
    })
}

#[tauri::command]
pub fn list_weapons(lang: String) -> Vec<WeaponSummary> {
    let l = self::lang(&lang);
    let mut v: Vec<_> = embedded()
        .weapons
        .keys()
        .filter_map(|k| weapon_summary(k, l))
        .collect();
    v.sort_by(|a, b| b.rarity.cmp(&a.rarity).then_with(|| a.name.cmp(&b.name)));
    v
}

#[tauri::command]
pub fn weapon_detail(key: String, lang: String) -> Result<WeaponDetail, String> {
    let l = self::lang(&lang);
    let s = weapon_summary(&key, l).ok_or_else(|| format!("unknown weapon {key}"))?;
    let t = embedded_texts(l).weapons.get(&key);
    Ok(WeaponDetail {
        max_level: weapon_max_level(s.rarity).0,
        summary: s,
        description: t.map(|t| t.description.clone()).unwrap_or_default(),
        passive_by_refinement: t
            .map(|t| t.passive_by_refinement.clone())
            .unwrap_or_default(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SetSummary {
    key: String,
    name: String,
    rarities: Vec<u8>,
    effects: BTreeMap<String, String>,
    pieces: BTreeMap<String, String>,
}

#[tauri::command]
pub fn list_sets(lang: String) -> Vec<SetSummary> {
    let l = self::lang(&lang);
    let texts = embedded_texts(l);
    let mut v: Vec<_> = embedded()
        .artifact_sets
        .iter()
        .map(|(k, s)| {
            let t = texts.artifact_sets.get(k);
            SetSummary {
                key: k.clone(),
                name: s.names.get(l).to_string(),
                rarities: s.rarities.clone(),
                effects: t.map(|t| t.effects.clone()).unwrap_or_default(),
                pieces: t.map(|t| t.pieces.clone()).unwrap_or_default(),
            }
        })
        .collect();
    v.sort_by(|a, b| {
        b.rarities
            .iter()
            .max()
            .cmp(&a.rarities.iter().max())
            .then_with(|| a.name.cmp(&b.name))
    });
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knowledge_base_views() {
        assert!(list_characters("fr".into()).len() > 100);
        let b = character_detail("Bennett".into(), "fr".into()).unwrap();
        assert_eq!(
            b.talents.len(),
            12,
            "3 active + 3 passives + 6 constellations"
        );
        assert!(!b.description.is_empty() && !b.constellation_name.is_empty());
        let w = weapon_detail("SkywardBlade".into(), "en".into()).unwrap();
        assert_eq!(w.passive_by_refinement.len(), 5);
        assert_eq!(w.max_level, 90);
        let sets = list_sets("fr".into());
        let no = sets.iter().find(|s| s.key == "NoblesseOblige").unwrap();
        assert_eq!(no.effects.len(), 2);
        assert_eq!(no.pieces.len(), 5);
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionView {
    #[serde(flatten)]
    def: &'static miga_engine::reactions::ReactionDef,
    result: miga_engine::reactions::ReactionResult,
}

/// Every reaction evaluated for the given inputs.
#[tauri::command]
pub fn reactions(input: miga_engine::reactions::ReactionInput) -> Vec<ReactionView> {
    miga_engine::reactions::REACTIONS
        .iter()
        .map(|def| ReactionView {
            def,
            result: miga_engine::reactions::evaluate(def, input),
        })
        .collect()
}
