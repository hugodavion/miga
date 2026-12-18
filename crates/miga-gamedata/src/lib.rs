//! Game data for M.I.G.A.: schema, the data set embedded in the binary, lookups, and
//! the ingestion transform.

pub mod ingest;
pub mod schema;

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

    /// The set bonuses worn: for each set among `sets` (the set key of every worn piece),
    /// the biggest bonus its piece count reaches (a fifth piece adds nothing). A set that
    /// reaches none, or that the data does not know, gives nothing. Bigger bonus first,
    /// then set key order.
    pub fn set_bonuses(&self, sets: &[&str]) -> Vec<(String, u32)> {
        let mut count: std::collections::BTreeMap<&str, u32> = Default::default();
        for s in sets {
            *count.entry(s).or_default() += 1;
        }
        let mut out: Vec<(String, u32)> = count
            .into_iter()
            .filter_map(|(set, n)| {
                let tier = self
                    .artifact_set(set)?
                    .set_num
                    .iter()
                    .copied()
                    .filter(|&t| t <= n)
                    .max()?;
                Some((set.to_string(), tier))
            })
            .collect();
        out.sort_by_key(|x| std::cmp::Reverse(x.1));
        out
    }

    /// The game's table value of an artifact's main stat (GOOD key) at `level`, as the
    /// table stores it: a fraction for `%` stats. `None` when the table has no such entry.
    pub fn artifact_main_value(&self, rarity: u32, stat: &str, level: u32) -> Option<f64> {
        self.artifact_main
            .get(&rarity.to_string())?
            .get(stat)?
            .get(level as usize)
            .copied()
    }
}
