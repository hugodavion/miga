//! Account state beyond GOOD, read from exporter extensions (Leyline `gi_*` keys).
//!
//! Every field is optional: other exporters do not write them. Timestamps are Unix
//! seconds. Free-text fields chosen by the player (team names) stay local and are
//! never logged.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extras {
    /// When the export was made (Unix seconds).
    pub exported_at: Option<i64>,
    pub resin: Option<Resin>,
    pub abyss: Option<Progress>,
    pub theater: Option<Progress>,
    pub welkin_days: Option<i64>,
    pub realm_currency: Option<Gauge>,
    pub transformer_ready_at: Option<i64>,
    pub expeditions: Vec<Expedition>,
    /// Teams saved in the in-game party setup.
    pub saved_teams: Vec<SavedTeam>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Resin {
    pub value: i64,
    /// When the next point regenerates.
    pub next_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub stars: i64,
    pub max_stars: i64,
    pub start: Option<i64>,
    pub end: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gauge {
    pub value: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expedition {
    pub character: String,
    pub done_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedTeam {
    pub name: String,
    pub characters: Vec<String>,
}

fn i(v: Option<&Value>) -> Option<i64> {
    v.and_then(|x| x.as_i64().or_else(|| x.as_f64().map(|f| f as i64)))
}

pub fn read(extra: &Map<String, Value>) -> Extras {
    let mut e = Extras {
        exported_at: i(extra.get("timestamp"))
            .map(|t| if t > 10_000_000_000 { t / 1000 } else { t }),
        ..Default::default()
    };
    if let Some(t) = extra.get("gi_tasks") {
        if let Some(r) = t.get("resin") {
            if let Some(value) = i(r.get("value")) {
                e.resin = Some(Resin {
                    value,
                    next_at: i(r.get("nextAt")),
                });
            }
        }
        if let Some(a) = t.get("abyss") {
            if let (Some(stars), Some(max_stars)) = (i(a.get("stars")), i(a.get("maxStars"))) {
                e.abyss = Some(Progress {
                    stars,
                    max_stars,
                    start: i(a.get("start")),
                    end: i(a.get("end")),
                });
            }
        }
        e.welkin_days = t.get("welkin").and_then(|w| i(w.get("days")));
        if let Some(r) = t.get("realm") {
            if let (Some(value), Some(limit)) = (i(r.get("value")), i(r.get("limit"))) {
                e.realm_currency = Some(Gauge { value, limit });
            }
        }
        e.transformer_ready_at = t.get("transformer").and_then(|x| i(x.get("readyAt")));
        if let Some(list) = t.get("expeditions").and_then(|x| x.as_array()) {
            e.expeditions = list
                .iter()
                .filter_map(|x| {
                    Some(Expedition {
                        character: x.get("character")?.as_str()?.to_string(),
                        done_at: i(x.get("doneAt")),
                    })
                })
                .collect();
        }
    }
    if let Some(th) = extra.get("gi_endgame").and_then(|g| g.get("theater")) {
        if let (Some(stars), Some(max_stars)) = (i(th.get("stars")), i(th.get("maxStars"))) {
            e.theater = Some(Progress {
                stars,
                max_stars,
                start: None,
                end: None,
            });
        }
    }
    if let Some(teams) = extra
        .get("gi_wardrobe")
        .and_then(|w| w.get("teams"))
        .and_then(|t| t.as_object())
    {
        e.saved_teams = teams
            .values()
            .filter_map(|t| {
                let characters: Vec<String> = t
                    .get("characters")?
                    .as_array()?
                    .iter()
                    .filter_map(|c| c.as_str())
                    .filter(|c| !c.is_empty())
                    .map(str::to_string)
                    .collect();
                if characters.is_empty() {
                    return None;
                }
                Some(SavedTeam {
                    name: t
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or_default()
                        .to_string(),
                    characters,
                })
            })
            .collect();
    }
    e
}
