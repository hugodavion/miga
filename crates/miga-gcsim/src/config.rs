//! The player's account as a gcsim configuration: characters, weapons, artifacts
//! (main stats from the official table, substats as exported) and sets, swapped
//! into a published rotation; and the fight's length and number of fights.
//! Anything that cannot be translated exactly is refused with the reason.

use miga_account::Account;
use miga_gamedata::GameData;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::kqm;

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

/// Every gcsim character key that maps to GOOD key `good` (normally just
/// `[char_key(good)]`, plus `"lumine<element>"` alongside `"aether<element>"`
/// for the Traveler since GOOD exports do not record which twin was chosen).
pub fn char_keys(good: &str) -> Vec<String> {
    match good.strip_prefix("Traveler") {
        Some(ele) => {
            let e = ele.to_lowercase();
            vec![format!("aether{e}"), format!("lumine{e}")]
        }
        None => vec![good.to_lowercase()],
    }
}

/// Maps every gcsim character key the account can field (including both
/// `aether<element>` and `lumine<element>` for owned Traveler elements) to its
/// GOOD character key.
pub fn owned_key_map(acc: &Account) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for c in &acc.characters {
        for gk in char_keys(&c.key) {
            out.insert(gk, c.key.clone());
        }
    }
    out
}

/// Returns the exact gcsim character key used for GOOD key `good` inside `team`
/// (e.g. `"luminedendro"` when a KQM entry specifies Lumine, otherwise `char_key`).
pub fn char_key_in_team(good: &str, team: &[String]) -> String {
    for k in char_keys(good) {
        if team.iter().any(|t| t == &k) {
            return k;
        }
    }
    char_key(good)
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

/// Keys gcsim knows (`gamedata/gcsim_keys.json` for the pinned release, or
/// fetched from gcsim's catalog when a newer release is adopted).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Keys {
    pub characters: std::collections::BTreeSet<String>,
    pub weapons: std::collections::BTreeSet<String>,
    pub sets: std::collections::BTreeSet<String>,
    /// Names gcsim accepts for a weapon (`"homa"`) → its key (`"staffofhoma"`), read
    /// from gcsim's shortcut table. Empty in key files saved before it was read.
    #[serde(default)]
    pub weapon_aliases: std::collections::BTreeMap<String, String>,
    /// The same for artifact sets.
    #[serde(default)]
    pub set_aliases: std::collections::BTreeMap<String, String>,
    pub source: serde_json::Value,
}

/// Keys bundled with M.I.G.A. for [`crate::run::PINNED`].
pub fn embedded_keys() -> std::sync::Arc<Keys> {
    static EMBEDDED: std::sync::OnceLock<std::sync::Arc<Keys>> = std::sync::OnceLock::new();
    EMBEDDED
        .get_or_init(|| {
            std::sync::Arc::new(
                serde_json::from_str(include_str!("../../../gamedata/gcsim_keys.json"))
                    .expect("gcsim_keys.json is valid"),
            )
        })
        .clone()
}

fn active_keys_lock() -> &'static std::sync::RwLock<std::sync::Arc<Keys>> {
    static ACTIVE: std::sync::OnceLock<std::sync::RwLock<std::sync::Arc<Keys>>> =
        std::sync::OnceLock::new();
    ACTIVE.get_or_init(|| std::sync::RwLock::new(embedded_keys()))
}

/// Keys known to the active gcsim release.
pub fn keys() -> std::sync::Arc<Keys> {
    active_keys_lock()
        .read()
        .expect("gcsim keys lock")
        .clone()
}

/// Replaces the active gcsim key catalog (called when a newer gcsim release is adopted).
pub fn set_keys(k: Keys) {
    *active_keys_lock().write().expect("gcsim keys lock") = std::sync::Arc::new(k);
}

/// Restores the bundled key catalog for [`crate::run::PINNED`].
pub fn reset_keys() {
    *active_keys_lock().write().expect("gcsim keys lock") = embedded_keys();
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
    with_builds_in(gd, acc, &entry.config, &entry.team, mine)
}

/// Like [`with_account_builds`] on any configuration of the same team (e.g. the
/// published one already carrying the player's constellations and a fight length):
/// only the builds of `mine` (GOOD keys) are replaced.
pub fn with_builds_in(
    gd: &GameData,
    acc: &Account,
    config: &str,
    team: &[String],
    mine: &[String],
) -> Result<String, Vec<Problem>> {
    let mut replace = BTreeMap::new();
    let mut problems = Vec::new();
    for key in mine {
        let (block, p) = char_block(gd, acc, key, kqm::NAME);
        problems.extend(p);
        replace.insert(char_key_in_team(key, team), block);
    }
    if blocking(&problems) {
        return Err(problems);
    }
    kqm::swap_builds(config, team, &replace).map_err(|e| {
        vec![Problem::Action {
            character: String::new(),
            action: e,
        }]
    })
}

fn round(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

/// Rewrites an `options` line by dropping every `key=...` token from its code
/// portion (before `#` / `//` comments), optionally appending `set_value` right
/// before `;`, and preserving any trailing comment afterwards.
fn rewrite_options_line(line: &str, key_prefix: &str, set_value: Option<&str>) -> String {
    let (code, comment) = kqm::split_comment(line);
    let trimmed = code.trim_end();
    let had_semi = trimmed.ends_with(';');
    let mut parts: Vec<&str> = trimmed
        .trim_end_matches(';')
        .split_whitespace()
        .filter(|w| !w.starts_with(key_prefix))
        .collect();
    if let Some(val) = set_value {
        parts.push(val);
    }
    // If stripping the key left a bare `options;` with no remaining options, drop
    // the statement (keeping only any trailing comment) so gcsim never sees an empty `options;`.
    if parts.len() <= 1 {
        return comment.to_string();
    }
    let mut out = parts.join(" ");
    if had_semi || set_value.is_some() {
        out.push(';');
    }
    if !comment.is_empty() {
        out.push(' ');
        out.push_str(comment);
    }
    out
}

/// Returns true when `line`'s non-comment code starts with the keyword `kw` as a
/// standalone token (e.g. `"options"` or `"target"`).
fn starts_with_keyword(line: &str, kw: &str) -> bool {
    kqm::strip_comment(line).split_whitespace().next() == Some(kw)
}

/// The same configuration with `n` simulated fights (the `iteration=` option).
pub fn with_iterations(config: &str, n: u32) -> String {
    let mut out = String::new();
    let mut done = false;
    let set = format!("iteration={n}");
    for line in config.lines() {
        if starts_with_keyword(line, "options") {
            let val = if !done {
                done = true;
                Some(set.as_str())
            } else {
                None
            };
            // Strip any `iteration=` on subsequent `options` lines too so later
            // lines in multi-options KQM configs cannot override our value.
            out.push_str(&rewrite_options_line(line, "iteration=", val));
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
    let set = format!("duration={seconds:.0}");
    for line in config.lines() {
        if starts_with_keyword(line, "target") {
            // Code part (before any "#" or "//" comment): drop `hp=…`, keep the ";".
            let (code, comment) = kqm::split_comment(line);
            let had_semi = code.trim_end().ends_with(';');
            let kept: Vec<&str> = code
                .trim_end()
                .trim_end_matches(';')
                .split_whitespace()
                .filter(|w| !w.starts_with("hp="))
                .collect();
            out.push_str(&kept.join(" "));
            if had_semi {
                out.push(';');
            }
            if !comment.is_empty() {
                out.push(' ');
                out.push_str(comment);
            }
        } else if starts_with_keyword(line, "options") {
            let val = if !done {
                done = true;
                Some(set.as_str())
            } else {
                None
            };
            out.push_str(&rewrite_options_line(line, "duration=", val));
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
