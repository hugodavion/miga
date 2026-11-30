//! gcsim in the app (docs/PLAN.md, phase 1): pinned official gcsim installed with the
//! player's consent, community configurations (KQM Sim Database) cached locally,
//! simulations of those rotations with the player's own builds.

use crate::{AppState, account_path};
use miga_gamedata::embedded;
use miga_gcsim::kqm::Entry;
use miga_gcsim::run::PINNED;
use miga_gcsim::{SimResult, char_key, net, with_account_builds};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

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
struct Cache {
    /// Unix seconds.
    fetched_at: u64,
    entries: Vec<Entry>,
}

fn load_cache(app: &tauri::AppHandle) -> Option<Cache> {
    let t = std::fs::read_to_string(cache_path(app).ok()?).ok()?;
    serde_json::from_str(&t).ok()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GcsimStatus {
    installed: bool,
    tag: &'static str,
    size: u64,
    url: &'static str,
    sha256: &'static str,
    /// Configurations in the local cache, and when they were fetched.
    cached: usize,
    fetched_at: Option<u64>,
}

#[tauri::command]
pub fn gcsim_status(app: tauri::AppHandle) -> Result<GcsimStatus, String> {
    let p = gcsim_path(&app)?;
    let cache = load_cache(&app);
    Ok(GcsimStatus {
        installed: p.exists() && net::verify(&p),
        tag: PINNED.tag,
        size: PINNED.size,
        url: PINNED.url,
        sha256: PINNED.sha256,
        cached: cache.as_ref().map(|c| c.entries.len()).unwrap_or(0),
        fetched_at: cache.map(|c| c.fetched_at),
    })
}

/// Downloads the official gcsim release (called only after the player agreed).
#[tauri::command]
pub async fn gcsim_install(app: tauri::AppHandle) -> Result<(), String> {
    let p = gcsim_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || net::install(&p))
        .await
        .map_err(|e| e.to_string())?
}

/// Fetches the community configurations (called only after the player agreed).
#[tauri::command]
pub async fn kqm_sync(app: tauri::AppHandle) -> Result<usize, String> {
    let path = cache_path(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let entries: Vec<Entry> = net::fetch_all(100, 200)?
            .into_iter()
            .filter(|e| e.valid)
            .collect();
        let n = entries.len();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let json = serde_json::to_string(&Cache {
            fetched_at: now,
            entries,
        })
        .map_err(|e| e.to_string())?;
        std::fs::write(path, json).map_err(|e| e.to_string())?;
        Ok(n)
    })
    .await
    .map_err(|e| e.to_string())?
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
) -> Result<CharacterStats, String> {
    let gcsim = gcsim_path(&app)?;
    if !net::verify(&gcsim) {
        return Err("gcsim is not installed".into());
    }
    let acc = {
        let guard = state.account.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("no account loaded")?.clone()
    };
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
        .map_err(|p| serde_json::to_string(&p).unwrap_or_default())?;
        let r = miga_gcsim::run::run(&gcsim, &cfg, &work).map_err(|e| format!("{e:?}"))?;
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

/// Runs a published configuration with the player's builds for the members owned.
#[tauri::command]
pub async fn gcsim_simulate(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> Result<SimView, String> {
    let gcsim = gcsim_path(&app)?;
    if !net::verify(&gcsim) {
        return Err("gcsim is not installed".into());
    }
    let cache = load_cache(&app).ok_or("no community configurations yet")?;
    let entry = cache
        .entries
        .into_iter()
        .find(|e| e.id == entry_id)
        .ok_or("configuration not found")?;
    let acc = {
        let guard = state.account.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("no account loaded")?.clone()
    };
    // One folder per rotation: two precise runs never share a result file.
    let work = data_dir(&app)?.join("gcsim").join("runs").join(format!(
        "sim-{}",
        entry_id.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
    ));
    tauri::async_runtime::spawn_blocking(move || {
        let owned = owned_map(&acc);
        let yours: Vec<String> = entry
            .team
            .iter()
            .filter_map(|k| owned.get(k).cloned())
            .collect();
        let cfg = with_account_builds(embedded(), &acc, &entry, &yours)
            .map_err(|p| serde_json::to_string(&p).unwrap_or_default())?;
        // Same fight as the ranking (published length, fixed), 1,000 fights.
        let secs = if entry.sim_duration > 0.0 {
            entry.sim_duration
        } else {
            90.0
        };
        let cfg = miga_gcsim::with_iterations(&miga_gcsim::with_duration(&cfg, secs), 1000);
        let result = miga_gcsim::run::run(&gcsim, &cfg, &work)
            .map_err(|e| format!("{e:?}"))?
            .keyed_by(&owned);
        Ok(SimView { result })
    })
    .await
    .map_err(|e| e.to_string())?
}

// --- account analysis ------------------------------------------------------------

/// Fights per variant when ranking (the best teams are then re-run precisely).
const RANK_ITERATIONS: u32 = 30;
/// gcsim processes at once (each already uses every core).
const RANK_WORKERS: usize = 3;

fn analysis_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(data_dir(app)?.join("gcsim").join("analysis.json"))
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

/// Bumped when a saved analysis lacks something the page needs, so it shows as
/// out of date (2: team profile measured by gcsim).
const ANALYSIS_FORMAT: u32 = 2;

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

/// The last analysis, if any (flagged when the account or rotations changed since).
#[tauri::command]
pub fn gcsim_analysis(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
) -> Result<Option<SavedAnalysis>, String> {
    let Ok(t) = std::fs::read_to_string(analysis_path(&app)?) else {
        return Ok(None);
    };
    let mut saved: SavedAnalysis = serde_json::from_str(&t).map_err(|e| e.to_string())?;
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let fetched = load_cache(&app).map(|c| c.fetched_at).unwrap_or(0);
    saved.current = guard
        .as_ref()
        .is_some_and(|a| fingerprint(a, fetched) == saved.fingerprint);
    Ok(Some(saved))
}

/// Replays every published composition the player fully owns with the player's
/// builds and ranks them by the player's DPS (progress sent as "gcsim-progress").
#[tauri::command]
pub async fn gcsim_analyze(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<SavedAnalysis, String> {
    use tauri::Emitter;
    let gcsim = gcsim_path(&app)?;
    if !net::verify(&gcsim) {
        return Err("gcsim is not installed".into());
    }
    let cache = load_cache(&app).ok_or("no community configurations yet")?;
    let acc = {
        let guard = state.account.lock().map_err(|e| e.to_string())?;
        guard.as_ref().ok_or("no account loaded")?.clone()
    };
    let work = data_dir(&app)?.join("gcsim").join("runs");
    let out = analysis_path(&app)?;
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let analysis = miga_gcsim::analysis::analyze(
            embedded(),
            &acc,
            &cache.entries,
            &gcsim,
            &work,
            RANK_ITERATIONS,
            RANK_WORKERS,
            &|done, total| {
                let _ = app2.emit("gcsim-progress", Progress { done, total });
            },
        );
        let saved = SavedAnalysis {
            fingerprint: fingerprint(&acc, cache.fetched_at),
            created: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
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
