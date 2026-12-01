//! gcsim in the app: the pinned official gcsim installed with the player's consent,
//! community configurations (KQM Sim Database) cached locally, simulations of those
//! rotations with the player's own builds, and one character's final stats.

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

/// Final stats of one owned character as gcsim computes them: a one-character
/// fight with the account's build (level, talents, weapon, artifacts and their set),
/// read from gcsim's own result. Static weapon and set effects are included; team
/// buffs and effects that need a trigger in combat are not.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CharacterStats {
    stats: BTreeMap<String, f64>,
    sim_version: String,
}

#[tauri::command]
pub async fn gcsim_character_stats(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    key: String,
) -> CmdResult<CharacterStats> {
    let gcsim = gcsim(&app, &state)?;
    let acc = account(&state)?;
    // One folder per character, so two sheets opened in a row never share a result file.
    let work = data_dir(&app)?
        .join("gcsim")
        .join("runs")
        .join(format!("stats-{}", char_key(&key)));
    tauri::async_runtime::spawn_blocking(move || {
        let ck = char_key(&key);
        let settings = miga_gcsim::Settings {
            iterations: 1,
            duration: 1.0,
            ..Default::default()
        };
        let cfg = miga_gcsim::config(
            embedded(),
            &acc,
            std::slice::from_ref(&key),
            &format!("{ck} attack;\n"),
            &settings,
        )
        .map_err(|problems| CmdError::NotSimulable { problems })?;
        let r = miga_gcsim::run::run(&gcsim, &cfg, &work)?;
        let stats = r
            .final_stats
            .into_values()
            .next()
            .ok_or("gcsim returned no character")?;
        Ok(CharacterStats {
            stats,
            sim_version: r.sim_version,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimView {
    result: SimResult,
}

/// Fights of the precise run.
const PRECISE_ITERATIONS: u32 = 1000;

/// The published rotation `entry_id` with the player's builds, as a fixed fight of
/// its published length (90 s when unknown) and `iterations` fights: exactly what
/// gcsim is given.
fn entry_config(
    app: &tauri::AppHandle,
    state: &AppState,
    entry_id: &str,
    iterations: u32,
) -> CmdResult<(String, BTreeMap<String, String>)> {
    let cache = rotations(app, state)?.ok_or(CmdError::NoRotations)?;
    let entry = cache
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .ok_or("configuration not found")?;
    let acc = account(state)?;
    let owned = owned_map(&acc);
    let yours: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    let cfg = with_account_builds(embedded(), &acc, entry, &yours)
        .map_err(|problems| CmdError::NotSimulable { problems })?;
    let secs = if entry.sim_duration > 0.0 {
        entry.sim_duration
    } else {
        90.0
    };
    let cfg = miga_gcsim::with_iterations(&miga_gcsim::with_duration(&cfg, secs), iterations);
    Ok((cfg, owned))
}

/// The exact gcsim configuration of a ranked team (ranking fights), to read or copy.
#[tauri::command]
pub fn gcsim_config(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    entry_id: String,
) -> CmdResult<String> {
    Ok(entry_config(&app, &state, &entry_id, RANK_ITERATIONS)?.0)
}

/// Runs a published configuration with the player's builds, 1,000 fights.
#[tauri::command]
pub async fn gcsim_simulate(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> CmdResult<SimView> {
    let gcsim = gcsim(&app, &state)?;
    let (cfg, owned) = entry_config(&app, &state, &entry_id, PRECISE_ITERATIONS)?;
    // One folder per rotation: two precise runs never share a result file.
    let work = data_dir(&app)?.join("gcsim").join("runs").join(format!(
        "sim-{}",
        entry_id.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
    ));
    tauri::async_runtime::spawn_blocking(move || {
        let result = miga_gcsim::run::run(&gcsim, &cfg, &work)?.keyed_by(&owned);
        Ok(SimView { result })
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- account analysis ------------------------------------------------------------

/// Fights per variant when ranking (the best teams are then re-run precisely).
const RANK_ITERATIONS: u32 = 30;
/// Best compositions replayed at 1,000 fights after the ranking.
const CONFIRM_TOP: usize = 10;
/// Same for each number of targets above one (fewer: those fights are slower).
const CONFIRM_TOP_MULTI: usize = 3;
/// gcsim processes at once (each already uses every core).
const RANK_WORKERS: usize = 3;

fn analysis_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("gcsim").join("analysis.json"))
}

/// Measurements of the last analysis by exact gcsim configuration: an unchanged
/// configuration is reused instead of simulated again.
fn measured_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("gcsim").join("measured.json"))
}

/// Measurements of advice tests (weapons, artifacts), kept apart from the analysis
/// (which rewrites its own).
fn advice_measured_path(app: &tauri::AppHandle, kind: &str) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("gcsim")
        .join(format!("measured-{kind}.json")))
}

fn read_measured(p: &std::path::Path) -> BTreeMap<String, Measured> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct AdviceProgress {
    kind: &'static str,
    entry_id: String,
    done: usize,
    total: usize,
}

/// An advice test from `miga_gcsim::optimize`, run on one published rotation.
type AdviceRun<T> = fn(
    &miga_gamedata::GameData,
    &miga_account::Account,
    &Entry,
    &std::path::Path,
    &std::path::Path,
    &miga_gcsim::optimize::Options,
    &(dyn Fn(usize, usize) + Sync),
) -> Option<(T, BTreeMap<String, Measured>)>;

/// Runs an advice test on a ranked team with the team's published rotation:
/// progress sent as "gcsim-advice-progress", stopped by [`gcsim_cancel`], every
/// measurement kept to be reused.
async fn advice<T: Send + 'static>(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    kind: &'static str,
    run: AdviceRun<T>,
) -> CmdResult<T> {
    use tauri::Emitter;
    let gcsim = gcsim(&app, &state)?;
    let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
    let entry = cache
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .cloned()
        .ok_or("configuration not found")?;
    let acc = account(&state)?;
    let work = data_dir(&app)?.join("gcsim").join("runs").join(kind);
    let (analysis_measured, saved_path) = (measured_path(&app)?, advice_measured_path(&app, kind)?);
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut known = read_measured(&analysis_measured);
        let mut saved = read_measured(&saved_path);
        known.extend(saved.clone());
        let opts = miga_gcsim::optimize::Options {
            iterations: RANK_ITERATIONS,
            confirm_iterations: PRECISE_ITERATIONS,
            workers: RANK_WORKERS,
            cancel: Some(&cancel),
            known: &known,
        };
        let (out, measured) = run(
            embedded(),
            &acc,
            &entry,
            &gcsim,
            &work,
            &opts,
            &|done, total| {
                let _ = app2.emit(
                    "gcsim-advice-progress",
                    AdviceProgress {
                        kind,
                        entry_id: entry.id.clone(),
                        done,
                        total,
                    },
                );
            },
        )
        .ok_or(CmdError::Cancelled)?;
        saved.extend(measured);
        std::fs::write(
            &saved_path,
            serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Every weapon the player owns tried on each member of a ranked team.
#[tauri::command]
pub async fn gcsim_weapons(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> CmdResult<Vec<miga_gcsim::optimize::MemberWeapons>> {
    advice(
        app,
        state,
        entry_id,
        "weapons",
        miga_gcsim::optimize::weapons,
    )
    .await
}

/// Each member of a ranked team raised one step at a time (talent, level, weapon level).
#[tauri::command]
pub async fn gcsim_progression(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> CmdResult<Vec<miga_gcsim::optimize::StepGain>> {
    advice(
        app,
        state,
        entry_id,
        "progression",
        miga_gcsim::optimize::progression,
    )
    .await
}

/// Every owned 5★ artifact tried in each slot of each member of a ranked team.
#[tauri::command]
pub async fn gcsim_artifacts(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> CmdResult<miga_gcsim::optimize::ArtifactAdvice> {
    advice(
        app,
        state,
        entry_id,
        "artifacts",
        miga_gcsim::optimize::artifacts,
    )
    .await
}

/// Stops the running analysis: its gcsim processes are killed and the previous
/// analysis is kept.
#[tauri::command]
pub fn gcsim_cancel(state: tauri::State<AppState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// A short fingerprint of what the analysis depends on: the builds, the
/// configurations fetched, the gcsim release and what an analysis records.
fn fingerprint(acc: &miga_account::Account, fetched_at: u64) -> String {
    // Only what gcsim uses: a new export of the same builds (new resin, new Abyss
    // period…) keeps the analysis current.
    let text =
        serde_json::to_string(&(&acc.characters, &acc.weapons, &acc.artifacts)).unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}-{fetched_at}-{}-{ANALYSIS_FORMAT}", PINNED.tag)
}

/// Bumped when a saved analysis lacks something the page needs or was made under
/// other rules, so it shows as out of date (3: unknown sets now block a build;
/// 4: the best compositions are confirmed at 1,000 fights; 5: multi-target rotations).
const ANALYSIS_FORMAT: u32 = 5;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedAnalysis {
    fingerprint: String,
    /// Unix seconds.
    created: u64,
    iterations: u32,
    analysis: miga_gcsim::analysis::Analysis,
    /// Whether it still matches the account and configurations loaded now.
    #[serde(default)]
    current: bool,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Progress {
    done: usize,
    total: usize,
}

/// The last analysis, if any (flagged when the builds or rotations changed since).
#[tauri::command]
pub fn gcsim_analysis(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
) -> CmdResult<Option<SavedAnalysis>> {
    let Ok(t) = std::fs::read_to_string(analysis_path(&app)?) else {
        return Ok(None);
    };
    let mut saved: SavedAnalysis = serde_json::from_str(&t).map_err(|e| e.to_string())?;
    let fetched = rotations(&app, &state)?.map(|c| c.fetched_at).unwrap_or(0);
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    saved.current = guard
        .as_ref()
        .is_some_and(|a| fingerprint(a, fetched) == saved.fingerprint);
    Ok(Some(saved))
}

/// Replays every published composition the player can field with the player's
/// builds and ranks them by the player's DPS (progress sent as "gcsim-progress").
#[tauri::command]
pub async fn gcsim_analyze(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> CmdResult<SavedAnalysis> {
    use tauri::Emitter;
    let gcsim = gcsim(&app, &state)?;
    let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
    let acc = account(&state)?;
    let work = data_dir(&app)?.join("gcsim").join("runs");
    let out = analysis_path(&app)?;
    let measured_out = measured_path(&app)?;
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<SavedAnalysis> {
        let known = read_measured(&measured_out);
        let opts = Options {
            iterations: RANK_ITERATIONS,
            workers: RANK_WORKERS,
            cancel: Some(&cancel),
            known: &known,
            confirm: CONFIRM_TOP,
            confirm_multi: CONFIRM_TOP_MULTI,
            confirm_iterations: PRECISE_ITERATIONS,
        };
        let (analysis, measured) = miga_gcsim::analysis::analyze(
            embedded(),
            &acc,
            &cache.entries,
            &gcsim,
            &work,
            &opts,
            &|done, total| {
                let _ = app2.emit("gcsim-progress", Progress { done, total });
            },
        )
        .ok_or(CmdError::Cancelled)?;
        std::fs::write(
            &measured_out,
            serde_json::to_string(&measured).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        let saved = SavedAnalysis {
            fingerprint: fingerprint(&acc, cache.fetched_at),
            created: now(),
            iterations: RANK_ITERATIONS,
            analysis,
            current: true,
        };
        std::fs::write(
            &out,
            serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok(saved)
    })
    .await
    .map_err(|e| e.to_string())?
}
