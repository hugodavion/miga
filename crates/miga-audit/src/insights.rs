//! Actionable items computed from the account: what to do next, ranked.
//!
//! Only factual findings (counts, missing pieces, unspent progress). Recommendations
//! that need damage numbers (best weapon, what to pull) come from the engine later.
//! Characters used in the player's saved in-game teams are treated as active and
//! ranked first.

use miga_account::Account;
use miga_gamedata::GameData;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum Action {
    /// Abyss period still open with stars left.
    AbyssStars {
        missing: i64,
        ends_at: Option<i64>,
    },
    TheaterStars {
        missing: i64,
    },
    /// Active character without weapon or artifacts.
    BuildCharacter {
        character: String,
        no_weapon: bool,
        artifacts: usize,
    },
    /// Equipped artifacts not at max level.
    LevelArtifacts {
        character: String,
        count: usize,
    },
    /// One piece short of a set bonus.
    CompleteSet {
        character: String,
        set: String,
        have: u8,
        need: u8,
    },
    /// 5★ weapons owned but equipped by nobody.
    UnusedWeapons {
        keys: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedAction {
    /// Lower is more urgent.
    pub priority: u8,
    /// The character is in a saved in-game team.
    pub active: bool,
    #[serde(flatten)]
    pub action: Action,
}

/// Per-character artifact quality summary.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildQuality {
    /// Crit Value of artifact substats: 2 × CRIT Rate + CRIT DMG, in percent points
    /// (community metric; ignores main stats).
    pub crit_value: f64,
    pub artifact_count: usize,
    pub max_level_count: usize,
}

fn max_artifact_level(rarity: u32) -> u32 {
    match rarity {
        5 => 20,
        4 => 16,
        3 => 12,
        2 => 4,
        _ => 4,
    }
}

pub fn build_quality(account: &Account, character: &str) -> BuildQuality {
    let mut cv = 0.0;
    let mut n = 0;
    let mut maxed = 0;
    for (_, a) in account.artifacts_of(character) {
        n += 1;
        if a.level >= max_artifact_level(a.rarity) {
            maxed += 1;
        }
        for s in &a.substats {
            match s.key.good_key() {
                "critRate_" => cv += 2.0 * s.value,
                "critDMG_" => cv += s.value,
                _ => {}
            }
        }
    }
    BuildQuality {
        crit_value: (cv * 10.0).round() / 10.0,
        artifact_count: n,
        max_level_count: maxed,
    }
}

pub fn actions(account: &Account, gd: &GameData) -> Vec<RankedAction> {
    let active: BTreeSet<&str> = account
        .extras
        .saved_teams
        .iter()
        .flat_map(|t| t.characters.iter().map(String::as_str))
        .collect();
    let now = account.extras.exported_at;
    let mut out = Vec::new();

    if let Some(a) = &account.extras.abyss {
        let open = match (now, a.end) {
            (Some(n), Some(e)) => n < e,
            _ => true,
        };
        if open && a.stars < a.max_stars {
            out.push(RankedAction {
                priority: 0,
                active: false,
                action: Action::AbyssStars {
                    missing: a.max_stars - a.stars,
                    ends_at: a.end,
                },
            });
        }
    }
    if let Some(t) = &account.extras.theater {
        if t.stars < t.max_stars {
            out.push(RankedAction {
                priority: 1,
                active: false,
                action: Action::TheaterStars {
                    missing: t.max_stars - t.stars,
                },
            });
        }
    }

    for c in &account.characters {
        if gd.character(&c.key).is_none() {
            continue;
        }
        let is_active = active.contains(c.key.as_str());
        let weapon = account.weapon_of(&c.key).is_some();
        let q = build_quality(account, &c.key);
        let rank = |base: u8| if is_active { base } else { base + 10 };

        if is_active && (!weapon || q.artifact_count < 5) {
            out.push(RankedAction {
                priority: rank(2),
                active: is_active,
                action: Action::BuildCharacter {
                    character: c.key.clone(),
                    no_weapon: !weapon,
                    artifacts: q.artifact_count,
                },
            });
        }
        let unleveled = q.artifact_count - q.max_level_count;
        if unleveled > 0 && (is_active || q.artifact_count >= 4) {
            out.push(RankedAction {
                priority: rank(3),
                active: is_active,
                action: Action::LevelArtifacts {
                    character: c.key.clone(),
                    count: unleveled,
                },
            });
        }
        let mut counts: BTreeMap<&str, u8> = BTreeMap::new();
        for (_, a) in account.artifacts_of(&c.key) {
            *counts.entry(a.set_key.as_str()).or_default() += 1;
        }
        for (set, have) in counts {
            let Some(sd) = gd.artifact_set(set) else {
                continue;
            };
            if let Some(need) = sd.set_bonus_counts.iter().copied().find(|n| *n == have + 1) {
                // Only flag the 4-piece gap, or a 2-piece gap when no other bonus is active.
                if need >= 4 || q.artifact_count < 5 {
                    out.push(RankedAction {
                        priority: rank(4),
                        active: is_active,
                        action: Action::CompleteSet {
                            character: c.key.clone(),
                            set: set.to_string(),
                            have,
                            need,
                        },
                    });
                }
            }
        }
    }

    let equipped: BTreeSet<&str> = account
        .weapons
        .iter()
        .filter(|w| w.equipped_by.is_some())
        .map(|w| w.key.as_str())
        .collect();
    let mut unused: Vec<String> = account
        .weapons
        .iter()
        .filter(|w| w.equipped_by.is_none() && !equipped.contains(w.key.as_str()))
        .filter(|w| gd.weapon(&w.key).is_some_and(|d| d.rarity == 5))
        .map(|w| w.key.clone())
        .collect();
    unused.sort();
    unused.dedup();
    if !unused.is_empty() {
        out.push(RankedAction {
            priority: 5,
            active: false,
            action: Action::UnusedWeapons { keys: unused },
        });
    }

    out.sort_by_key(|a| a.priority);
    out
}
