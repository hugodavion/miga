pub(crate) mod gcsim_cmd;
mod cancel;
mod icons;
mod log;
mod updates;
mod watch;

use miga_account::extras::Extras;
use miga_account::{ImportWarning, import::summary, import_good_str};
use miga_audit::Audit;
use miga_audit::insights::{RankedAction, actions};
use miga_gamedata::{Meta, embedded};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// The account currently loaded (kept in memory for simulations).
#[derive(Default)]
struct AppState {
    account: Mutex<Option<miga_account::Account>>,
    /// Path, size and date of the gcsim file when it last passed the SHA-256 check.
    gcsim_checked: Mutex<Option<(std::path::PathBuf, u64, std::time::SystemTime)>>,
    /// Community configurations, read once (33 MB) and replaced after a sync.
    rotations: Mutex<Option<std::sync::Arc<gcsim_cmd::Cache>>>,
    /// One stop flag per kind of calculation (analysis, advice, potential, rotation).
    cancels: cancel::Cancels,
    /// True while an account analysis is running, preventing overlapping runs.
    analyzing: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// gcsim serving a result to its viewer, if one is running.
    viewer: Mutex<Option<gcsim_cmd::simulate::ViewerRun>>,
}
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportView {
    source: String,
    summary: BTreeMap<&'static str, usize>,
    warnings: Vec<ImportWarning>,
    audit: Audit,
    /// What the export says about each owned character (GOOD key → build).
    builds: BTreeMap<String, BuildView>,
    /// What the active gcsim cannot simulate in this account, and its version.
    gcsim_gaps: Vec<miga_gcsim::Problem>,
    gcsim_version: String,
    actions: Vec<RankedAction>,
    extras: Extras,
    /// Localized names of every character, weapon and set key (for action texts).
    names: BTreeMap<String, String>,
    data: &'static Meta,
}

/// One character exactly as exported: no computed value.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BuildView {
    level: u32,
    ascension: u32,
    constellation: u32,
    talents: miga_account::model::Talents,
    weapon: Option<WeaponView>,
    artifacts: Vec<ArtifactView>,
    /// The set bonuses worn, from the game data's piece counts (biggest first).
    active_sets: Vec<SetView>,
}

#[derive(Serialize)]
pub(crate) struct SetView {
    set: String,
    pieces: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WeaponView {
    key: String,
    level: u32,
    ascension: u32,
    refinement: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtifactView {
    set: String,
    slot: miga_account::model::Slot,
    level: u32,
    rarity: u32,
    /// GOOD stat key; its value is not in the export.
    main_stat: &'static str,
    /// The main stat's value from the game's table (`%` stats in percent points, like
    /// the substats); `None` when the table has no entry. Not exported, not computed.
    main_value: Option<f64>,
    /// GOOD stat key and exported value.
    substats: Vec<(&'static str, f64)>,
}

pub(crate) fn build_view(
    gd: &miga_gamedata::GameData,
    a: &miga_account::Account,
    c: &miga_account::model::Character,
) -> BuildView {
    let worn: Vec<&str> = a
        .artifacts_of(&c.key)
        .map(|(_, x)| x.set_key.as_str())
        .collect();
    BuildView {
        active_sets: gd
            .set_bonuses(&worn)
            .into_iter()
            .map(|(set, pieces)| SetView { set, pieces })
            .collect(),
        level: c.level,
        ascension: c.ascension,
        constellation: c.constellation,
        talents: c.talents.clone(),
        weapon: a.weapon_of(&c.key).map(|(_, w)| WeaponView {
            key: w.key.clone(),
            level: w.level,
            ascension: w.ascension,
            refinement: w.refinement,
        }),
        artifacts: a
            .artifacts_of(&c.key)
            .map(|(_, x)| ArtifactView {
                set: x.set_key.clone(),
                slot: x.slot,
                level: x.level,
                rarity: x.rarity,
                main_stat: x.main_stat.good_key(),
                main_value: gd
                    .artifact_main_value(x.rarity, x.main_stat.good_key(), x.level)
                    .map(|v| {
                        if x.main_stat.good_key().ends_with('_') {
                            // Rounded: 0.622 * 100 must read 62.2, not 62.199999.
                            (v * 1000.0).round() / 10.0
                        } else {
                            v
                        }
                    }),
                substats: x
                    .substats
                    .iter()
                    .map(|s| (s.key.good_key(), s.value))
                    .collect(),
            })
            .collect(),
    }
}

/// Imports a GOOD/Leyline document passed as text and audits it.
#[tauri::command]
fn import_good(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    json: String,
    lang: String,
) -> Result<ImportView, String> {
    gcsim_cmd::load_active_keys(&app);
    let gcsim_version = gcsim_cmd::active_tag(&app);
    let (view, account) =
        view_of(&json, &lang, gcsim_version).inspect_err(|e| log::error("import", e))?;
    *state.account.lock().map_err(|e| e.to_string())? = Some(account);
    Ok(view)
}

/// What the screens show for an export, and the account it was read into.
fn view_of(
    json: &str,
    lang: &str,
    gcsim_version: String,
) -> Result<(ImportView, miga_account::Account), String> {
    let report = import_good_str(json).map_err(|e| e.to_string())?;
    let lang = if lang == "en" {
        miga_gamedata::Lang::En
    } else {
        miga_gamedata::Lang::Fr
    };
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
    let view = ImportView {
        source: a.source.clone(),
        summary: summary(a),
        audit: miga_audit::audit(a, gd, lang),
        builds: known.map(|c| (c.key.clone(), build_view(gd, a, c))).collect(),
        gcsim_gaps: miga_gcsim::account_gaps(gd, a),
        gcsim_version,
        actions: actions(a, gd),
        extras: a.extras.clone(),
        names,
        warnings: report.warnings.clone(),
        data: &gd.meta,
    };
    Ok((view, report.account))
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
    // Validate before keeping it, and write atomically so a crash never corrupts account.json.
    import_good_str(&json).map_err(|e| e.to_string())?;
    let path = account_path(&app)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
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
fn forget_account(app: tauri::AppHandle, state: tauri::State<AppState>) -> Result<(), String> {
    if let Ok(mut guard) = state.account.lock() {
        *guard = None;
    }
    let p = account_path(&app)?;
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    // Remove saved rankings tied to the forgotten account so another account starts clean.
    if let Ok(dir) = app.path().app_data_dir() {
        let gdir = dir.join("gcsim");
        for name in ["analysis.json", "analysis-potential.json", "analysis-potential-max.json"] {
            let _ = std::fs::remove_file(gdir.join(name));
        }
    }
    Ok(())
}

/// Opens a URL or local folder in the OS default browser or file manager.
pub(crate) fn open_external(target: impl AsRef<std::ffi::OsStr>) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(target_os = "linux")]
    let mut cmd = std::process::Command::new("xdg-open");

    cmd.arg(target)
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Writes an error caught by the interface (a screen that crashed) to the log.
#[tauri::command]
fn log_ui_error(detail: String) {
    // Bounded: the text comes from the page and the log file is meant to stay small.
    let detail: String = detail.chars().take(2000).collect();
    log::error("ui", &detail);
}

/// Opens the folder holding the error log (and the account and gcsim data).
#[tauri::command]
fn open_log_folder() -> Result<(), String> {
    let dir = log::path()
        .and_then(|p| p.parent())
        .ok_or("no data folder")?;
    open_external(dir)
}

/// Versions of everything the app relies on, for the About box.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct About {
    app: &'static str,
    gcsim_tag: &'static str,
    gcsim_commit: &'static str,
    data: &'static Meta,
}

#[tauri::command]
fn about() -> About {
    About {
        app: env!("CARGO_PKG_VERSION"),
        gcsim_tag: miga_gcsim::run::PINNED_TAG,
        gcsim_commit: miga_gcsim::run::PINNED_COMMIT,
        data: &embedded().meta,
    }
}

/// What a bug report needs besides the versions: the system and the end of the log.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DiagnosticExtra {
    os: &'static str,
    arch: &'static str,
    log: Vec<String>,
}

#[tauri::command]
fn diagnostic_extra() -> DiagnosticExtra {
    DiagnosticExtra {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        log: log::tail(20),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut updater = tauri_plugin_updater::Builder::new();
    if let Some(key) = updates::PUBKEY {
        updater = updater.pubkey(key);
    }
    tauri::Builder::default()
        .plugin(updater.build())
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .manage(watch::WatchState::default())
        .setup(|app| {
            if let Ok(dir) = app.path().app_data_dir() {
                log::init(dir.clone());
                // Remove orphan temporary gcsim run folders left by an abrupt exit.
                let _ = std::fs::remove_dir_all(dir.join("gcsim").join("runs"));
            }
            gcsim_cmd::load_active_keys(app.handle());
            watch::start(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| {
            if matches!(event, tauri::WindowEvent::Destroyed) {
                window.state::<watch::WatchState>().stop();
                let state = window.state::<AppState>();
                state.cancels.cancel(None);
                if let Ok(mut slot) = state.viewer.lock()
                    && let Some(mut child) = slot.take()
                {
                    let _ = child.kill();
                    let _ = child.wait();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            import_good,
            about,
            icons::icon_catalog,
            open_log_folder,
            diagnostic_extra,
            log_ui_error,
            gcsim_cmd::gcsim_status,
            gcsim_cmd::gcsim_install,
            gcsim_cmd::gcsim_latest,
            gcsim_cmd::gcsim_update,
            gcsim_cmd::gcsim_use_pinned,
            updates::app_update_check,
            updates::app_update_install,
            gcsim_cmd::kqm_sync,
            gcsim_cmd::custom_rotations_list,
            gcsim_cmd::custom_rotation_add,
            gcsim_cmd::custom_rotation_remove,
            gcsim_cmd::simulate::gcsim_simulate,
            gcsim_cmd::analysis::gcsim_absences,
            gcsim_cmd::analysis::gcsim_analysis,
            gcsim_cmd::analysis::gcsim_analyze,
            gcsim_cmd::analysis::gcsim_cancel,
            gcsim_cmd::analysis::gcsim_cache_info,
            gcsim_cmd::analysis::gcsim_cache_clear,
            gcsim_cmd::simulate::gcsim_config,
            gcsim_cmd::simulate::gcsim_view,
            gcsim_cmd::simulate::gcsim_rotation_sample,
            gcsim_cmd::simulate::kqm_open,
            gcsim_cmd::simulate::open_teyvat_me,
            gcsim_cmd::simulate::gcsim_character_config,
            gcsim_cmd::simulate::gcsim_potential_build,
            gcsim_cmd::potential::gcsim_potential_builds,
            gcsim_cmd::potential::gcsim_optimize,
            gcsim_cmd::advice::gcsim_weapons,
            gcsim_cmd::advice::gcsim_artifacts,
            gcsim_cmd::advice::gcsim_sets,
            gcsim_cmd::advice::gcsim_farm_sets,
            gcsim_cmd::advice::gcsim_solve,
            gcsim_cmd::advice::gcsim_solve_pair,
            gcsim_cmd::advice::gcsim_saved_advice,
            gcsim_cmd::advice::gcsim_progression,
            gcsim_cmd::simulate::gcsim_character_stats,
            save_account,
            load_account,
            forget_account,
            watch::watch_folder_get,
            watch::watch_folder_pick,
            watch::watch_folder_scan_now,
            watch::watch_folder_clear
        ])
        .run(tauri::generate_context!())
        .expect("error while running M.I.G.A.");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_of_a_beginner_export() {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/synthetic/beginner.json"
        ))
        .unwrap();
        let (v, a) = view_of(&json, "fr", miga_gcsim::run::PINNED_TAG.into()).unwrap();
        assert_eq!(v.builds.len(), a.characters.len());
        let amber = &v.builds["Amber"];
        assert_eq!(amber.weapon.as_ref().unwrap().key, "HuntersBow");
        assert!(amber.artifacts.is_empty());
        assert_eq!(v.names["Amber"], "Amber");
    }

    /// The screens are tested (and type-checked) against a snapshot of what this code
    /// really sends for the beginner export. When the view changes shape this fails
    /// until the snapshot is regenerated, and the UI tests then run on the new shape:
    ///   MIGA_VIEW_IN=<repo>/fixtures/synthetic/beginner.json \
    ///   MIGA_VIEW_OUT=<repo>/app/src/__tests__/fixtures/view-beginner.json \
    ///   cargo test -p miga-app dump_view -- --ignored
    #[test]
    fn the_view_matches_the_snapshot_the_screens_are_tested_on() {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/synthetic/beginner.json"
        ))
        .unwrap();
        let (view, _) = view_of(&json, "fr", miga_gcsim::run::PINNED_TAG.into()).unwrap();
        let snapshot = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../src/__tests__/fixtures/view-beginner.json"
        ))
        .unwrap();
        // Compared as values: key order and whitespace do not matter.
        assert_eq!(
            serde_json::to_value(&view).unwrap(),
            serde_json::from_str::<serde_json::Value>(&snapshot).unwrap(),
            "the view changed: regenerate app/src/__tests__/fixtures/view-beginner.json (see this test's doc)"
        );
    }

    /// Writes the view of `MIGA_VIEW_IN` to `MIGA_VIEW_OUT` (local UI preview only).
    #[test]
    #[ignore]
    fn dump_view() {
        let (Ok(i), Ok(o)) = (
            std::env::var("MIGA_VIEW_IN"),
            std::env::var("MIGA_VIEW_OUT"),
        ) else {
            return;
        };
        let (v, _) = view_of(
            &std::fs::read_to_string(i).unwrap(),
            "fr",
            miga_gcsim::run::PINNED_TAG.into(),
        )
        .unwrap();
        std::fs::write(o, serde_json::to_string(&v).unwrap()).unwrap();
    }
}
