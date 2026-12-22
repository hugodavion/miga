//! gcsim's JSON result: the parts M.I.G.A. shows (DPS, per character, waits,
//! measured profile, final stats).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::profile;

/// Mean and spread of a gcsim statistic.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
pub struct Stat {
    #[serde(default)]
    pub mean: f64,
    #[serde(default)]
    pub sd: f64,
    #[serde(default)]
    pub min: f64,
    #[serde(default)]
    pub max: f64,
}

/// The weapon and set bonuses gcsim actually put on a character, under gcsim's own
/// canonical keys. Rotations may write nicknames (`catch`); this is what they mean.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct Gear {
    pub weapon: String,
    pub refine: u32,
    pub level: u32,
    /// Set key → pieces counted by gcsim.
    pub sets: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimResult {
    pub sim_version: String,
    pub iterations: u64,
    pub duration: f64,
    pub dps: Stat,
    /// gcsim character key → DPS.
    pub character_dps: BTreeMap<String, Stat>,
    pub warnings: serde_json::Value,
    pub failed_actions: serde_json::Value,
    /// Seconds a character waited per fight because an action was not ready
    /// (gcsim key → reason → mean seconds), non-zero only: energy, skill or burst
    /// cooldown, swap cooldown, dash cooldown, stamina.
    pub waits: BTreeMap<String, BTreeMap<String, f64>>,
    /// Reactions, amplified damage, damage by element and auras (see [`profile`]).
    pub profile: profile::Profile,
    /// gcsim character key → final stats gcsim computed at the start of the fight
    /// (character, weapon, artifacts, static weapon and set effects, team
    /// resonance), GOOD-style keys, percentages in percent points.
    pub final_stats: BTreeMap<String, BTreeMap<String, f64>>,
    /// gcsim character key → weapon and sets gcsim equipped (characters without a
    /// weapon in the result are absent).
    pub gear: BTreeMap<String, Gear>,
}

/// Reads `character_details[].weapon` and `.sets` of one character.
fn gear_of(c: &serde_json::Value) -> Option<Gear> {
    let w = c.get("weapon")?;
    Some(Gear {
        weapon: w["name"].as_str()?.to_string(),
        refine: w["refine"].as_u64().unwrap_or(0) as u32,
        level: w["level"].as_u64().unwrap_or(0) as u32,
        sets: c["sets"]
            .as_object()
            .map(|o| {
                o.iter()
                    .filter_map(|(k, n)| Some((k.clone(), n.as_u64()? as u32)))
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// gcsim's stat order in `character_details[].snapshot` (gcsim v2.50.0,
/// `pkg/core/attributes/stats.go`), as GOOD-style keys; `None` for unused slots.
/// HP, ATK and DEF are totals there (gcsim folds the % and base values in).
const SNAPSHOT_STATS: [Option<&str>; 26] = [
    None,
    None,
    Some("def"),
    Some("hp"),
    None,
    Some("atk"),
    None,
    Some("enerRech_"),
    Some("eleMas"),
    Some("critRate_"),
    Some("critDMG_"),
    Some("heal_"),
    Some("pyro_dmg_"),
    Some("hydro_dmg_"),
    Some("cryo_dmg_"),
    Some("electro_dmg_"),
    Some("anemo_dmg_"),
    Some("geo_dmg_"),
    Some("dendro_dmg_"),
    Some("physical_dmg_"),
    Some("atkSPD_"),
    Some("dmg_"),
    None,
    Some("base_hp"),
    Some("base_atk"),
    Some("base_def"),
];

fn final_stats(snapshot: &serde_json::Value) -> BTreeMap<String, f64> {
    let Some(v) = snapshot.as_array() else {
        return BTreeMap::new();
    };
    v.iter()
        .zip(SNAPSHOT_STATS)
        .filter_map(|(x, key)| {
            let key = key?;
            let x = x.as_f64()?;
            let x = if key.ends_with('_') { x * 100.0 } else { x };
            Some((key.to_string(), x))
        })
        .collect()
}

impl SimResult {
    /// The same result naming the release that made it. gcsim itself only writes the
    /// commit it was built from; the program run is checked against `tag`'s SHA-256.
    pub fn from_release(mut self, tag: &str) -> Self {
        self.sim_version = tag.to_string();
        self
    }

    /// The same result with gcsim character keys replaced by the account's keys
    /// (`keys`: gcsim key → GOOD key); keys not in the map are kept.
    pub fn keyed_by(mut self, keys: &BTreeMap<String, String>) -> Self {
        fn rename<V>(
            m: BTreeMap<String, V>,
            keys: &BTreeMap<String, String>,
        ) -> BTreeMap<String, V> {
            m.into_iter()
                .map(|(k, v)| (keys.get(&k).cloned().unwrap_or(k), v))
                .collect()
        }
        self.character_dps = rename(self.character_dps, keys);
        self.waits = rename(self.waits, keys);
        self.final_stats = rename(self.final_stats, keys);
        self.gear = rename(self.gear, keys);
        self
    }
}

/// Reads gcsim's JSON result (`-out` file).
pub fn read_result(json: &str) -> Result<SimResult, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let st = &v["statistics"];
    let names: Vec<String> = v["character_details"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|c| c["name"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let per: Vec<Stat> = serde_json::from_value(st["character_dps"].clone()).unwrap_or_default();
    let mut waits: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
    if let Some(fa) = st["failed_actions"].as_array() {
        for (name, f) in names.iter().zip(fa) {
            if let Some(o) = f.as_object() {
                for (k, v) in o {
                    let m = v["mean"].as_f64().unwrap_or(0.0);
                    if m > 0.0 {
                        waits.entry(name.clone()).or_default().insert(k.clone(), m);
                    }
                }
            }
        }
    }
    Ok(SimResult {
        sim_version: v["sim_version"].as_str().unwrap_or_default().to_string(),
        iterations: st["iterations"].as_u64().unwrap_or(0),
        duration: st["duration"]["mean"].as_f64().unwrap_or(0.0),
        dps: serde_json::from_value(st["dps"].clone()).map_err(|e| e.to_string())?,
        character_dps: names.into_iter().zip(per).collect(),
        warnings: st["warnings"].clone(),
        failed_actions: st["failed_actions"].clone(),
        waits,
        profile: profile::read(st),
        final_stats: v["character_details"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| {
                        Some((c["name"].as_str()?.to_string(), final_stats(&c["snapshot"])))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        gear: v["character_details"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|c| Some((c["name"].as_str()?.to_string(), gear_of(c)?)))
                    .collect()
            })
            .unwrap_or_default(),
    })
}
