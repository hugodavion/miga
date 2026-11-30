//! What the export itself says needs doing, ranked. Facts read from the JSON only
//! (stars left, missing weapon or artifacts); what would raise damage is measured by
//! gcsim, never guessed here. Characters used in the player's saved in-game teams are
//! treated as active and ranked first.

use miga_account::Account;
use miga_gamedata::GameData;
use serde::Serialize;
use std::collections::BTreeSet;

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
    /// Active character without a weapon (gcsim cannot simulate it) or with fewer
    /// than 5 artifacts equipped.
    BuildCharacter {
        character: String,
        no_weapon: bool,
        artifacts: usize,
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
    if let Some(t) = &account.extras.theater
        && t.stars < t.max_stars
    {
        out.push(RankedAction {
            priority: 1,
            active: false,
            action: Action::TheaterStars {
                missing: t.max_stars - t.stars,
            },
        });
    }

    for c in &account.characters {
        if gd.character(&c.key).is_none() || !active.contains(c.key.as_str()) {
            continue;
        }
        let weapon = account.weapon_of(&c.key).is_some();
        let artifacts = account.artifacts_of(&c.key).count();
        if !weapon || artifacts < 5 {
            out.push(RankedAction {
                priority: 2,
                active: true,
                action: Action::BuildCharacter {
                    character: c.key.clone(),
                    no_weapon: !weapon,
                    artifacts,
                },
            });
        }
    }

    out.sort_by_key(|a| a.priority);
    out
}
