mod dps;
mod gcsim_cmd;
mod kb;
mod timeline_cmd;

use miga_account::extras::Extras;
use miga_account::{ImportWarning, import::summary, import_good_str};
use miga_audit::Audit;
use miga_audit::insights::{BuildQuality, RankedAction, actions, build_quality};
use miga_gamedata::{Meta, embedded};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// The account currently loaded (kept in memory for simulations).
#[derive(Default)]
struct AppState {
    account: Mutex<Option<miga_account::Account>>,
}
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportView {
    source: String,
    summary: BTreeMap<&'static str, usize>,
    warnings: Vec<ImportWarning>,
    audit: Audit,
    /// Final stats (out of combat) per character key.
    stats: BTreeMap<String, miga_engine::stats::FinalStats>,
    quality: BTreeMap<String, BuildQuality>,
    /// Damage of every resolvable hit, per character (default enemy).
    damage: BTreeMap<String, Vec<miga_engine::damage::HitDamage>>,
    enemy: miga_engine::damage::Enemy,
    /// Equipped weapon/set effects not modelled yet, per character.
    unmodelled: BTreeMap<String, Vec<String>>,
    actions: Vec<RankedAction>,
    extras: Extras,
    /// Localized names of every character, weapon and set key (for action texts).
    names: BTreeMap<String, String>,
    data: &'static Meta,
}

/// Imports a GOOD/Leyline document passed as text and audits it.
#[tauri::command]
fn import_good(
    state: tauri::State<AppState>,
    json: String,
    lang: String,
) -> Result<ImportView, String> {
    let report = import_good_str(&json).map_err(|e| e.to_string())?;
    let lang = kb::lang(&lang);
    let gd = embedded();
    let a = &report.account;
    let known = a
        .characters
        .iter()
        .filter(|c| gd.character(&c.key).is_some());
    let names = gd
        .characters
        .iter()
        .map(|(k, v)| (k.clone(), v.names.get(lang).to_string()))
        .chain(
            gd.weapons
                .iter()
                .map(|(k, v)| (k.clone(), v.names.get(lang).to_string())),
        )
        .chain(
            gd.artifact_sets
                .iter()
                .map(|(k, v)| (k.clone(), v.names.get(lang).to_string())),
        )
        .collect();
    let enemy = miga_engine::damage::Enemy::default();
    let stats: BTreeMap<String, miga_engine::stats::FinalStats> = known
        .clone()
        .map(|c| {
            let w = a.weapon_of(&c.key).map(|(_, w)| w);
            let arts: Vec<_> = a.artifacts_of(&c.key).map(|(_, x)| x).collect();
            (
                c.key.clone(),
                miga_engine::stats::final_stats(gd, c, w, &arts),
            )
        })
        .collect();
    // In-combat stats (weapon passives and set effects active, default assumptions).
    let combat: BTreeMap<String, miga_engine::combat::CombatStats> = stats
        .keys()
        .filter_map(|k| {
            let c = a.character(k)?;
            let w = a.weapon_of(k).map(|(_, w)| w);
            let arts: Vec<_> = a.artifacts_of(k).map(|(_, x)| x).collect();
            Some((
                k.clone(),
                miga_engine::combat::combat_stats(gd, c, w, &arts, Default::default()),
            ))
        })
        .collect();
    let view = ImportView {
        source: a.source.clone(),
        summary: summary(a),
        audit: miga_audit::audit(a, gd, lang),
        damage: combat
            .iter()
            .filter_map(|(k, _)| {
                // Alone, but with the character's own passives and constellations.
                let c = a.character(k)?;
                let one = [miga_engine::team::Member {
                    ch: c,
                    weapon: a.weapon_of(k).map(|(_, w)| w),
                    artifacts: a.artifacts_of(k).map(|(_, x)| x).collect(),
                    reaction: None,
                }];
                let mut r = miga_engine::team::evaluate(gd, &one, enemy, Default::default());
                Some((k.clone(), r.members.swap_remove(0).hits))
            })
            .collect(),
        unmodelled: combat
            .iter()
            .map(|(k, cs)| (k.clone(), cs.unmodelled.clone()))
            .collect(),
        enemy,
        stats,
        quality: known
            .map(|c| (c.key.clone(), build_quality(a, &c.key)))
            .collect(),
        actions: actions(a, gd),
        extras: a.extras.clone(),
        names,
        warnings: report.warnings.clone(),
        data: &gd.meta,
    };
    *state.account.lock().map_err(|e| e.to_string())? = Some(report.account);
    Ok(view)
}

/// The last imported account is kept in the app data folder so the player does not
/// have to import it at every launch. It never leaves the machine.
fn account_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("account.json"))
}

#[tauri::command]
fn save_account(app: tauri::AppHandle, json: String) -> Result<(), String> {
    // Validate before keeping it.
    import_good_str(&json).map_err(|e| e.to_string())?;
    std::fs::write(account_path(&app)?, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_account(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let p = account_path(&app)?;
    if !p.exists() {
        return Ok(None);
    }
    std::fs::read_to_string(p)
        .map(Some)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn forget_account(app: tauri::AppHandle) -> Result<(), String> {
    let p = account_path(&app)?;
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Personal look: an image the player picks for the logo or the cursor. Kept only in
/// the local app data folder, never shipped with the app.
fn custom_path(app: &tauri::AppHandle, kind: &str) -> Result<PathBuf, String> {
    if kind != "logo" && kind != "cursor" {
        return Err("unknown kind".into());
    }
    Ok(account_path(app)?.with_file_name(format!("custom_{kind}.txt")))
}

#[tauri::command]
fn save_custom(
    app: tauri::AppHandle,
    kind: String,
    data_url: Option<String>,
) -> Result<(), String> {
    let p = custom_path(&app, &kind)?;
    match data_url {
        Some(d) => {
            if !d.starts_with("data:image/") || d.len() > 3_000_000 {
                return Err("image expected (under 2 MB)".into());
            }
            std::fs::write(p, d).map_err(|e| e.to_string())
        }
        None => {
            if p.exists() {
                std::fs::remove_file(p).map_err(|e| e.to_string())?;
            }
            Ok(())
        }
    }
}

#[tauri::command]
fn load_custom(app: tauri::AppHandle) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for kind in ["logo", "cursor"] {
        let p = custom_path(&app, kind)?;
        if let Ok(d) = std::fs::read_to_string(p) {
            out.insert(kind.to_string(), d);
        }
    }
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CompareRow {
    key: String,
    name: String,
    rarity: u8,
    refinement: Option<u32>,
    owned: bool,
    current: bool,
    value: f64,
    relative: f64,
    unmodelled: Vec<String>,
    conditional: bool,
}

/// Builds team members from account keys (unknown keys are skipped).
fn members_of<'a>(
    a: &'a miga_account::Account,
    keys: &[String],
    reactions: &BTreeMap<String, miga_engine::damage::ReactionMode>,
) -> Vec<miga_engine::team::Member<'a>> {
    keys.iter()
        .filter_map(|k| a.character(k))
        .filter(|c| embedded().character(&c.key).is_some())
        .map(|c| miga_engine::team::Member {
            ch: c,
            weapon: a.weapon_of(&c.key).map(|(_, w)| w),
            artifacts: a.artifacts_of(&c.key).map(|(_, x)| x).collect(),
            reaction: reactions.get(&c.key).copied(),
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TeamView {
    #[serde(flatten)]
    result: miga_engine::team::TeamResult,
    /// Same members alone (own equipment and passives only), for deltas.
    solo: BTreeMap<String, BTreeMap<String, f64>>,
    names: BTreeMap<String, String>,
}

/// Evaluates a team of the loaded account.
#[tauri::command]
fn team_eval(
    state: tauri::State<AppState>,
    team: Vec<String>,
    reactions: BTreeMap<String, miga_engine::damage::ReactionMode>,
    assumptions: miga_engine::combat::Assumptions,
    lang: String,
) -> Result<TeamView, String> {
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let a = guard.as_ref().ok_or("no account loaded")?;
    let gd = embedded();
    let l = kb::lang(&lang);
    let enemy = miga_engine::damage::Enemy::default();
    let ms = members_of(a, &team, &reactions);
    let result = miga_engine::team::evaluate(gd, &ms, enemy, assumptions);
    let solo = ms
        .iter()
        .map(|m| {
            let one = [miga_engine::team::Member {
                ch: m.ch,
                weapon: m.weapon,
                artifacts: m.artifacts.clone(),
                reaction: None,
            }];
            let r = miga_engine::team::evaluate(gd, &one, enemy, assumptions);
            (m.ch.key.clone(), r.members[0].stats.totals.clone())
        })
        .collect();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    for m in &result.members {
        for r in &m.received {
            let n = gd
                .character(&r.from)
                .map(|x| x.names.get(l).to_string())
                .or_else(|| gd.weapon(&r.from).map(|x| x.names.get(l).to_string()))
                .or_else(|| gd.artifact_set(&r.from).map(|x| x.names.get(l).to_string()));
            if let Some(n) = n {
                names.insert(r.from.clone(), n);
            }
        }
        if let Some(c) = gd.character(&m.key) {
            names.insert(m.key.clone(), c.names.get(l).to_string());
        }
    }
    for r in &result.resonances {
        if let Some(n) = miga_engine::team::resonance_name(r, lang == "fr") {
            names.insert(r.clone(), n);
        }
    }
    Ok(TeamView {
        result,
        solo,
        names,
    })
}

/// Weapon or set comparison for one character, alone or inside a team of the loaded
/// account (the character's personal damage on the chosen measure).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn compare(
    state: tauri::State<AppState>,
    character: String,
    kind: String,
    metric: miga_engine::combat::Metric,
    assumptions: miga_engine::combat::Assumptions,
    team: Option<Vec<String>>,
    reactions: Option<BTreeMap<String, miga_engine::damage::ReactionMode>>,
    lang: String,
) -> Result<Vec<CompareRow>, String> {
    use miga_engine::combat::{is_conditional, metric_value, set_buffs, weapon_buffs};
    use miga_engine::team::{Swap, member_hits_with};
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let a = guard.as_ref().ok_or("no account loaded")?;
    let gd = embedded();
    let l = kb::lang(&lang);
    let enemy = miga_engine::damage::Enemy::default();
    let reactions = reactions.unwrap_or_default();
    let mut keys = team.unwrap_or_default();
    if !keys.contains(&character) {
        keys = vec![character.clone()];
    }
    let ms = members_of(a, &keys, &reactions);
    let subject = ms
        .iter()
        .position(|m| m.ch.key == character)
        .ok_or("unknown character")?;
    let ch = ms[subject].ch;
    let cd = gd.character(&ch.key).ok_or("unknown character")?;
    let current_weapon = ms[subject].weapon;
    let arts = ms[subject].artifacts.clone();

    let mut rows: Vec<CompareRow> = Vec::new();
    if kind == "sets" {
        let mut counts: BTreeMap<&str, u8> = BTreeMap::new();
        for x in &arts {
            *counts.entry(x.set_key.as_str()).or_default() += 1;
        }
        let current_set = counts
            .iter()
            .filter(|(_, n)| **n >= 4)
            .map(|(k, _)| k.to_string())
            .next();
        for (key, s) in gd
            .artifact_sets
            .iter()
            .filter(|(_, s)| s.rarities.contains(&5) && s.set_bonus_counts.contains(&4))
        {
            let hits = member_hits_with(gd, &ms, subject, Swap::Set(key), enemy, assumptions);
            rows.push(CompareRow {
                key: key.clone(),
                name: s.names.get(l).to_string(),
                rarity: 5,
                refinement: None,
                owned: false,
                current: current_set.as_deref() == Some(key.as_str()),
                value: metric_value(&hits, &metric),
                relative: 0.0,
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
        for (key, w) in gd
            .weapons
            .iter()
            .filter(|(_, w)| w.weapon_type == cd.weapon_type && w.rarity >= 3)
        {
            let is_current = current_weapon.is_some_and(|c| &c.key == key);
            let refinement = if is_current {
                current_weapon.map(|c| c.refinement).unwrap_or(1)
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
            let hits =
                member_hits_with(gd, &ms, subject, Swap::Weapon(&weapon), enemy, assumptions);
            let cs = miga_engine::combat::combat_stats(gd, ch, Some(&weapon), &arts, assumptions);
            rows.push(CompareRow {
                key: key.clone(),
                name: w.names.get(l).to_string(),
                rarity: w.rarity,
                refinement: Some(refinement),
                owned: is_current || owned.contains_key(key),
                current: is_current,
                value: metric_value(&hits, &metric),
                relative: 0.0,
                unmodelled: cs
                    .unmodelled
                    .into_iter()
                    .filter(|u| u.starts_with(&format!("{key}:")))
                    .collect(),
                conditional: is_conditional(weapon_buffs(key)),
            });
        }
    }
    let reference = rows
        .iter()
        .find(|r| r.current)
        .map(|r| r.value)
        .unwrap_or_else(|| rows.iter().map(|r| r.value).fold(0.0, f64::max));
    for r in &mut rows {
        r.relative = if reference > 0.0 {
            r.value / reference
        } else {
            0.0
        };
    }
    rows.sort_by(|x, y| y.value.total_cmp(&x.value));
    Ok(rows)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            import_good,
            compare,
            team_eval,
            dps::team_rotation,
            dps::save_rotation,
            dps::team_summons,
            timeline_cmd::timeline_eval,
            gcsim_cmd::gcsim_status,
            gcsim_cmd::gcsim_install,
            gcsim_cmd::kqm_sync,
            gcsim_cmd::kqm_teams,
            gcsim_cmd::gcsim_simulate,
            gcsim_cmd::gcsim_analysis,
            gcsim_cmd::gcsim_analyze,
            dps::compare_dps,
            save_account,
            load_account,
            forget_account,
            save_custom,
            load_custom,
            kb::list_characters,
            kb::character_detail,
            kb::list_weapons,
            kb::weapon_detail,
            kb::list_sets,
            kb::reactions
        ])
        .run(tauri::generate_context!())
        .expect("error while running M.I.G.A.");
}
