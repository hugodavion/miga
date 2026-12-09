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

/// Splits a gcsim line into `(code, comment)` at the earliest `#` or `//` marker.
pub(crate) fn split_comment(line: &str) -> (&str, &str) {
    let hash = line.find('#');
    let slash = line.find("//");
    let idx = match (hash, slash) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    match idx {
        Some(i) => (&line[..i], &line[i..]),
        None => (line, ""),
    }
}

/// Returns the non-comment portion of a gcsim configuration line.
pub(crate) fn strip_comment(line: &str) -> &str {
    split_comment(line).0
}

/// Maps common gcsim short set aliases found in KQM DB configs to canonical
/// lowercase gcsim set keys. Unknown inputs are returned lowercased as-is.
pub(crate) fn canonical_set_key(raw: &str) -> String {
    let s = raw.trim().to_lowercase();
    match s.as_str() {
        "ap" | "petra" => "archaicpetra",
        "aubade" => "aubadeofmorningstarandmoon",
        "bs" | "blizzard" => "blizzardstrayer",
        "cg" => "celestialgift",
        "cw" | "cwof" | "crimson" => "crimsonwitchofflames",
        "deepwood" | "dw" | "dm" => "deepwoodmemories",
        "eosf" | "esf" | "emblem" => "emblemofseveredfate",
        "exile" => "theexile",
        "finale" | "fotdg" | "galleries" => "finaleofthedeepgalleries",
        "fohw" | "whimsy" => "fragmentofharmonicwhimsy",
        "fopl" | "flop" => "flowerofparadiselost",
        "gd" | "gilded" => "gildeddreams",
        "glad" | "gladiator" => "gladiatorsfinale",
        "gt" | "troupe" => "goldentroupe",
        "husk" | "hood" => "huskofopulentdreams",
        "ins" | "inst" => "instructor",
        "lno" | "oath" => "longnightsoath",
        "mh" | "hunter" => "marechausseehunter",
        "nighttime" | "nw" => "nighttimewhispersintheechoingwoods",
        "no" | "noblesse" => "noblesseoblige",
        "notsu" => "nightoftheskysunveiling",
        "oc" | "codex" => "obsidiancodex",
        "ohc" | "clam" => "oceanhuedclam",
        "pf" => "paleflame",
        "risingwinds" => "adaycarvedfromrisingwinds",
        "scroll" | "cinder" => "scrolloftheheroofcindercity",
        "shime" | "sr" => "shimenawasreminiscence",
        "sms" => "silkenmoonsserenade",
        "sodp" => "songofdayspast",
        "tf" => "thunderingfury",
        "tom" | "totm" | "tenacity" => "tenacityofthemillelith",
        "ur" | "reverie" => "unfinishedreverie",
        "vv" | "viridescent" => "viridescentvenerer",
        "wt" | "wanderer" => "wandererstroupe",
        _ => return s,
    }
    .to_string()
}

/// Maps common gcsim short weapon aliases found in KQM DB configs to canonical
/// lowercase gcsim weapon keys. Unknown inputs are returned lowercased as-is.
pub(crate) fn canonical_weapon_key(raw: &str) -> String {
    let w = raw.trim().to_lowercase();
    match w.as_str() {
        "alleyflash" => "thealleyflash",
        "aquamarine" => "makhairaaquamarine",
        "ballad" | "fjords" => "balladofthefjords",
        "blacksword" => "theblacksword",
        "catch" => "thecatch",
        "elegy" => "elegyfortheend",
        "eshu" => "calamityofeshu",
        "evenstar" => "wanderingevenstar",
        "favbow" => "favoniuswarbow",
        "favcodex" => "favoniuscodex",
        "favgs" | "favgreatsword" => "favoniusgreatsword",
        "favlance" | "favspear" => "favoniuslance",
        "favsword" => "favoniussword",
        "festering" => "festeringdesire",
        "finale" => "finaleofthedeep",
        "hakushin" => "hakushinring",
        "harbinger" | "hod" => "harbingerofdawn",
        "key" => "keyofkhajnisut",
        "kitain" => "kitaincrossspear",
        "oathsworn" => "oathsworneye",
        "pamber" | "protoamber" => "prototypeamber",
        "sacbow" => "sacrificialbow",
        "sacfrags" => "sacrificialfragments",
        "sacgs" => "sacrificialgreatsword",
        "sacjade" => "sacrificialjade",
        "sacsword" => "sacrificialsword",
        "sapwood" => "sapwoodblade",
        "serpent" => "serpentspine",
        "splendor" => "splendoroftranquilwaters",
        "stringless" => "thestringless",
        "tfd" => "athousandfloatingdreams",
        "ttds" => "thrillingtalesofdragonslayers",
        "twilight" => "fadingtwilight",
        "umbrella" => "toukaboushigure",
        "uomms" => "ultimateoverlordsmegamagicsword",
        "vhunt" => "theviridescenthunt",
        "widsith" => "thewidsith",
        "xiphos" => "xiphosmoonlight",
        _ => return w,
    }
    .to_string()
}

/// Extracts the `+params=[...]` clause from the non-comment part of a gcsim line.
fn extract_params(code: &str) -> Option<String> {
    let start = code.find("+params=[")?;
    let rest = &code[start..];
    let end = rest.find(']')?;
    Some(rest[..=end].to_string())
}

/// Extracts the quoted value of `attr="..."` (tolerating spaces around `=`).
fn extract_quoted_attr(code: &str, attr: &str) -> Option<String> {
    let mut search = code;
    while let Some(pos) = search.find(attr) {
        let after = search[pos + attr.len()..].trim_start();
        if let Some(after_eq) = after.strip_prefix('=') {
            let after_eq = after_eq.trim_start();
            if let Some(inner) = after_eq.strip_prefix('"')
                && let Some(end) = inner.find('"')
            {
                return Some(inner[..end].to_string());
            }
        }
        search = &search[pos + attr.len()..];
    }
    None
}

/// Appends `params` (e.g. `+params=[start_hp=1]`) right before the trailing `;`
/// of a single generated gcsim line.
fn append_params_to_line(line: &str, params: &str) -> String {
    let trimmed = line.trim_end();
    if let Some(stem) = trimmed.strip_suffix(';') {
        format!("{stem} {params};")
    } else {
        format!("{trimmed} {params}")
    }
}

/// Injects preserved KQM `+params=[...]` clauses into a generated character block:
/// always onto the `char` line, and onto `add weapon` / `add set` lines whenever
/// the player's equipped weapon or set matches the published config's key.
fn inject_preserved_params(
    block: &str,
    char_params: Option<&str>,
    weapon_params: Option<(&str, &str)>,
    set_params: &std::collections::BTreeMap<String, String>,
) -> String {
    if char_params.is_none() && weapon_params.is_none() && set_params.is_empty() {
        return block.to_string();
    }
    let mut out = String::with_capacity(block.len() + 64);
    for line in block.lines() {
        let mut w = line.split_whitespace();
        let _first = w.next().unwrap_or_default();
        let second = w.next().unwrap_or_default();
        if second == "char"
            && let Some(p) = char_params
        {
            out.push_str(&append_params_to_line(line, p));
            out.push('\n');
            continue;
        }
        if second == "add" {
            if let Some((orig_wp, p)) = weapon_params
                && let Some(new_wp) = extract_quoted_attr(line, "weapon")
                && canonical_weapon_key(&new_wp) == orig_wp
            {
                out.push_str(&append_params_to_line(line, p));
                out.push('\n');
                continue;
            }
            if !set_params.is_empty()
                && let Some(new_set) = extract_quoted_attr(line, "set")
                && let Some(p) = set_params.get(&canonical_set_key(&new_set))
            {
                out.push_str(&append_params_to_line(line, p));
                out.push('\n');
                continue;
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// Replaces the builds of the characters in `replace` (gcsim key → generated lines)
/// in a published configuration, keeping everything else (options, target, energy,
/// rotation) as well as character/matching-gear `+params=[...]` clauses.
/// Characters are identified by their `char` line, in the order of `team`
/// (aliases such as "kazuha" are resolved that way).
pub fn swap_builds(
    config: &str,
    team: &[String],
    replace: &std::collections::BTreeMap<String, String>,
) -> Result<String, String> {
    // Alias used in the config → canonical key, from the order of active `char` lines.
    let mut alias: Vec<(String, String)> = Vec::new();
    for line in config.lines() {
        let code = strip_comment(line);
        let mut w = code.split_whitespace();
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

    // Pre-scan active build lines to preserve `+params=[...]` for each character
    // (char start state like `start_hp=1` / `start_serpents_subtlety=100`, plus
    // matching weapon/set pre-stacks like Serpent Spine `stacks=5` or Husk `stacks=4`).
    let mut char_params: std::collections::BTreeMap<String, String> = Default::default();
    let mut weapon_params: std::collections::BTreeMap<String, (String, String)> =
        Default::default();
    let mut set_params: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        Default::default();
    for line in config.lines() {
        let code = strip_comment(line);
        let Some(p) = extract_params(code) else {
            continue;
        };
        let mut w = code.split_whitespace();
        let first = w.next().unwrap_or_default();
        let second = w.next().unwrap_or_default();
        let Some(k) = canon(first) else { continue };
        if second == "char" {
            char_params.entry(k).or_insert(p);
        } else if second == "add" {
            if let Some(wp) = extract_quoted_attr(code, "weapon") {
                weapon_params
                    .entry(k)
                    .or_insert_with(|| (canonical_weapon_key(&wp), p));
            } else if let Some(st) = extract_quoted_attr(code, "set") {
                set_params
                    .entry(k)
                    .or_default()
                    .entry(canonical_set_key(&st))
                    .or_insert(p);
            }
        }
    }

    let mut out = String::new();
    let mut done: std::collections::BTreeSet<String> = Default::default();
    let empty_sets: std::collections::BTreeMap<String, String> = Default::default();
    for line in config.lines() {
        let code = strip_comment(line);
        let mut w = code.split_whitespace();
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
                    // Generated lines name the character as the config does and keep
                    // combat-start `+params=[...]` from the published config.
                    let block = replace[&k].replace(NAME, first);
                    let wp = weapon_params
                        .get(&k)
                        .map(|(w, p)| (w.as_str(), p.as_str()));
                    let sp = set_params.get(&k).unwrap_or(&empty_sets);
                    out.push_str(&inject_preserved_params(
                        &block,
                        char_params.get(&k).map(String::as_str),
                        wp,
                        sp,
                    ));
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

/// The alias each team member goes by in `config`, in the order of the active `char`
/// lines (the same rule as [`swap_builds`]): `(alias, team key)`. Empty when the
/// config has more `char` lines than the team.
fn config_aliases(config: &str, team: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in config.lines() {
        let mut w = strip_comment(line).split_whitespace();
        if let (Some(a), Some("char")) = (w.next(), w.next()) {
            match team.get(out.len()) {
                Some(key) => out.push((a.to_string(), key.clone())),
                None => return Vec::new(),
            }
        }
    }
    out
}

/// Replaces the digits that follow `prefix` (e.g. `cons=`) in `code`, once. `code`
/// is unchanged when the prefix is absent.
fn set_number_after(code: &str, prefix: &str, value: &str) -> String {
    let Some(at) = code.find(prefix) else {
        return code.to_string();
    };
    let start = at + prefix.len();
    let end = code[start..]
        .find(|c: char| !c.is_ascii_digit() && c != '/')
        .map_or(code.len(), |i| start + i);
    format!("{}{}{}", &code[..start], value, &code[end..])
}

/// The published configuration with the constellations of the listed members set to
/// the player's (`cons`: team key → constellation). Only the `char` line of each
/// listed member changes: the rest (gear, rotation, comments) stays as published.
pub fn with_constellations(
    config: &str,
    team: &[String],
    cons: &std::collections::BTreeMap<String, u32>,
) -> String {
    let aliases = config_aliases(config, team);
    let mut out = String::new();
    for line in config.lines() {
        let (code, comment) = split_comment(line);
        let mut w = code.split_whitespace();
        let first = w.next().unwrap_or_default();
        let is_char = w.next() == Some("char");
        let key = aliases.iter().find(|(a, _)| a == first).map(|(_, k)| k);
        match key.and_then(|k| cons.get(k)) {
            Some(n) if is_char => {
                out.push_str(&set_number_after(code, "cons=", &n.to_string()));
                out.push_str(comment);
            }
            _ => out.push_str(line),
        }
        out.push('\n');
    }
    out
}

/// The published configuration with `member`'s weapon line rewritten: the weapon
/// named `weapon` when given (else the published one), at refinement `refine` and
/// level 90/90. `+params=[...]` and comments stay. `member` is a team key.
pub fn with_member_weapon(
    config: &str,
    team: &[String],
    member: &str,
    weapon: Option<&str>,
    refine: u32,
) -> String {
    let aliases = config_aliases(config, team);
    let mut out = String::new();
    for line in config.lines() {
        let (code, comment) = split_comment(line);
        let mut w = code.split_whitespace();
        let first = w.next().unwrap_or_default();
        let second = w.next().unwrap_or_default();
        let third = w.next().unwrap_or_default();
        let mine = aliases.iter().any(|(a, k)| a == first && k == member);
        if mine && second == "add" && third.starts_with("weapon") {
            let mut c = set_number_after(code, "refine=", &refine.to_string());
            c = set_number_after(&c, "lvl=", "90/90");
            if let Some(name) = weapon
                && let Some(old) = extract_quoted_attr(&c, "weapon")
            {
                c = c.replacen(&format!("\"{old}\""), &format!("\"{name}\""), 1);
            }
            out.push_str(&c);
            out.push_str(comment);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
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
        let line = strip_comment(raw).trim();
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
