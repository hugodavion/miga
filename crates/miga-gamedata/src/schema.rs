//! M.I.G.A. game data schema. Independent from any upstream format: ingestion maps
//! upstream data into these types, so the source can be swapped without touching
//! the engine.
//!
//! Conventions:
//! - Keys are GOOD keys (`"Bennett"`, `"SkywardBlade"`, `"NoblesseOblige"`).
//! - Percent stats are stored as **fractions** (0.12 = 12 %), unlike GOOD artifact
//!   substats which are written in percent points (12.0). Conversion happens in the
//!   stats layer, never silently.
//! - Stat keys use the GOOD spelling (`"atk_"`, `"critRate_"`, `"enerRech_"`).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameData {
    pub meta: Meta,
    /// Level curves, indexed by level (index 0 unused, 1..=100).
    pub char_curves: BTreeMap<String, Vec<f64>>,
    pub weapon_curves: BTreeMap<String, Vec<f64>>,
    pub characters: BTreeMap<String, CharacterData>,
    pub weapons: BTreeMap<String, WeaponData>,
    pub artifact_sets: BTreeMap<String, ArtifactSetData>,
    /// Artifact main stat value by rarity ("1".."5"), stat key, then level.
    pub artifact_main: BTreeMap<String, BTreeMap<String, Vec<f64>>>,
    /// Artifact substat roll tiers by rarity, stat key (lowest to highest roll).
    pub artifact_sub_rolls: BTreeMap<String, BTreeMap<String, Vec<f64>>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meta {
    pub schema_version: u32,
    /// Game version this data set is believed to match. `[INFÉRENCE]` unless the
    /// source states it.
    pub game_version: String,
    pub source: SourceInfo,
    pub ingested_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub name: String,
    pub repository: String,
    pub commit: String,
    pub commit_date: String,
    pub license: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Element {
    Anemo,
    Geo,
    Electro,
    Dendro,
    Hydro,
    Pyro,
    Cryo,
}

impl Element {
    pub const ALL: [Element; 7] = [
        Element::Anemo,
        Element::Geo,
        Element::Electro,
        Element::Dendro,
        Element::Hydro,
        Element::Pyro,
        Element::Cryo,
    ];

    pub fn parse(s: &str) -> Option<Element> {
        Element::ALL
            .into_iter()
            .find(|e| e.name().eq_ignore_ascii_case(s))
    }

    pub fn name(self) -> &'static str {
        match self {
            Element::Anemo => "anemo",
            Element::Geo => "geo",
            Element::Electro => "electro",
            Element::Dendro => "dendro",
            Element::Hydro => "hydro",
            Element::Pyro => "pyro",
            Element::Cryo => "cryo",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WeaponType {
    Sword,
    Claymore,
    Polearm,
    Catalyst,
    Bow,
}

impl WeaponType {
    pub fn parse(s: &str) -> Option<WeaponType> {
        Some(match s {
            "sword" => WeaponType::Sword,
            "claymore" => WeaponType::Claymore,
            "polearm" => WeaponType::Polearm,
            "catalyst" => WeaponType::Catalyst,
            "bow" => WeaponType::Bow,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Names {
    pub en: String,
    pub fr: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatCurve {
    pub stat: String,
    pub base: f64,
    pub curve: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterData {
    /// `None` only for the Traveler, whose element comes from the GOOD key.
    pub element: Option<Element>,
    pub weapon_type: WeaponType,
    pub rarity: u8,
    pub region: Option<String>,
    pub level_curves: Vec<StatCurve>,
    /// Flat bonus per ascension phase (0..=6) for each stat.
    pub ascension_bonus: BTreeMap<String, Vec<f64>>,
    pub names: Names,
    /// Raw talent scaling tables from the source, **unlabeled**: kits give each index
    /// a meaning. Keyed by `auto`, `skill`, `burst`, `passive1`, `constellation1`, …
    pub skill_params: serde_json::Value,
    /// Traveler only: tables for the male Traveler when they differ from
    /// `skill_params` (female). Upstream data shows only normal attacks differ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_params_male: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponData {
    pub weapon_type: WeaponType,
    pub rarity: u8,
    pub main_stat: StatCurve,
    pub sub_stat: Option<StatCurve>,
    pub ascension_bonus: BTreeMap<String, Vec<f64>>,
    /// Stat-type passive values by refinement (index 1..=5; index 0 unused).
    pub refinement_bonus: BTreeMap<String, Vec<f64>>,
    pub names: Names,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactSetData {
    /// Piece counts that grant a bonus (e.g. `[2, 4]`, or `[1]` for 1-piece sets).
    pub set_bonus_counts: Vec<u8>,
    pub rarities: Vec<u8>,
    pub names: Names,
}

/// Released-content allowlist (`gamedata/released.json`). Nothing outside it ships.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Released {
    pub note: String,
    pub characters: Vec<String>,
    pub weapons: Vec<String>,
    pub artifact_sets: Vec<String>,
    /// Why a key is believed released, when it needed checking (key → source).
    #[serde(default)]
    pub evidence: BTreeMap<String, String>,
    /// Keys present upstream but deliberately excluded (key → reason).
    #[serde(default)]
    pub held_back: BTreeMap<String, String>,
}
