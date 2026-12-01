//! Bridge to gcsim, the community combat simulator (https://github.com/genshinsim/gcsim).
//!
//! gcsim is AGPL and is never linked or copied: M.I.G.A. writes a configuration file
//! in gcsim's documented text format, runs the official gcsim program as a separate
//! process, and reads its JSON result.
//!
//! - [`config`]: the player's real characters, weapons and artifacts → gcsim config.
//! - [`read_result`]: the parts of gcsim's result M.I.G.A. shows.
//!
//! Anything that cannot be translated exactly is refused with the reason.

use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

pub mod analysis;
pub mod kqm;
pub mod net;
pub mod optimize;
pub mod profile;
pub mod run;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Problem {
    /// The character is not in the account.
    NotOwned {
        character: String,
    },
    /// No gcsim key for this character (not implemented in gcsim, or another name).
    CharacterUnknown {
        character: String,
    },
    /// No weapon equipped in the export: gcsim needs one.
    NoWeapon {
        character: String,
    },
    WeaponUnknown {
        character: String,
        weapon: String,
    },
    /// A set that gcsim does not know (the build cannot be simulated exactly).
    SetUnknown {
        character: String,
        set: String,
    },
    /// An action with no exact gcsim equivalent.
    Action {
        character: String,
        action: String,
    },
    StatUnknown {
        character: String,
        stat: String,
    },
}

/// Max level for an ascension phase (game rule: 20/40/50/60/70/80/90).
fn max_level(level: u32, ascension: u32) -> u32 {
    let caps = [20, 40, 50, 60, 70, 80, 90];
    let cap = caps.get(ascension as usize).copied().unwrap_or(90);
    cap.max(level)
}

/// gcsim character key. gcsim uses the lowercase name; the Traveler is
/// "aether<element>" or "lumine<element>" (the export does not say which: Aether).
pub fn char_key(good: &str) -> String {
    match good.strip_prefix("Traveler") {
        Some(ele) => format!("aether{}", ele.to_lowercase()),
        None => good.to_lowercase(),
    }
}

/// Engine stat key → gcsim stat name (values are fractions for percentages).
fn stat_name(k: &str) -> Option<&'static str> {
    Some(match k {
        "hp" => "hp",
        "hp_" => "hp%",
        "atk" => "atk",
        "atk_" => "atk%",
        "def" => "def",
        "def_" => "def%",
        "enerRech_" => "er",
        "eleMas" => "em",
        "critRate_" => "cr",
        "critDMG_" => "cd",
        "heal_" => "heal",
        "physical_dmg_" => "phys%",
        "pyro_dmg_" => "pyro%",
        "hydro_dmg_" => "hydro%",
        "electro_dmg_" => "electro%",
        "cryo_dmg_" => "cryo%",
        "anemo_dmg_" => "anemo%",
        "geo_dmg_" => "geo%",
        "dendro_dmg_" => "dendro%",
        _ => return None,
    })
}

#[derive(Debug, Clone)]
pub struct Settings {
    pub iterations: u32,
    /// Seconds of combat.
    pub duration: f64,
    pub enemy_level: u32,
    pub enemy_res: f64,
    /// Frames between swap input and the next character (gcsim default 1).
    pub swap_delay: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            iterations: 1000,
            duration: 90.0,
            enemy_level: 100,
            enemy_res: 0.1,
            swap_delay: 1,
        }
    }
}

/// Keys gcsim knows (`gamedata/gcsim_keys.json`, from its catalog).
#[derive(Debug, Deserialize)]
pub struct Keys {
    pub characters: std::collections::BTreeSet<String>,
    pub weapons: std::collections::BTreeSet<String>,
    pub sets: std::collections::BTreeSet<String>,
    pub source: serde_json::Value,
}

pub fn keys() -> &'static Keys {
    static K: std::sync::OnceLock<Keys> = std::sync::OnceLock::new();
    K.get_or_init(|| {
        serde_json::from_str(include_str!("../../../gamedata/gcsim_keys.json"))
            .expect("gcsim_keys.json is valid")
    })
}

/// gcsim build lines (char, weapon, sets, artifact stats) of one character of the
/// account, named `name` in the configuration. Problems that prevent simulating
/// (character not owned or unknown to gcsim, weapon unknown) come back as errors;
/// an unknown set is reported but its stats still count.
pub fn char_block(gd: &GameData, acc: &Account, key: &str, name: &str) -> (String, Vec<Problem>) {
    let k = keys();
    let mut out = String::new();
    let mut problems = Vec::new();
    let Some(ch) = acc.character(key) else {
        problems.push(Problem::NotOwned {
            character: key.to_string(),
        });
        return (out, problems);
    };
    if !k.characters.contains(&char_key(key)) {
        problems.push(Problem::CharacterUnknown {
            character: key.to_string(),
        });
        return (out, problems);
    }
    let _ = writeln!(
        out,
        "{name} char lvl={}/{} cons={} talent={},{},{};",
        ch.level,
        max_level(ch.level, ch.ascension),
        ch.constellation,
        ch.talents.auto,
        ch.talents.skill,
        ch.talents.burst
    );
    if let Some((_, w)) = acc.weapon_of(key) {
        let wk = w.key.to_lowercase();
        if k.weapons.contains(&wk) {
            let _ = writeln!(
                out,
                "{name} add weapon=\"{wk}\" refine={} lvl={}/{};",
                w.refinement,
                w.level,
                max_level(w.level, w.ascension)
            );
        } else {
            problems.push(Problem::WeaponUnknown {
                character: key.to_string(),
                weapon: w.key.clone(),
            });
        }
    } else {
        problems.push(Problem::NoWeapon {
            character: key.to_string(),
        });
    }
    let arts: Vec<_> = acc.artifacts_of(key).map(|(_, a)| a).collect();
    let mut sets: BTreeMap<&str, u32> = BTreeMap::new();
    for a in &arts {
        *sets.entry(a.set_key.as_str()).or_default() += 1;
    }
    for (set, n) in sets.iter().filter(|(_, n)| **n >= 2) {
        let sk = set.to_lowercase();
        if k.sets.contains(&sk) {
            let _ = writeln!(out, "{name} add set=\"{sk}\" count={};", (*n).min(4));
        } else {
            problems.push(Problem::SetUnknown {
                character: key.to_string(),
                set: set.to_string(),
            });
        }
    }
    // Artifact stats, summed per stat: main stats from the official table of the
    // game data (rarity, level), substats as exported. gcsim takes them as numbers.
    let mut sum: BTreeMap<&'static str, f64> = BTreeMap::new();
    let mut add = |stat: &str, value: f64, problems: &mut Vec<Problem>| match stat_name(stat) {
        Some(n) => {
            *sum.entry(n).or_default() += if stat.ends_with('_') {
                value / 100.0
            } else {
                value
            }
        }
        None => problems.push(Problem::StatUnknown {
            character: key.to_string(),
            stat: stat.to_string(),
        }),
    };
    for a in &arts {
        let main = a.main_stat.good_key();
        match gd
            .artifact_main
            .get(&a.rarity.to_string())
            .and_then(|m| m.get(main))
            .and_then(|v| v.get(a.level as usize))
        {
            // The table is already in fractions for % stats.
            Some(v) => add(
                main,
                if main.ends_with('_') { v * 100.0 } else { *v },
                &mut problems,
            ),
            None => problems.push(Problem::StatUnknown {
                character: key.to_string(),
                stat: format!("{main} ({}★ +{})", a.rarity, a.level),
            }),
        }
        for sub in &a.substats {
            add(sub.key.good_key(), sub.value, &mut problems);
        }
    }
    if !sum.is_empty() {
        let stats: Vec<String> = sum
            .iter()
            .map(|(k, v)| format!("{k}={}", round(*v)))
            .collect();
        let _ = writeln!(out, "{name} add stats {};", stats.join(" "));
    }
    (out, problems)
}

/// What the pinned gcsim cannot simulate in the account: characters it does not
/// know yet, and equipped weapons, sets or stats it does not know. Characters with
/// no weapon are left out (the export, not gcsim, is missing something).
pub fn account_gaps(gd: &GameData, acc: &Account) -> Vec<Problem> {
    acc.characters
        .iter()
        .filter(|c| gd.character(&c.key).is_some())
        .flat_map(|c| char_block(gd, acc, &c.key, "x").1)
        .filter(|p| !matches!(p, Problem::NoWeapon { .. }))
        .collect()
}

/// Whether these problems prevent the simulation: all do. A set, weapon or stat
/// gcsim does not know would leave part of the build out and give a wrong number.
pub fn blocking(problems: &[Problem]) -> bool {
    !problems.is_empty()
}

/// gcsim configuration for a team of the player's account and an action script.
pub fn config(
    gd: &GameData,
    acc: &Account,
    team: &[String],
    actions: &str,
    s: &Settings,
) -> Result<String, Vec<Problem>> {
    let mut out = String::new();
    let mut problems = Vec::new();
    let _ = writeln!(out, "# Generated by M.I.G.A. from the player's account.");
    let _ = writeln!(
        out,
        "options iteration={} duration={} swap_delay={};",
        s.iterations, s.duration, s.swap_delay
    );
    let _ = writeln!(out, "target lvl={} resist={};", s.enemy_level, s.enemy_res);
    for key in team {
        let (block, p) = char_block(gd, acc, key, &char_key(key));
        out.push_str(&block);
        problems.extend(p);
    }
    // The character on the field at the start: the first one to act.
    if let Some(first) = actions.split_whitespace().next() {
        let _ = writeln!(out, "active {first};");
    }
    let _ = writeln!(out, "\nwhile 1 {{\n{actions}}}");
    if blocking(&problems) {
        Err(problems)
    } else {
        Ok(out)
    }
}

/// A published community configuration with the builds of the player's characters
/// (those listed in `mine`, GOOD keys) in place of the published ones. Rotation,
/// energy, target and options stay as published.
pub fn with_account_builds(
    gd: &GameData,
    acc: &Account,
    entry: &kqm::Entry,
    mine: &[String],
) -> Result<String, Vec<Problem>> {
    let mut replace = BTreeMap::new();
    let mut problems = Vec::new();
    for key in mine {
        let (block, p) = char_block(gd, acc, key, kqm::NAME);
        problems.extend(p);
        replace.insert(char_key(key), block);
    }
    if blocking(&problems) {
        return Err(problems);
    }
    kqm::swap_builds(&entry.config, &entry.team, &replace).map_err(|e| {
        vec![Problem::Action {
            character: String::new(),
            action: e,
        }]
    })
}

fn round(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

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
    })
}

/// The same configuration with `n` simulated fights (the `iteration=` option).
pub fn with_iterations(config: &str, n: u32) -> String {
    let mut out = String::new();
    let mut done = false;
    for line in config.lines() {
        let t = line.trim_start();
        if !done && t.starts_with("options") {
            done = true;
            let parts: Vec<&str> = line
                .split_whitespace()
                .filter(|w| !w.starts_with("iteration="))
                .collect();
            let mut l = parts.join(" ");
            let semi = l.ends_with(';');
            if semi {
                l.pop();
            }
            l.push_str(&format!(" iteration={n};"));
            out.push_str(&l);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    if !done {
        out = format!("options iteration={n};\n{out}");
    }
    out
}

/// The same configuration as a fixed-length fight: `hp=` is removed from target
/// lines (a published "kill a 999,999,999 HP target" run lasts as long as the
/// builds need) and `duration=` set, so DPS stays comparable across accounts.
pub fn with_duration(config: &str, seconds: f64) -> String {
    let mut out = String::new();
    let mut done = false;
    for line in config.lines() {
        let t = line.trim_start();
        if t.starts_with("target") {
            // Code part (before any "#" comment): drop `hp=…`, keep the ";".
            let (code, comment) = match line.find('#') {
                Some(i) => (&line[..i], &line[i..]),
                None => (line, ""),
            };
            let had_semi = code.trim_end().ends_with(';');
            let kept: Vec<String> = code
                .trim_end()
                .trim_end_matches(';')
                .split_whitespace()
                .filter(|w| !w.starts_with("hp="))
                .map(str::to_string)
                .collect();
            out.push_str(&kept.join(" "));
            if had_semi {
                out.push(';');
            }
            if !comment.is_empty() {
                out.push(' ');
                out.push_str(comment);
            }
        } else if !done && t.starts_with("options") {
            done = true;
            let parts: Vec<&str> = line
                .split_whitespace()
                .filter(|w| !w.starts_with("duration="))
                .collect();
            let mut l = parts.join(" ");
            if l.ends_with(';') {
                l.pop();
            }
            l.push_str(&format!(" duration={seconds:.0};"));
            out.push_str(&l);
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    if !done {
        out = format!("options duration={seconds:.0};\n{out}");
    }
    out
}
