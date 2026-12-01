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
use miga_gcsim::run::{PINNED, RunError};
use miga_gcsim::{Problem, SimResult, char_key, net, with_account_builds};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

pub mod advice;
pub mod analysis;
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

fn gcsim_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("gcsim")
        .join(format!("gcsim_{}.exe", PINNED.tag)))
}

fn cache_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("kqm_db.json"))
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

/// The pinned gcsim, checked (size and SHA-256) once and again whenever the file
/// changes; `None` when it is missing or does not match.
fn checked_gcsim(app: &tauri::AppHandle, state: &AppState) -> Result<Option<PathBuf>, String> {
    let p = gcsim_path(app)?;
    let Some(now) = stamp(&p) else {
        return Ok(None);
    };
    let mut ok = state.gcsim_checked.lock().map_err(|e| e.to_string())?;
    if *ok != Some(now) {
        *ok = net::verify(&p).then_some(now);
    }
    Ok(ok.is_some().then_some(p))
}

fn gcsim(app: &tauri::AppHandle, state: &AppState) -> CmdResult<PathBuf> {
    checked_gcsim(app, state)?.ok_or(CmdError::NotInstalled)
}

/// The community configurations, read from disk once and kept in memory.
fn rotations(app: &tauri::AppHandle, state: &AppState) -> Result<Option<Arc<Cache>>, String> {
    let mut slot = state.rotations.lock().map_err(|e| e.to_string())?;
    if slot.is_none() {
        *slot = std::fs::read_to_string(cache_path(app)?)
            .ok()
            .and_then(|t| serde_json::from_str::<Cache>(&t).ok())
            .map(Arc::new);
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
    tag: &'static str,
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
    Ok(GcsimStatus {
        installed: checked_gcsim(&app, &state)?.is_some(),
        tag: PINNED.tag,
        size: PINNED.size,
        cached: cache.as_ref().map(|c| c.entries.len()).unwrap_or(0),
        durations_known: cache
            .as_ref()
            .is_some_and(|c| c.entries.iter().any(|e| e.sim_duration > 0.0)),
        fetched_at: cache.map(|c| c.fetched_at),
    })
}

/// Downloads the official gcsim release (called only after the player agreed).
#[tauri::command]
pub async fn gcsim_install(app: tauri::AppHandle) -> CmdResult<()> {
    let p = gcsim_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || net::install(&p))
        .await
        .map_err(|e| e.to_string())?
        .map_err(CmdError::from)
}

/// Fetches the community configurations (called only after the player agreed).
#[tauri::command]
pub async fn kqm_sync(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> CmdResult<usize> {
    let path = cache_path(&app)?;
    let cache = tauri::async_runtime::spawn_blocking(move || -> Result<Cache, String> {
        let entries: Vec<Entry> = net::fetch_all(100, 200)?
            .into_iter()
            .filter(|e| e.valid)
            .collect();
        let cache = Cache {
            fetched_at: now(),
            entries,
        };
        std::fs::write(
            path,
            serde_json::to_string(&cache).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok(cache)
    })
    .await
    .map_err(|e| e.to_string())??;
    let n = cache.entries.len();
    *state.rotations.lock().map_err(|e| e.to_string())? = Some(Arc::new(cache));
    Ok(n)
}

/// gcsim key → the account's GOOD key, for the characters it owns.
fn owned_map(a: &miga_account::Account) -> BTreeMap<String, String> {
    a.characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect()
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
    Ok(data_dir(app)?.join("gcsim").join("analysis.json"))
}

/// Measurements of the last analysis by exact gcsim configuration: an unchanged
/// configuration is reused instead of simulated again.
fn measured_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("gcsim").join("measured.json"))
}

/// Saved measurements by exact configuration (empty when missing or unreadable).
fn read_measured(p: &std::path::Path) -> BTreeMap<String, Measured> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}
