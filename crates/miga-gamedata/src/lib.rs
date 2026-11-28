//! Game data for M.I.G.A.: schema, the data set embedded in the binary, lookups, and
//! the ingestion transform.

pub mod ingest;
pub mod schema;
pub mod stats;
pub mod texts;

pub use schema::*;
use std::sync::OnceLock;

/// The data set shipped with this build (`gamedata/gamedata.json`).
const EMBEDDED: &str = include_str!("../../../gamedata/gamedata.json");

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("invalid game data: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unsupported schema version {0} (expected {SCHEMA_VERSION})")]
    Schema(u32),
}

pub fn parse(json: &str) -> Result<GameData, LoadError> {
    let data: GameData = serde_json::from_str(json)?;
    if data.meta.schema_version != SCHEMA_VERSION {
        return Err(LoadError::Schema(data.meta.schema_version));
    }
    Ok(data)
}

/// Embedded data, parsed once. Panics only if the build shipped corrupt data, which
/// the test suite prevents.
pub fn embedded() -> &'static GameData {
    static DATA: OnceLock<GameData> = OnceLock::new();
    DATA.get_or_init(|| parse(EMBEDDED).expect("embedded gamedata is valid"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

/// Localized texts shipped with this build, parsed once per language.
pub fn embedded_texts(lang: Lang) -> &'static texts::Texts {
    static EN: OnceLock<texts::Texts> = OnceLock::new();
    static FR: OnceLock<texts::Texts> = OnceLock::new();
    let (cell, src) = match lang {
        Lang::En => (&EN, include_str!("../../../gamedata/texts/en.json")),
        Lang::Fr => (&FR, include_str!("../../../gamedata/texts/fr.json")),
    };
    cell.get_or_init(|| serde_json::from_str(src).expect("embedded texts are valid"))
}

impl Names {
    pub fn get(&self, lang: Lang) -> &str {
        match lang {
            Lang::En => &self.en,
            Lang::Fr => &self.fr,
        }
    }
}

impl GameData {
    pub fn character(&self, key: &str) -> Option<&CharacterData> {
        self.characters.get(key)
    }

    pub fn weapon(&self, key: &str) -> Option<&WeaponData> {
        self.weapons.get(key)
    }

    pub fn artifact_set(&self, key: &str) -> Option<&ArtifactSetData> {
        self.artifact_sets.get(key)
    }
}
