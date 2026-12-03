//! Community configurations from the KQM Sim Database (https://db.kqm.gg), the
//! database gcsim's own site reads. Each entry is a full gcsim configuration
//! (builds, rotation, energy, target) with its author and published result.

use serde::{Deserialize, Serialize};

pub const DB_URL: &str = "https://db.kqm.gg";

/// Query URL: entries whose team contains `character` (gcsim key), or all.
pub fn query_url(character: Option<&str>, limit: u32, skip: u32) -> String {
    let mut q = serde_json::json!({ "limit": limit, "skip": skip });
    if let Some(c) = character {
        q["query"] = serde_json::json!({ "summary.char_names": c });
    }
    let enc: String = q
        .to_string()
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect();
    format!("{DB_URL}/api/db?q={enc}")
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub config: String,
    pub description: String,
    pub submitter: String,
    /// Unix seconds.
    pub created: i64,
    pub share_key: String,
    /// gcsim keys, in config order.
    pub team: Vec<String>,
    /// Published mean DPS per target and its standard deviation (from total damage).
    pub published_dps: f64,
    pub target_count: u32,
    /// The database's own check that the entry still runs on current gcsim.
    #[serde(default)]
    pub valid: bool,
    /// Mean fight length of the published run, seconds (0 when unknown).
    #[serde(default)]
    pub sim_duration: f64,
}

/// Parses the database answer (`{ "data": [ … ] }`).
pub fn parse_entries(json: &str) -> Result<Vec<Entry>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let data = v["data"].as_array().ok_or("no data")?;
    Ok(data
        .iter()
        .filter_map(|e| {
            let s = &e["summary"];
            Some(Entry {
                id: e["_id"].as_str()?.to_string(),
                config: e["config"].as_str()?.to_string(),
                description: e["description"].as_str().unwrap_or_default().to_string(),
                submitter: e["submitter"].as_str().unwrap_or_default().to_string(),
                created: e["create_date"].as_i64().unwrap_or(0),
                share_key: e["share_key"].as_str().unwrap_or_default().to_string(),
                team: s["char_names"]
                    .as_array()?
                    .iter()
                    .filter_map(|c| c.as_str().map(str::to_string))
                    .collect(),
                published_dps: s["mean_dps_per_target"].as_f64()?,
                target_count: s["target_count"].as_u64().unwrap_or(1) as u32,
                valid: e["is_db_valid"].as_bool().unwrap_or(false),
                sim_duration: s["sim_duration"]["mean"].as_f64().unwrap_or(0.0),
            })
        })
        .collect())
}

/// Replaces the builds of the characters in `replace` (gcsim key → generated lines)
/// in a published configuration, keeping everything else (options, target, energy,
/// rotation). Characters are identified by their `char` line, in the order of
/// `team` (aliases such as "kazuha" are resolved that way).
pub fn swap_builds(
    config: &str,
    team: &[String],
    replace: &std::collections::BTreeMap<String, String>,
) -> Result<String, String> {
    // Alias used in the config → canonical key, from the order of `char` lines.
    let mut alias: Vec<(String, String)> = Vec::new();
    for line in config.lines() {
        let mut w = line.split_whitespace();
        if let (Some(a), Some("char")) = (w.next(), w.next()) {
            let i = alias.len();
            let key = team.get(i).ok_or("more characters than the team")?;
            alias.push((a.to_string(), key.clone()));
        }
    }
    if alias.len() != team.len() {
        return Err(format!(
            "{} character lines for a team of {}",
            alias.len(),
            team.len()
        ));
    }
    let canon = |a: &str| alias.iter().find(|(x, _)| x == a).map(|(_, k)| k.clone());
    let mut out = String::new();
    let mut done: std::collections::BTreeSet<String> = Default::default();
    for line in config.lines() {
        let mut w = line.split_whitespace();
        let first = w.next().unwrap_or_default();
        let second = w.next().unwrap_or_default();
        // `add weapon="…"`, `add set="…"`, `add stats …` (also written `weapon = "…"`).
        let third = w.next().unwrap_or_default();
        let build_line = second == "char"
            || (second == "add"
                && ["weapon", "set", "stats"].iter().any(|k| {
                    third == *k
                        || third.starts_with(&format!("{k}="))
                        || third.starts_with(&format!("{k} ="))
                }));
        match canon(first) {
            Some(k) if build_line && replace.contains_key(&k) => {
                if second == "char" && done.insert(k.clone()) {
                    // Generated lines name the character as the config does.
                    out.push_str(&replace[&k].replace(NAME, first));
                }
            }
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    Ok(out)
}

/// Placeholder for the character's name in generated build lines (see
/// [`crate::char_block`]).
pub const NAME: &str = "@@NAME@@";

/// Parses a user-supplied raw gcsim configuration into an [`Entry`] so it can be
/// ranked and optimized alongside KQM Sim Database rotations.
pub fn parse_custom_entry(id: String, description: String, config: &str) -> Result<Entry, String> {
    let mut team: Vec<String> = Vec::new();
    let mut targets: u32 = 0;
    let mut duration: f64 = 90.0;
    for raw in config.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut w = line.split_whitespace();
        let first = w.next().unwrap_or_default();
        let second = w.next().unwrap_or_default();
        if second == "char" && !first.is_empty() {
            let key = first.to_lowercase();
            if !team.contains(&key) {
                team.push(key);
            }
        } else if first == "target" {
            targets += 1;
        } else if first == "options" {
            for tok in line.split_whitespace() {
                if let Some(v) = tok.strip_prefix("duration=")
                    && let Ok(secs) = v.trim_end_matches(';').parse::<f64>()
                    && secs > 0.0
                {
                    duration = secs;
                }
            }
        }
    }
    if team.is_empty() || team.len() > 4 {
        return Err(format!(
            "expected 1 to 4 character lines in gcsim config, found {}",
            team.len()
        ));
    }
    let created = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Ok(Entry {
        id,
        config: config.to_string(),
        description,
        submitter: "custom".to_string(),
        created,
        share_key: String::new(),
        team,
        published_dps: 0.0,
        target_count: targets.max(1),
        valid: true,
        sim_duration: duration,
    })
}
