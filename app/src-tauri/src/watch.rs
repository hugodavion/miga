//! Optional export-folder watcher: monitors a user-chosen folder (such as a
//! teyvat.me / Leyline local export folder or Downloads) and automatically
//! notifies the UI whenever a newer valid GOOD JSON export lands there.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};
use tauri::{Emitter, Manager};

/// Maximum JSON file size accepted by the watcher (25 MiB).
const MAX_WATCH_FILE_BYTES: u64 = 25 * 1024 * 1024;
/// Polling interval when watching a folder (lightweight metadata scan).
const POLL_INTERVAL: Duration = Duration::from_millis(2500);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchConfig {
    pub folder: Option<String>,
    pub last_file: Option<String>,
    pub last_modified: u64,
    pub last_imported_at: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchStatus {
    pub folder: Option<String>,
    pub last_file: Option<String>,
    pub last_imported_at: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WatchImportPayload {
    pub file_name: String,
    pub json: String,
}

pub(crate) struct WatchState {
    config: Mutex<WatchConfig>,
    stop: Arc<AtomicBool>,
}

impl Default for WatchState {
    fn default() -> Self {
        Self {
            config: Mutex::new(WatchConfig::default()),
            stop: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl WatchState {
    pub(crate) fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(dir.join("watch.json"))
}

fn load_config(app: &tauri::AppHandle) -> WatchConfig {
    let Ok(path) = config_path(app) else {
        return WatchConfig::default();
    };
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(app: &tauri::AppHandle, cfg: &WatchConfig) -> Result<(), String> {
    let path = config_path(app)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, body).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn status_of(cfg: &WatchConfig) -> WatchStatus {
    WatchStatus {
        folder: cfg.folder.clone(),
        last_file: cfg.last_file.clone(),
        last_imported_at: cfg.last_imported_at,
    }
}

fn mtime_secs(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Checks whether `text` is valid JSON with top-level `"format": "GOOD"`.
fn is_good_json(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text)
        .ok()
        .and_then(|v| v.get("format").and_then(|f| f.as_str()).map(|s| s == "GOOD"))
        .unwrap_or(false)
}

/// Scans `dir` (top-level only) for the newest `.json` file that is a valid
/// GOOD export and strictly newer than `(after_mtime, last_file)`.
pub(crate) fn find_newest_good_json(
    dir: &Path,
    after_mtime: u64,
    last_file: Option<&str>,
) -> Option<(PathBuf, String, u64, String)> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<(PathBuf, String, u64, u64)> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()).map(String::from) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        if !lower.ends_with(".json") || lower.ends_with(".tmp.json") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let len = meta.len();
        if len == 0 || len > MAX_WATCH_FILE_BYTES {
            continue;
        }
        let mtime = mtime_secs(&meta);
        let is_newer = mtime > after_mtime
            || (mtime == after_mtime && after_mtime > 0 && last_file != Some(name.as_str()));
        if after_mtime == 0 || is_newer {
            candidates.push((path, name, mtime, len));
        }
    }
    // Check newest files first so we do minimal disk reads.
    candidates.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.1.cmp(&a.1)));

    for (path, name, mtime, len) in candidates {
        // Brief stability check avoids reading a file mid-write.
        if let Ok(text) = std::fs::read_to_string(&path)
            && (text.len() as u64) == len
            && is_good_json(&text)
        {
            return Some((path, name, mtime, text));
        }
    }
    None
}

/// Loads persisted watch settings and spawns the lightweight background poller.
pub(crate) fn start(app: tauri::AppHandle) {
    let initial = load_config(&app);
    let state = app.state::<WatchState>();
    if let Ok(mut guard) = state.config.lock() {
        *guard = initial;
    }
    let stop = Arc::clone(&state.stop);

    std::thread::spawn(move || {
        while !stop.load(Ordering::Relaxed) {
            std::thread::sleep(POLL_INTERVAL);
            if stop.load(Ordering::Relaxed) {
                break;
            }
            let cfg = {
                let state = app.state::<WatchState>();
                let Ok(guard) = state.config.lock() else {
                    continue;
                };
                guard.clone()
            };
            let Some(folder) = cfg.folder.as_deref() else {
                continue;
            };
            let dir = Path::new(folder);
            if !dir.is_dir() {
                continue;
            }
            // Only auto-import files strictly newer than the recorded watermark.
            let watermark = cfg.last_modified.max(1);
            let Some((path, file_name, mtime, first_text)) =
                find_newest_good_json(dir, watermark, cfg.last_file.as_deref())
            else {
                continue;
            };
            // Wait briefly and re-check length to ensure the exporter finished writing.
            std::thread::sleep(Duration::from_millis(250));
            let final_text = match std::fs::read_to_string(&path) {
                Ok(t) if t.len() == first_text.len() && is_good_json(&t) => t,
                _ => continue,
            };
            let updated = WatchConfig {
                folder: cfg.folder.clone(),
                last_file: Some(file_name.clone()),
                last_modified: mtime,
                last_imported_at: Some(now_secs()),
            };
            {
                let state = app.state::<WatchState>();
                if let Ok(mut guard) = state.config.lock() {
                    // Only commit if the user did not disable/change the folder mid-scan.
                    if guard.folder != cfg.folder {
                        continue;
                    }
                    *guard = updated.clone();
                }
            }
            let _ = save_config(&app, &updated);
            let _ = app.emit(
                "watch-import",
                WatchImportPayload {
                    file_name,
                    json: final_text,
                },
            );
        }
    });
}

/// Returns the current watched-folder status.
#[tauri::command]
pub(crate) fn watch_folder_get(state: tauri::State<'_, WatchState>) -> WatchStatus {
    let guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
    status_of(&guard)
}

/// Opens a native OS folder picker and starts watching the chosen directory.
#[tauri::command]
pub(crate) async fn watch_folder_pick(
    app: tauri::AppHandle,
) -> Result<WatchStatus, String> {
    use tauri_plugin_dialog::DialogExt;

    let app_clone = app.clone();
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app_clone.dialog().file().blocking_pick_folder()
    })
    .await
    .map_err(|e| e.to_string())?;

    let state = app.state::<WatchState>();
    let Some(folder_path) = picked.and_then(|p| p.into_path().ok()) else {
        let guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
        return Ok(status_of(&guard));
    };

    // Baseline mtime to the newest existing file (or now) so choosing a folder
    // like Downloads never silently overwrites a newer manually imported export.
    let baseline = find_newest_good_json(&folder_path, 0, None)
        .map(|(_, name, mtime, _)| (Some(name), mtime))
        .unwrap_or((None, now_secs()));

    let next = WatchConfig {
        folder: Some(folder_path.to_string_lossy().into_owned()),
        last_file: baseline.0,
        last_modified: baseline.1,
        last_imported_at: None,
    };
    save_config(&app, &next)?;
    {
        let mut guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
        *guard = next.clone();
    }
    Ok(status_of(&next))
}

/// Explicitly imports the newest valid GOOD JSON currently in the watched folder.
#[tauri::command]
pub(crate) async fn watch_folder_scan_now(
    app: tauri::AppHandle,
) -> Result<Option<WatchImportPayload>, String> {
    let folder = {
        let state = app.state::<WatchState>();
        let guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
        guard.folder.clone()
    };
    let Some(folder_str) = folder else {
        return Ok(None);
    };
    let found = tauri::async_runtime::spawn_blocking(move || {
        find_newest_good_json(Path::new(&folder_str), 0, None)
    })
    .await
    .map_err(|e| e.to_string())?;

    let Some((_, file_name, mtime, json)) = found else {
        return Ok(None);
    };
    let state = app.state::<WatchState>();
    let updated = {
        let mut guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
        guard.last_file = Some(file_name.clone());
        guard.last_modified = mtime;
        guard.last_imported_at = Some(now_secs());
        guard.clone()
    };
    let _ = save_config(&app, &updated);
    Ok(Some(WatchImportPayload { file_name, json }))
}

/// Disables export-folder watching and clears its persisted configuration.
#[tauri::command]
pub(crate) fn watch_folder_clear(
    app: tauri::AppHandle,
    state: tauri::State<'_, WatchState>,
) -> Result<(), String> {
    {
        let mut guard = state.config.lock().unwrap_or_else(|e| e.into_inner());
        *guard = WatchConfig::default();
    }
    if let Ok(path) = config_path(&app) {
        let _ = std::fs::remove_file(path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_newest_valid_good_json_and_ignores_other_json() {
        let dir = std::env::temp_dir().join(format!("miga-watch-test-{}", now_secs()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        std::fs::write(dir.join("random.json"), r#"{"hello":"world"}"#).unwrap();
        std::fs::write(dir.join("not_json.txt"), r#"{"format":"GOOD"}"#).unwrap();
        std::fs::write(
            dir.join("a_older.json"),
            r#"{"format":"GOOD","version":2,"source":"test"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("z_newer.json"),
            r#"{"format":"GOOD","version":3,"source":"leyline"}"#,
        )
        .unwrap();

        let hit = find_newest_good_json(&dir, 0, None).unwrap();
        assert_eq!(hit.1, "z_newer.json");
        assert!(hit.3.contains("leyline"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
