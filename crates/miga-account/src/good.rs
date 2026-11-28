//! Raw GOOD (Genshin Open Object Description) file model, as written by exporters.
//!
//! This layer mirrors the file as closely as possible and is lenient: optional fields
//! default, unknown root keys are kept as raw JSON. Validation and normalization happen
//! in [`crate::import`].

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodFile {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub characters: Vec<GoodCharacter>,
    #[serde(default)]
    pub artifacts: Vec<GoodArtifact>,
    #[serde(default)]
    pub weapons: Vec<GoodWeapon>,
    #[serde(default)]
    pub materials: BTreeMap<String, i64>,
    /// Every other root key (exporter-specific extensions such as Leyline `gi_*`).
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodCharacter {
    pub key: String,
    #[serde(default = "one")]
    pub level: u32,
    #[serde(default)]
    pub constellation: u32,
    #[serde(default)]
    pub ascension: u32,
    #[serde(default)]
    pub talent: GoodTalent,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct GoodTalent {
    #[serde(default = "one")]
    pub auto: u32,
    #[serde(default = "one")]
    pub skill: u32,
    #[serde(default = "one")]
    pub burst: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodWeapon {
    pub key: String,
    #[serde(default = "one")]
    pub level: u32,
    #[serde(default)]
    pub ascension: u32,
    #[serde(default = "one")]
    pub refinement: u32,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub lock: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodArtifact {
    pub set_key: String,
    pub slot_key: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default = "five")]
    pub rarity: u32,
    pub main_stat_key: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub lock: bool,
    #[serde(default)]
    pub substats: Vec<GoodSubstat>,
    #[serde(default)]
    pub unactivated_substats: Vec<GoodSubstat>,
    #[serde(default)]
    pub total_rolls: Option<u32>,
    #[serde(default)]
    pub astral_mark: bool,
    #[serde(default)]
    pub elixir_crafted: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoodSubstat {
    pub key: String,
    pub value: f64,
    #[serde(default)]
    pub initial_value: Option<f64>,
}

fn one() -> u32 {
    1
}
fn five() -> u32 {
    5
}
