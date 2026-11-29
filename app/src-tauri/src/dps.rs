//! Rotation and DPS commands.

use crate::{AppState, account_path, kb, members_of};
use miga_engine::combat::Assumptions;
use miga_engine::damage::{Enemy, ReactionMode};
use miga_engine::rotation::{self, Rotation, RotationResult};
use miga_engine::team::{Swap, evaluate, evaluate_with_swap};
use miga_gamedata::embedded;
use serde::Serialize;
use std::collections::BTreeMap;

/// Key of a team for saved rotations: members sorted, so order does not matter.
fn team_key(team: &[String]) -> String {
    let mut t = team.to_vec();
    t.sort();
    t.join("+")
}

fn rotations_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, String> {
    Ok(account_path(app)?.with_file_name("rotations.json"))
}

fn load_all(app: &tauri::AppHandle) -> BTreeMap<String, Rotation> {
    rotations_path(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RotationView {
    /// None when the team has neither a sourced rotation nor one entered by the player.
    rotation: Option<Rotation>,
    result: Option<RotationResult>,
}

/// Rotation of a team and its DPS. Priority: what the player is editing, then the
/// player's saved rotation, then a sourced one. Never a generated rotation.
#[tauri::command]
pub fn team_rotation(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    team: Vec<String>,
    reactions: BTreeMap<String, ReactionMode>,
    assumptions: Assumptions,
    rotation: Option<Rotation>,
) -> Result<RotationView, String> {
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let a = guard.as_ref().ok_or("no account loaded")?;
    let ms = members_of(a, &team, &reactions);
    let result = evaluate(embedded(), &ms, Enemy::default(), assumptions);
    let rotation = rotation
        .or_else(|| load_all(&app).remove(&team_key(&team)))
        .or_else(|| rotation::sourced_for(&team).cloned());
    let r = rotation
        .as_ref()
        .map(|rot| rotation::evaluate(&result, rot));
    Ok(RotationView {
        rotation,
        result: r,
    })
}

/// Saves (or clears, with `None`) the player's rotation for a team.
#[tauri::command]
pub fn save_rotation(
    app: tauri::AppHandle,
    team: Vec<String>,
    rotation: Option<Rotation>,
) -> Result<(), String> {
    let mut all = load_all(&app);
    match rotation {
        Some(r) => {
            all.insert(team_key(&team), r);
        }
        None => {
            all.remove(&team_key(&team));
        }
    }
    std::fs::write(
        rotations_path(&app)?,
        serde_json::to_string_pretty(&all).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummonView {
    key: String,
    character: String,
    cast: String,
    name: rotation::Localized,
    hits: Vec<String>,
    source: String,
}

/// Sourced summons of the team members, offered in the rotation editor.
#[tauri::command]
pub fn team_summons(team: Vec<String>) -> Vec<SummonView> {
    rotation::summons()
        .iter()
        .filter(|(_, s)| team.contains(&s.character))
        .map(|(k, s)| SummonView {
            key: k.clone(),
            character: s.character.clone(),
            cast: s.cast.clone(),
            name: s.name.clone(),
            hits: s.hits.keys().cloned().collect(),
            source: s.file.clone(),
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DpsRow {
    key: String,
    name: String,
    rarity: u8,
    refinement: Option<u32>,
    owned: bool,
    current: bool,
    team_dps: f64,
    personal_dps: f64,
    rel_team: f64,
    rel_personal: f64,
    unmodelled: Vec<String>,
    conditional: bool,
}

/// Weapon or 4-piece set table for one member: % team DPS and % personal DPS over the
/// team's rotation, relative to the current equipment (= 100 %).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn compare_dps(
    state: tauri::State<AppState>,
    character: String,
    kind: String,
    team: Vec<String>,
    reactions: BTreeMap<String, ReactionMode>,
    assumptions: Assumptions,
    rotation: Rotation,
    lang: String,
) -> Result<Vec<DpsRow>, String> {
    use miga_engine::combat::{combat_stats, is_conditional, set_buffs, weapon_buffs};
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let a = guard.as_ref().ok_or("no account loaded")?;
    let gd = embedded();
    let l = kb::lang(&lang);
    let enemy = Enemy::default();
    let ms = members_of(a, &team, &reactions);
    let subject = ms
        .iter()
        .position(|m| m.ch.key == character)
        .ok_or("character not in team")?;
    let ch = ms[subject].ch;
    let cd = gd.character(&ch.key).ok_or("unknown character")?;
    let arts = ms[subject].artifacts.clone();
    let score = |r: &miga_engine::team::TeamResult| {
        let x = rotation::evaluate(r, &rotation);
        (
            x.dps,
            x.per_character.get(&character).copied().unwrap_or(0.0) / rotation.duration.max(1e-9),
        )
    };
    let mut rows = Vec::new();
    if kind == "sets" {
        let mut counts: BTreeMap<&str, u8> = BTreeMap::new();
        for x in &arts {
            *counts.entry(x.set_key.as_str()).or_default() += 1;
        }
        let current = counts
            .iter()
            .filter(|(_, n)| **n >= 4)
            .map(|(k, _)| k.to_string())
            .next();
        for (key, s) in gd
            .artifact_sets
            .iter()
            .filter(|(_, s)| s.rarities.contains(&5) && s.set_bonus_counts.contains(&4))
        {
            let (team_dps, personal_dps) = score(&evaluate_with_swap(
                gd,
                &ms,
                subject,
                Swap::Set(key),
                enemy,
                assumptions,
            ));
            rows.push(DpsRow {
                key: key.clone(),
                name: s.names.get(l).to_string(),
                rarity: 5,
                refinement: None,
                owned: false,
                current: current.as_deref() == Some(key.as_str()),
                team_dps,
                personal_dps,
                rel_team: 0.0,
                rel_personal: 0.0,
                unmodelled: set_buffs(key)
                    .map(|b| b.unmodelled.iter().map(|u| u.what.clone()).collect())
                    .unwrap_or_default(),
                conditional: is_conditional(set_buffs(key)),
            });
        }
    } else {
        let mut owned: BTreeMap<String, u32> = BTreeMap::new();
        for x in &a.weapons {
            let e = owned.entry(x.key.clone()).or_insert(0);
            *e = (*e).max(x.refinement);
        }
        let current = ms[subject].weapon;
        for (key, w) in gd
            .weapons
            .iter()
            .filter(|(_, w)| w.weapon_type == cd.weapon_type && w.rarity >= 3)
        {
            let is_current = current.is_some_and(|c| &c.key == key);
            let refinement = if is_current {
                current.map(|c| c.refinement).unwrap_or(1)
            } else if let Some(r) = owned.get(key) {
                *r
            } else if w.rarity == 5 {
                1
            } else {
                5
            };
            let weapon = miga_account::model::Weapon {
                key: key.clone(),
                level: 90,
                ascension: 6,
                refinement,
                lock: false,
                equipped_by: Some(ch.key.clone()),
            };
            let (team_dps, personal_dps) = score(&evaluate_with_swap(
                gd,
                &ms,
                subject,
                Swap::Weapon(&weapon),
                enemy,
                assumptions,
            ));
            let cs = combat_stats(gd, ch, Some(&weapon), &arts, assumptions);
            rows.push(DpsRow {
                key: key.clone(),
                name: w.names.get(l).to_string(),
                rarity: w.rarity,
                refinement: Some(refinement),
                owned: is_current || owned.contains_key(key),
                current: is_current,
                team_dps,
                personal_dps,
                rel_team: 0.0,
                rel_personal: 0.0,
                unmodelled: cs
                    .unmodelled
                    .into_iter()
                    .filter(|u| u.starts_with(&format!("{key}:")))
                    .collect(),
                conditional: is_conditional(weapon_buffs(key)),
            });
        }
    }
    let (rt, rp) = rows
        .iter()
        .find(|r| r.current)
        .map(|r| (r.team_dps, r.personal_dps))
        .unwrap_or_else(|| {
            (
                rows.iter().map(|r| r.team_dps).fold(0.0, f64::max),
                rows.iter().map(|r| r.personal_dps).fold(0.0, f64::max),
            )
        });
    for r in &mut rows {
        r.rel_team = if rt > 0.0 { r.team_dps / rt } else { 0.0 };
        r.rel_personal = if rp > 0.0 { r.personal_dps / rp } else { 0.0 };
    }
    rows.sort_by(|x, y| y.team_dps.total_cmp(&x.team_dps));
    Ok(rows)
}
