mod kb;

use miga_account::extras::Extras;
use miga_account::{ImportWarning, import::summary, import_good_str};
use miga_audit::Audit;
use miga_audit::insights::{BuildQuality, RankedAction, actions, build_quality};
use miga_gamedata::{Meta, embedded};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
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
    actions: Vec<RankedAction>,
    extras: Extras,
    /// Localized names of every character, weapon and set key (for action texts).
    names: BTreeMap<String, String>,
    data: &'static Meta,
}

/// Imports a GOOD/Leyline document passed as text and audits it.
#[tauri::command]
fn import_good(json: String, lang: String) -> Result<ImportView, String> {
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
    Ok(ImportView {
        source: a.source.clone(),
        summary: summary(a),
        audit: miga_audit::audit(a, gd, lang),
        damage: stats
            .iter()
            .filter_map(|(k, s)| {
                let c = a.character(k)?;
                Some((
                    k.clone(),
                    miga_engine::damage::character_hits(gd, c, s, enemy),
                ))
            })
            .collect(),
        enemy,
        stats,
        quality: known
            .map(|c| (c.key.clone(), build_quality(a, &c.key)))
            .collect(),
        actions: actions(a, gd),
        extras: a.extras.clone(),
        names,
        warnings: report.warnings,
        data: &gd.meta,
    })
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            import_good,
            save_account,
            load_account,
            forget_account,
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
