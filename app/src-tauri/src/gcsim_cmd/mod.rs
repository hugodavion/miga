//! gcsim in the app: the pinned official gcsim installed with the player's consent,
//! community configurations (KQM Sim Database) cached locally, simulations of those
//! rotations with the player's own builds, and one character's final stats.
//!
//! - [`simulate`]: one character's stats, one rotation's configuration and precise run.
//! - [`advice`]: weapon, artifact and progression tests.
//! - [`analysis`]: the ranking of every rotation the player can field.

use crate::{AppState, account_path};
use miga_gamedata::embedded;
use miga_gcsim::analysis::{Measured, Options};
use miga_gcsim::kqm::Entry;
use miga_gcsim::run::{PINNED, Release, RunError};
use miga_gcsim::{Problem, SimResult, char_key, net, with_account_builds};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::Emitter;

pub mod advice;
pub mod analysis;
pub mod potential;
pub mod simulate;

/// What went wrong, for the page to explain in the player's language.
#[derive(Debug, Serialize)]
#[serde(tag = "code", rename_all = "camelCase")]
pub enum CmdError {
    NotInstalled,
    NoRotations,
    NoAccount,
    /// The build cannot be simulated exactly (missing weapon, piece gcsim does not know…).
    NotSimulable {
        problems: Vec<Problem>,
    },
    /// gcsim refused or failed; its own message.
    Gcsim {
        message: String,
    },
    Timeout {
        seconds: u64,
    },
    Cancelled,
    /// Potential mode: the team has not been optimised yet, so there is no gear of
    /// the player's to test (none is invented).
    NotOptimized,
    /// Potential mode: the owned weapons and artifacts cannot build this team.
    NotOptimizable {
        reason: miga_gcsim::optimize::NotOptimizable,
    },
    /// This build of M.I.G.A. was made without an update feed and key.
    UpdatesNotConfigured,
    /// A newer gcsim release does not give what M.I.G.A. reads: it was removed.
    Incompatible {
        tag: String,
        mismatches: Vec<String>,
    },
    Other {
        message: String,
    },
}

impl From<String> for CmdError {
    fn from(message: String) -> Self {
        crate::log::error("gcsim command", &message);
        CmdError::Other { message }
    }
}

impl From<&str> for CmdError {
    fn from(message: &str) -> Self {
        CmdError::Other {
            message: message.to_string(),
        }
    }
}

impl From<RunError> for CmdError {
    fn from(e: RunError) -> Self {
        if !matches!(e, RunError::Cancelled) {
            crate::log::error("gcsim run", &format!("{e:?}"));
        }
        match e {
            RunError::Gcsim(message) => CmdError::Gcsim { message },
            RunError::Timeout(seconds) => CmdError::Timeout { seconds },
            RunError::Cancelled => CmdError::Cancelled,
            RunError::Io(message) | RunError::Result(message) => CmdError::Other { message },
        }
    }
}

type CmdResult<T> = Result<T, CmdError>;

fn data_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(account_path(app)?
        .parent()
        .ok_or("no data directory")?
        .to_path_buf())
}

fn gcsim_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("gcsim"))
}

fn gcsim_path(app: &tauri::AppHandle, release: &Release) -> Result<PathBuf, String> {
    Ok(gcsim_dir(app)?.join(miga_gcsim::run::binary_filename(&release.tag)))
}

/// The newer release the player adopted after it passed the compatibility check.
fn adopted_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(gcsim_dir(app)?.join("release.json"))
}

/// The release in use: the one the player adopted if it is newer, else the pinned one.
fn active_release(app: &tauri::AppHandle) -> Result<Release, String> {
    let adopted = std::fs::read_to_string(adopted_path(app)?)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    Ok(miga_gcsim::run::release_in_use(adopted))
}

/// Tag of the gcsim release currently active (adopted or pinned).
pub(crate) fn active_tag(app: &tauri::AppHandle) -> String {
    active_release(app)
        .map(|r| r.tag.to_string())
        .unwrap_or_else(|_| PINNED.tag.to_string())
}

fn keys_path(dir: &std::path::Path, tag: &str) -> PathBuf {
    dir.join(format!("keys-{tag}.json"))
}

/// Loads the cached key catalog of the active gcsim release (or restores the
/// bundled catalog when the pinned release is active).
pub(crate) fn load_active_keys(app: &tauri::AppHandle) {
    let Ok(release) = active_release(app) else {
        miga_gcsim::reset_keys();
        return;
    };
    if release.tag == PINNED.tag {
        miga_gcsim::reset_keys();
        return;
    }
    let loaded = gcsim_dir(app)
        .ok()
        .and_then(|d| std::fs::read_to_string(keys_path(&d, &release.tag)).ok())
        .and_then(|t| serde_json::from_str::<miga_gcsim::Keys>(&t).ok());
    match loaded {
        Some(k) => miga_gcsim::set_keys(k),
        None => miga_gcsim::reset_keys(),
    }
}

fn cache_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("kqm_db.json"))
}

fn custom_rotations_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("custom_rotations.json"))
}

fn read_custom_rotations(app: &tauri::AppHandle) -> Vec<Entry> {
    custom_rotations_path(app)
        .ok()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<Vec<Entry>>(&t).ok())
        .unwrap_or_default()
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cache {
    /// Unix seconds.
    fetched_at: u64,
    entries: Vec<Entry>,
}

/// File identity used to keep a check valid until the file changes.
fn stamp(p: &std::path::Path) -> Option<(u64, std::time::SystemTime)> {
    let m = std::fs::metadata(p).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// Removes the gcsim programs left by older releases (about 37 MB each).
fn remove_obsolete_programs(dir: &std::path::Path, in_use: &str) {
    let names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|f| f.file_name().into_string().ok())
        .collect();
    for name in miga_gcsim::run::obsolete_programs(&names, in_use) {
        // One still running cannot be removed on Windows: it goes next time.
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// The gcsim in use, checked (size and SHA-256) once and again whenever the file
/// changes; `None` when it is missing or does not match.
fn checked_gcsim(app: &tauri::AppHandle, state: &AppState) -> Result<Option<PathBuf>, String> {
    let release = active_release(app)?;
    let p = gcsim_path(app, &release)?;
    let Some((size, time)) = stamp(&p) else {
        return Ok(None);
    };
    let now = (p.clone(), size, time);
    let mut ok = state.gcsim_checked.lock().map_err(|e| e.to_string())?;
    if ok.as_ref() != Some(&now) {
        *ok = net::verify(&p, &release).then_some(now);
        // Only once the one in use is known to be good.
        if ok.is_some() {
            remove_obsolete_programs(&gcsim_dir(app)?, &release.tag);
        }
    }
    Ok(ok.is_some().then_some(p))
}

fn gcsim(app: &tauri::AppHandle, state: &AppState) -> CmdResult<PathBuf> {
    checked_gcsim(app, state)?.ok_or(CmdError::NotInstalled)
}

/// The community configurations + user's custom rotations, read from disk once and kept in memory.
fn rotations(app: &tauri::AppHandle, state: &AppState) -> Result<Option<Arc<Cache>>, String> {
    let mut slot = state.rotations.lock().map_err(|e| e.to_string())?;
    if slot.is_none() {
        let mut cache = std::fs::read_to_string(cache_path(app)?)
            .ok()
            .and_then(|t| serde_json::from_str::<Cache>(&t).ok());
        let custom = read_custom_rotations(app);
        if !custom.is_empty() {
            match &mut cache {
                Some(c) => c.entries.extend(custom),
                None => {
                    cache = Some(Cache {
                        fetched_at: now(),
                        entries: custom,
                    });
                }
            }
        }
        *slot = cache.map(Arc::new);
    }
    Ok(slot.clone())
}

fn account(state: &AppState) -> CmdResult<miga_account::Account> {
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    guard.as_ref().cloned().ok_or(CmdError::NoAccount)
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GcsimStatus {
    installed: bool,
    /// The release in use, and the one M.I.G.A. ships with.
    tag: String,
    pinned_tag: &'static str,
    size: u64,
    /// Configurations in the local cache, and when they were fetched.
    cached: usize,
    fetched_at: Option<u64>,
    /// The cached rotations carry their published fight length (copies fetched by
    /// older versions do not: fights then last 90 s).
    durations_known: bool,
}

#[tauri::command]
pub fn gcsim_status(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
) -> CmdResult<GcsimStatus> {
    let cache = rotations(&app, &state)?;
    let release = active_release(&app)?;
    Ok(GcsimStatus {
        installed: checked_gcsim(&app, &state)?.is_some(),
        tag: release.tag.to_string(),
        pinned_tag: miga_gcsim::run::PINNED_TAG,
        size: release.size,
        cached: cache.as_ref().map(|c| c.entries.len()).unwrap_or(0),
        durations_known: cache
            .as_ref()
            .is_some_and(|c| c.entries.iter().any(|e| e.sim_duration > 0.0)),
        fetched_at: cache.map(|c| c.fetched_at),
    })
}

/// Downloads the gcsim release in use (called only after the player agreed).
#[tauri::command]
pub async fn gcsim_install(app: tauri::AppHandle) -> CmdResult<()> {
    let release = active_release(&app)?;
    let p = gcsim_path(&app, &release)?;
    tauri::async_runtime::spawn_blocking(move || net::install(&p, &release))
        .await
        .map_err(|e| e.to_string())?
        .map_err(CmdError::from)
}

/// gcsim's latest final release as GitHub describes it (tag, size, SHA-256).
#[tauri::command]
pub async fn gcsim_latest() -> CmdResult<Release> {
    tauri::async_runtime::spawn_blocking(net::latest_release)
        .await
        .map_err(|e| e.to_string())?
        .map_err(CmdError::from)
}

/// Downloads gcsim's latest release, checks its size and SHA-256 against what
/// GitHub publishes, then runs the compatibility check (`miga_gcsim::compat`).
/// Only a release that passes both is used from then on; any other is removed.
/// Returns the tag in use.
#[tauri::command]
pub async fn gcsim_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> CmdResult<String> {
    let current = active_release(&app)?;
    let dir = gcsim_dir(&app)?;
    let adopted = adopted_path(&app)?;
    let release = tauri::async_runtime::spawn_blocking(move || -> CmdResult<Release> {
        let latest = net::latest_release()?;
        if latest.tag == current.tag {
            return Ok(latest);
        }
        let exe = dir.join(miga_gcsim::run::binary_filename(&latest.tag));
        net::install(&exe, &latest)?;
        let found = match miga_gcsim::compat::check(&exe, &dir.join("work").join("compat")) {
            Ok(found) => found,
            Err(e) => vec![format!("{e:?}")],
        };
        if !found.is_empty() {
            let _ = std::fs::remove_file(&exe);
            crate::log::error("gcsim update", &format!("{}: {found:?}", latest.tag));
            return Err(CmdError::Incompatible {
                tag: latest.tag.to_string(),
                mismatches: found,
            });
        }
        if latest.tag == PINNED.tag {
            let _ = std::fs::remove_file(&adopted);
            miga_gcsim::reset_keys();
        } else {
            // Fetch the catalog of known characters/weapons/sets for this release
            // so newly added items become simulable without rebuilding M.I.G.A.
            match net::fetch_catalog_keys(&latest.tag) {
                Ok(k) => {
                    if let Ok(json) = serde_json::to_string(&k) {
                        let _ = std::fs::write(keys_path(&dir, &latest.tag), json);
                    }
                    miga_gcsim::set_keys(k);
                }
                Err(e) => {
                    crate::log::error("gcsim keys", &format!("{}: {e}", latest.tag));
                    miga_gcsim::reset_keys();
                }
            }
            let text = serde_json::to_string(&latest).map_err(|e| e.to_string())?;
            analysis::write_atomic(&adopted, &text)?;
        }
        Ok(latest)
    })
    .await
    .map_err(|e| e.to_string())??;
    *state.gcsim_checked.lock().map_err(|e| e.to_string())? = None;
    Ok(release.tag.to_string())
}

/// Goes back to the release M.I.G.A. ships with (installed again if missing).
#[tauri::command]
pub fn gcsim_use_pinned(app: tauri::AppHandle, state: tauri::State<AppState>) -> CmdResult<()> {
    let p = adopted_path(&app)?;
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    miga_gcsim::reset_keys();
    *state.gcsim_checked.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}

/// Fetches the community configurations (called only after the player agreed).
#[tauri::command]
pub async fn kqm_sync(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> CmdResult<usize> {
    let path = cache_path(&app)?;
    let app_ev = app.clone();
    let cache = tauri::async_runtime::spawn_blocking(move || -> Result<Cache, String> {
        let entries: Vec<Entry> = net::fetch_all_with_progress(100, 200, |n| {
            let _ = app_ev.emit("kqm-sync-progress", n);
        })?
        .into_iter()
        .filter(|e| e.valid)
        .collect();
        let cache = Cache {
            fetched_at: now(),
            entries,
        };
        analysis::write_atomic(
            &path,
            &serde_json::to_string(&cache).map_err(|e| e.to_string())?,
        )?;
        Ok(cache)
    })
    .await
    .map_err(|e| e.to_string())??;
    let n = cache.entries.len();
    // Clear in-memory cache so the next read merges KQM + custom rotations cleanly.
    *state.rotations.lock().map_err(|e| e.to_string())? = None;
    Ok(n)
}

/// Lists the player's custom gcsim rotations (stored apart from the KQM DB cache).
#[tauri::command]
pub fn custom_rotations_list(app: tauri::AppHandle) -> CmdResult<Vec<Entry>> {
    Ok(read_custom_rotations(&app))
}

/// Adds a user-supplied gcsim configuration so it is ranked and optimized alongside KQM rotations.
#[tauri::command]
pub fn custom_rotation_add(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    description: String,
    config: String,
) -> CmdResult<Entry> {
    let id = format!("custom-{}", miga_gcsim::analysis::config_key(&config));
    let entry = miga_gcsim::kqm::parse_custom_entry(id, description.trim().to_string(), &config)
        .map_err(CmdError::from)?;
    let mut list = read_custom_rotations(&app);
    list.retain(|e| e.id != entry.id);
    list.push(entry.clone());
    let path = custom_rotations_path(&app)?;
    analysis::write_atomic(
        &path,
        &serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?,
    )?;
    *state.rotations.lock().map_err(|e| e.to_string())? = None;
    Ok(entry)
}

/// Removes a custom rotation by id.
#[tauri::command]
pub fn custom_rotation_remove(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    id: String,
) -> CmdResult<()> {
    let mut list = read_custom_rotations(&app);
    list.retain(|e| e.id != id);
    let path = custom_rotations_path(&app)?;
    analysis::write_atomic(
        &path,
        &serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?,
    )?;
    *state.rotations.lock().map_err(|e| e.to_string())? = None;
    Ok(())
}

/// gcsim key → the account's GOOD key, for the characters it owns.
fn owned_map(a: &miga_account::Account) -> BTreeMap<String, String> {
    miga_gcsim::owned_key_map(a)
}

// --- run settings ------------------------------------------------------------------

/// Fights per variant when ranking (the best teams are then re-run precisely).
const RANK_ITERATIONS: u32 = 30;
/// Best compositions replayed at 1,000 fights after the ranking.
const CONFIRM_TOP: usize = 10;
/// Same for each number of targets above one (fewer: those fights are slower).
const CONFIRM_TOP_MULTI: usize = 3;
/// gcsim processes at once (each already uses every core).
const RANK_WORKERS: usize = 3;

/// Fights of the precise run.
const PRECISE_ITERATIONS: u32 = 1000;

fn analysis_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(gcsim_dir(app)?.join("analysis.json"))
}

/// Measurements of the last analysis by exact gcsim configuration: an unchanged
/// configuration is reused instead of simulated again. One file per gcsim release.
fn measured_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let tag = active_release(app)?.tag;
    Ok(gcsim_dir(app)?.join(format!("measured-{tag}.json")))
}

/// Saved measurements by exact configuration (empty when missing or unreadable).
fn read_measured(p: &std::path::Path) -> BTreeMap<String, Measured> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}
