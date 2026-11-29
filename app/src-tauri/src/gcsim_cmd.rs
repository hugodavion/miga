//! gcsim in the app (docs/PLAN.md, phase 1): pinned official gcsim installed with the
//! player's consent, community configurations (KQM Sim Database) cached locally,
//! simulations of those rotations with the player's own builds.

use crate::{AppState, account_path};
use miga_gamedata::embedded;
use miga_gcsim::kqm::Entry;
use miga_gcsim::run::PINNED;
use miga_gcsim::{Problem, SimResult, char_key, net, with_account_builds};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamOption {
    /// GOOD keys when owned, gcsim keys otherwise, in config order.
    team: Vec<String>,
    owned: Vec<bool>,
    /// Published variants of this composition.
    variants: usize,
    /// The variant with the highest published DPS.
    best: EntryView,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    id: String,
    description: String,
    submitter: String,
    created: i64,
    published_dps: f64,
    target_count: u32,
}

fn view(e: &Entry) -> EntryView {
    EntryView {
        id: e.id.clone(),
        description: e.description.clone(),
        submitter: e.submitter.clone(),
        created: e.created,
        published_dps: e.published_dps,
        target_count: e.target_count,
    }
}

/// gcsim key → the account's GOOD key, for the characters it owns.
fn owned_map(a: &miga_account::Account) -> BTreeMap<String, String> {
    a.characters
        .iter()
        .map(|c| (char_key(&c.key), c.key.clone()))
        .collect()
}

/// Published compositions the player can (mostly) field: at least `min_owned`
/// members owned, single target, best published variant first.
#[tauri::command]
pub fn kqm_teams(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    min_owned: usize,
) -> Result<Vec<TeamOption>, String> {
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let a = guard.as_ref().ok_or("no account loaded")?;
    let cache = load_cache(&app).ok_or("no community configurations yet")?;
    let owned = owned_map(a);
    let mut groups: BTreeMap<Vec<String>, Vec<&Entry>> = BTreeMap::new();
    for e in cache.entries.iter().filter(|e| e.target_count <= 1) {
        let mut k = e.team.clone();
        k.sort();
        groups.entry(k).or_default().push(e);
    }
    let mut out: Vec<TeamOption> = groups
        .into_values()
        .filter_map(|es| {
            let best = es
                .iter()
                .max_by(|x, y| x.published_dps.total_cmp(&y.published_dps))?;
            let owned_flags: Vec<bool> = best.team.iter().map(|k| owned.contains_key(k)).collect();
            if owned_flags.iter().filter(|x| **x).count() < min_owned {
                return None;
            }
            Some(TeamOption {
                team: best
                    .team
                    .iter()
                    .map(|k| owned.get(k).cloned().unwrap_or_else(|| k.clone()))
                    .collect(),
                owned: owned_flags,
                variants: es.len(),
                best: view(best),
            })
        })
        .collect();
    out.sort_by(|x, y| {
        let ox = x.owned.iter().filter(|b| **b).count();
        let oy = y.owned.iter().filter(|b| **b).count();
        oy.cmp(&ox)
            .then(y.best.published_dps.total_cmp(&x.best.published_dps))
    });
    out.truncate(300);
    Ok(out)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SimView {
    entry: EntryView,
    /// GOOD keys of the characters simulated with the player's builds.
    yours: Vec<String>,
    /// Members kept with the published build (not owned).
    published_builds: Vec<String>,
    result: SimResult,
    problems: Vec<Problem>,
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
    let work = data_dir(&app)?.join("gcsim").join("runs").join("last");
    tauri::async_runtime::spawn_blocking(move || {
        let owned = owned_map(&acc);
        let yours: Vec<String> = entry
            .team
            .iter()
            .filter_map(|k| owned.get(k).cloned())
            .collect();
        let mine: BTreeSet<String> = yours.iter().map(|k| char_key(k)).collect();
        let published_builds: Vec<String> = entry
            .team
            .iter()
            .filter(|k| !mine.contains(*k))
            .cloned()
            .collect();
        let cfg = with_account_builds(embedded(), &acc, &entry, &yours)
            .map_err(|p| serde_json::to_string(&p).unwrap_or_default())?;
        let result = miga_gcsim::run::run(&gcsim, &cfg, &work).map_err(|e| format!("{e:?}"))?;
        Ok(SimView {
            entry: view(&entry),
            yours,
            published_builds,
            result,
            problems: vec![],
        })
    })
    .await
    .map_err(|e| e.to_string())?
}
