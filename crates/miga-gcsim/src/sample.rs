//! Reads the file gcsim writes with `-sample`: the log of ONE simulated fight.
//! Only the actions the fight really executed are kept, as a measure of that fight
//! (nothing is guessed from the rotation script).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// gcsim counts 60 frames per second.
const FRAMES_PER_SECOND: f64 = 60.0;

/// One action gcsim executed during the sample fight.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SampleAction {
    /// GOOD key when known, otherwise gcsim's own name, unchanged.
    pub character: String,
    /// gcsim's action name (`skill`, `attack`, …), unchanged.
    pub action: String,
    /// The action's parameters as gcsim logged them (`hold=1`, `collision=0`), unchanged.
    pub params: Vec<String>,
    /// Seconds since the start of the fight.
    pub at: f64,
}

/// The actions of one sample fight, with what is needed to label it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RotationSample {
    pub seed: String,
    pub sim_version: String,
    /// Seconds of the last action.
    pub duration: f64,
    pub actions: Vec<SampleAction>,
}

/// Extracts the executed actions from a gcsim `-sample` file. `by_key` maps gcsim's
/// character names to GOOD keys; a name it does not know is kept as gcsim wrote it.
pub fn read_sample(
    json: &str,
    sim_version: &str,
    by_key: &BTreeMap<String, String>,
) -> Result<RotationSample, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let names: Vec<String> = v["character_details"]
        .as_array()
        .map(|a| a.iter().map(|c| c["name"].as_str().unwrap_or("").to_string()).collect())
        .unwrap_or_default();
    // gcsim writes the seed as a string; accept a number too rather than fail.
    let seed = match &v["seed"] {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    };
    let mut actions = Vec::new();
    for l in v["logs"].as_array().into_iter().flatten() {
        if l["event"] != "action" {
            continue;
        }
        let Some(rest) = l["msg"].as_str().and_then(|m| m.strip_prefix("executed ")) else {
            continue;
        };
        // `skill[hold=1]` → action `skill`, params `hold=1`.
        let (action, params) = match rest.split_once('[') {
            Some((a, p)) => (
                a,
                p.trim_end_matches(']')
                    .split(',')
                    .map(|s| s.trim().to_string())
                    // `skill[]` has no params, not one empty one.
                    .filter(|s| !s.is_empty())
                    .collect(),
            ),
            None => (rest, Vec::new()),
        };
        // A swap is shown by the change of character, not as an action.
        if action == "swap" {
            continue;
        }
        // Who and when must be in the log: an action is left out rather than given to
        // the first character or put at 0 s.
        let (Some(idx), Some(frame)) = (l["char_index"].as_u64(), l["frame"].as_f64()) else {
            continue;
        };
        let Some(name) = names.get(idx as usize).cloned() else {
            continue;
        };
        actions.push(SampleAction {
            character: by_key.get(&name).cloned().unwrap_or(name),
            action: action.to_string(),
            params,
            at: frame / FRAMES_PER_SECOND,
        });
    }
    let duration = actions.last().map(|a| a.at).unwrap_or(0.0);
    Ok(RotationSample { seed, sim_version: sim_version.to_string(), duration, actions })
}
