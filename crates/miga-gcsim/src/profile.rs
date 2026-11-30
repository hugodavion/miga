//! What a team does, as gcsim measures it: reactions per fight, amplified damage,
//! damage by element and auras on the target. Measurements only: M.I.G.A. never
//! turns them into a label ("freeze team"…), which gcsim does not provide.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A team's combat profile, means over the simulated fights.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    /// gcsim reaction name → reactions per fight. Variants by trigger element are
    /// merged (`crystallize-hydro` and `crystallize-pyro` count as `crystallize`).
    pub reactions: BTreeMap<String, f64>,
    /// Amplifying reaction (`vaporize`, `melt`) → share of the team's damage
    /// it amplified, 0–1.
    pub amplified: BTreeMap<String, f64>,
    /// Element (gcsim name: `cryo`, `pyro`, …) → share of the team's damage, 0–1.
    pub elements: BTreeMap<String, f64>,
    /// Aura (`hydro`, `frozen`, …) → share of the fight it is on the first target, 0–1.
    pub auras: BTreeMap<String, f64>,
}

fn means(v: &serde_json::Value) -> BTreeMap<String, f64> {
    v["sources"]
        .as_object()
        .map(|o| {
            o.iter()
                .map(|(k, s)| (k.clone(), s["mean"].as_f64().unwrap_or(0.0)))
                .collect()
        })
        .unwrap_or_default()
}

/// Reads the profile from gcsim's `statistics` object.
pub fn read(st: &serde_json::Value) -> Profile {
    let total = st["dps"]["mean"].as_f64().unwrap_or(0.0);
    let share = |v: f64| if total > 0.0 { v / total } else { 0.0 };
    let mut p = Profile::default();
    for per_char in st["source_reactions"].as_array().into_iter().flatten() {
        for (k, v) in means(per_char) {
            let key = match k.split_once('-') {
                Some((head, _)) if head == "crystallize" || head == "swirl" => head.to_string(),
                _ => k,
            };
            *p.reactions.entry(key).or_default() += v;
        }
    }
    for per_char in st["source_dps"].as_array().into_iter().flatten() {
        for (k, v) in means(per_char) {
            for amp in ["vaporize", "melt"] {
                if k.ends_with(&format!("({amp})")) {
                    *p.amplified.entry(amp.to_string()).or_default() += share(v);
                }
            }
        }
    }
    if let Some(o) = st["element_dps"].as_object() {
        for (k, s) in o {
            let v = share(s["mean"].as_f64().unwrap_or(0.0));
            if v > 0.0 {
                p.elements.insert(k.clone(), v);
            }
        }
    }
    if let Some(first) = st["target_aura_uptime"].as_array().and_then(|a| a.first()) {
        p.auras = means(first)
            .into_iter()
            .map(|(k, v)| (k, v / 100.0))
            .collect();
    }
    p
}
