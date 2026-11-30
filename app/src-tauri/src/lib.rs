mod gcsim_cmd;
mod kb;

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
    let view = ImportView {
        source: a.source.clone(),
        summary: summary(a),
        audit: miga_audit::audit(a, gd, lang),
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            import_good,
            gcsim_cmd::gcsim_status,
            gcsim_cmd::gcsim_install,
            gcsim_cmd::kqm_sync,
            gcsim_cmd::kqm_teams,
            gcsim_cmd::gcsim_simulate,
            gcsim_cmd::gcsim_analysis,
            gcsim_cmd::gcsim_analyze,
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
