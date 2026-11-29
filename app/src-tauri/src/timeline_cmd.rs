//! Frame-by-frame timeline: community notation → damage matrix (engine layer 7).

use crate::{AppState, members_of};
use miga_engine::combat::Assumptions;
use miga_engine::compile::{CompileError, Options, compile, parse};
use miga_engine::damage::Enemy;
use miga_engine::rotation::Localized;
use miga_engine::timeline::evaluate;
use miga_gamedata::embedded;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacedView {
    character: String,
    token: String,
    /// Seconds.
    at: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HitSum {
    character: String,
    hit: String,
    count: usize,
    total: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionSum {
    reaction: String,
    count: usize,
    damage: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimelineView {
    duration: f64,
    total: f64,
    dps: f64,
    per_character: BTreeMap<String, f64>,
    placed: Vec<PlacedView>,
    hits: Vec<HitSum>,
    reactions: Vec<ReactionSum>,
    /// Assumptions of the rules used (shown as such).
    assumptions: Vec<Localized>,
    /// Conditions left to the global assumption (no timing rule yet).
    assumed: Vec<String>,
    gauge_notes: Vec<String>,
    unresolved_rules: Vec<String>,
    missing: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TimelineError {
    NoAccount,
    Compile { error: CompileError },
}

/// Names accepted in the notation for this team: keys and every word of the FR/EN
/// names that identifies a single member (e.g. "Kazuha", "Raiden", "HuTao").
fn names_for(team: &[String]) -> BTreeMap<String, String> {
    let gd = embedded();
    let mut count: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for k in team {
        let mut forms = vec![k.to_lowercase()];
        if let Some(c) = gd.character(k) {
            for n in [&c.names.en, &c.names.fr] {
                forms.push(n.to_lowercase().replace(' ', ""));
                forms.extend(n.to_lowercase().split_whitespace().map(str::to_string));
            }
        }
        forms.sort();
        forms.dedup();
        for f in forms {
            count.entry(f).or_default().push(k.clone());
        }
    }
    count
        .into_iter()
        .filter(|(_, ks)| ks.len() == 1)
        .map(|(f, ks)| (f, ks[0].clone()))
        .collect()
}

#[tauri::command]
pub fn timeline_eval(
    state: tauri::State<AppState>,
    team: Vec<String>,
    notation: String,
    duration: Option<f64>,
    gauge: bool,
    assumptions: Assumptions,
) -> Result<TimelineView, TimelineError> {
    let guard = state.account.lock().map_err(|_| TimelineError::NoAccount)?;
    let a = guard.as_ref().ok_or(TimelineError::NoAccount)?;
    timeline_view(a, &team, &notation, duration, gauge, assumptions)
}

/// The command's work, for any loaded account (also used by tests).
pub fn timeline_view(
    a: &miga_account::Account,
    team: &[String],
    notation: &str,
    duration: Option<f64>,
    gauge: bool,
    assumptions: Assumptions,
) -> Result<TimelineView, TimelineError> {
    let team = team.to_vec();
    let names = names_for(&team);
    let plan = parse(notation, &names).map_err(|error| TimelineError::Compile { error })?;
    let c = compile(
        &team,
        &plan,
        Options {
            duration: duration.filter(|d| *d > 0.0).map(|d| d * 60.0),
            gauge,
            ..Options::default()
        },
    )
    .map_err(|error| TimelineError::Compile { error })?;
    // No player-chosen reaction in the timeline: the gauge decides (or none).
    let ms = members_of(a, &team, &BTreeMap::new());
    let m = evaluate(embedded(), &ms, Enemy::default(), assumptions, &c.timeline);

    let mut hits: BTreeMap<(String, String), (usize, f64)> = BTreeMap::new();
    for r in &m.rows {
        let e = hits
            .entry((r.character.clone(), r.hit.clone()))
            .or_default();
        e.0 += 1;
        e.1 += r.damage;
    }
    let mut hits: Vec<HitSum> = hits
        .into_iter()
        .map(|((character, hit), (count, total))| HitSum {
            character,
            hit,
            count,
            total,
        })
        .collect();
    hits.sort_by(|x, y| y.total.total_cmp(&x.total));
    let mut reactions: BTreeMap<String, (usize, f64)> = BTreeMap::new();
    for r in &m.reactions {
        let name = serde_json::to_value(r.reaction)
            .ok()
            .and_then(|v| v.get("kind").and_then(|k| k.as_str()).map(str::to_string))
            .unwrap_or_default();
        let e = reactions.entry(name).or_default();
        e.0 += 1;
        e.1 += r.damage;
    }
    Ok(TimelineView {
        duration: c.timeline.duration_frames / 60.0,
        total: m.total,
        dps: m.dps,
        per_character: m.per_character,
        placed: c
            .placed
            .iter()
            .map(|p| PlacedView {
                character: p.character.clone(),
                token: p.token.clone(),
                at: p.start / 60.0,
            })
            .collect(),
        hits,
        reactions: reactions
            .into_iter()
            .map(|(reaction, (count, damage))| ReactionSum {
                reaction,
                count,
                damage,
            })
            .collect(),
        assumptions: c.assumptions,
        assumed: m.assumed,
        gauge_notes: m.gauge_notes,
        unresolved_rules: c.unresolved_rules,
        missing: m.missing.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notation_with_names_and_gauge() {
        let json = r#"{"format":"GOOD","version":2,"source":"synthetic","characters":[
          {"key":"Furina","level":90,"constellation":0,"ascension":6,"talent":{"auto":9,"skill":9,"burst":9}},
          {"key":"Xiangling","level":90,"constellation":0,"ascension":6,"talent":{"auto":9,"skill":9,"burst":9}},
          {"key":"Bennett","level":90,"constellation":0,"ascension":6,"talent":{"auto":9,"skill":9,"burst":9}},
          {"key":"KaedeharaKazuha","level":90,"constellation":0,"ascension":6,"talent":{"auto":9,"skill":9,"burst":9}}],
          "weapons":[],"artifacts":[]}"#;
        let acc = miga_account::import_good_str(json).unwrap().account;
        let team: Vec<String> = ["Furina", "Xiangling", "Bennett", "KaedeharaKazuha"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        // Names: a word of the official name is enough ("Kazuha").
        let names = names_for(&team);
        assert_eq!(
            names.get("kazuha").map(String::as_str),
            Some("KaedeharaKazuha")
        );
        let v = timeline_view(
            &acc,
            &team,
            "Furina E Q > Bennett Q E > Xiangling Q E",
            Some(20.0),
            true,
            Assumptions::default(),
        )
        .ok()
        .expect("compiles");
        assert!(v.dps > 0.0);
        assert!(v.reactions.iter().any(|r| r.reaction == "vaporize"));
        assert_eq!(v.duration, 20.0);
        // An unknown action is a clear error, not a guess.
        assert!(matches!(
            timeline_view(&acc, &team, "Furina X", None, true, Assumptions::default()),
            Err(TimelineError::Compile { .. })
        ));
    }
}
