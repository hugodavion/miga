//! The ranking of every published rotation the player can field, its saved copy
//! and its cancellation.

use super::*;

/// Stops the running analysis: its gcsim processes are killed and the previous
/// analysis is kept.
#[tauri::command]
pub fn gcsim_cancel(state: tauri::State<AppState>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// A short fingerprint of what the analysis depends on: the builds, the
/// configurations fetched (including custom rotations), the gcsim release and format.
pub(super) fn fingerprint(
    acc: &miga_account::Account,
    fetched_at: u64,
    tag: &str,
    custom_ids: &[String],
) -> String {
    // Only what gcsim uses: a new export of the same builds (new resin, new Abyss
    // period…) keeps the analysis current.
    let text = serde_json::to_string(&(&acc.characters, &acc.weapons, &acc.artifacts, custom_ids))
        .unwrap_or_default();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}-{fetched_at}-{tag}-{ANALYSIS_FORMAT}")
}

pub(super) fn custom_ids(app: &tauri::AppHandle) -> Vec<String> {
    read_custom_rotations(app)
        .into_iter()
        .map(|e| e.id)
        .collect()
}

/// Bumped when a saved analysis lacks something the page needs or was made under
/// other rules, so it shows as out of date (3: unknown sets now block a build;
/// 4: the best compositions are confirmed at 1,000 fights; 5: multi-target rotations;
/// 6: KQM-aware auto-equip, constellation matching, Favonius deadlock filter;
/// 7: real gcsim `insufficient_energy` ER-rescue & unified lvl-90 Potential mode).
const ANALYSIS_FORMAT: u32 = 8;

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

fn analysis_file(
    app: &tauri::AppHandle,
    potential: bool,
    max_levels: bool,
    owned_weapons_only: bool,
) -> Result<PathBuf, String> {
    // The "my weapons only" box changes which variants are kept: its own file, so
    // switching it never shows the other ranking.
    if potential && owned_weapons_only {
        Ok(gcsim_dir(app)?.join("analysis-potential-owned.json"))
    } else if potential && max_levels {
        Ok(gcsim_dir(app)?.join("analysis-potential-max.json"))
    } else if potential {
        Ok(gcsim_dir(app)?.join("analysis-potential.json"))
    } else {
        analysis_path(app)
    }
}

/// Writes JSON atomically (`.tmp` then rename) so a crash or power loss never
/// leaves a half-written corrupted file on disk.
pub(super) fn write_atomic(path: &std::path::Path, content: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, content).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheInfo {
    bytes: u64,
    files: usize,
}

fn is_cache_file(name: &str) -> bool {
    name.starts_with("measured") && name.ends_with(".json")
        || name.starts_with("advice-") && name.ends_with(".json")
}

fn dir_size(path: &std::path::Path) -> (u64, usize) {
    let mut bytes = 0;
    let mut files = 0;
    if let Ok(rd) = std::fs::read_dir(path) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                let (b, f) = dir_size(&p);
                bytes += b;
                files += f;
            } else if let Ok(m) = e.metadata() {
                bytes += m.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

/// Reports the disk usage of cached gcsim measurements and advice files.
#[tauri::command]
pub fn gcsim_cache_info(app: tauri::AppHandle) -> CmdResult<CacheInfo> {
    let dir = gcsim_dir(&app)?;
    let mut bytes = 0;
    let mut files = 0;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && name == "runs" {
                let (b, f) = dir_size(&p);
                bytes += b;
                files += f;
            } else if p.is_file() && is_cache_file(&name) {
                bytes += e.metadata().map(|m| m.len()).unwrap_or(0);
                files += 1;
            }
        }
    }
    Ok(CacheInfo { bytes, files })
}

/// Purges cached gcsim measurements, advice files, and temporary run folders
/// without touching the account, gcsim binary, rotations, or saved rankings.
#[tauri::command]
pub fn gcsim_cache_clear(app: tauri::AppHandle) -> CmdResult<CacheInfo> {
    let dir = gcsim_dir(&app)?;
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if p.is_dir() && name == "runs" {
                let _ = std::fs::remove_dir_all(&p);
            } else if p.is_file() && is_cache_file(&name) {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    gcsim_cache_info(app)
}

/// The last analysis, if any (flagged when the builds or rotations changed since).
#[tauri::command]
pub fn gcsim_analysis(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    potential: Option<bool>,
    max_levels: Option<bool>,
    owned_weapons_only: Option<bool>,
) -> CmdResult<Option<SavedAnalysis>> {
    let pot = potential.unwrap_or(false);
    let max_lv = pot && max_levels.unwrap_or(true);
    let path = analysis_file(&app, pot, max_lv, pot && owned_weapons_only.unwrap_or(false))?;
    let Ok(t) = std::fs::read_to_string(&path) else {
        return Ok(None);
    };
    let mut saved: SavedAnalysis = match serde_json::from_str(&t) {
        Ok(s) => s,
        Err(e) => {
            crate::log::error("analysis load", &format!("{}: {e}", path.display()));
            return Ok(None);
        }
    };
    let fetched = rotations(&app, &state)?.map(|c| c.fetched_at).unwrap_or(0);
    let tag = active_release(&app)?.tag;
    let cids = custom_ids(&app);
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    saved.current = guard
        .as_ref()
        .is_some_and(|a| fingerprint(a, fetched, &tag, &cids) == saved.fingerprint);
    // Analyses saved before a field existed (start_energy) get it from the configs.
    if let (Some(cache), Some(acc)) = (rotations(&app, &state)?, guard.as_ref()) {
        miga_gcsim::analysis::refresh_assumptions(
            &mut saved.analysis.ranked,
            &cache.entries,
            &owned_map(acc),
        );
    }
    Ok(Some(saved))
}

/// Replays every published composition the player can field with the player's
/// builds and ranks them by the player's DPS (progress sent as "gcsim-progress").
#[tauri::command]
pub async fn gcsim_analyze(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    potential: Option<bool>,
    max_levels: Option<bool>,
    owned_weapons_only: Option<bool>,
) -> CmdResult<SavedAnalysis> {
    use tauri::Emitter;
    let potential = potential.unwrap_or(false);
    let max_levels = potential && max_levels.unwrap_or(true);
    let owned_only = potential && owned_weapons_only.unwrap_or(false);
    let gcsim = gcsim(&app, &state)?;
    let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
    let acc = account(&state)?;
    // Prevent two analyses from running concurrently and emitting interleaved progress.
    if state
        .analyzing
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An analysis is already running".into());
    }
    struct Guard(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let _running_guard = Guard(state.analyzing.clone());
    let work = data_dir(&app)?.join("gcsim").join("runs");
    let out = analysis_file(&app, potential, max_levels, owned_only)?;
    let measured_out = measured_path(&app)?;
    let tag = active_release(&app)?.tag;
    let cids = custom_ids(&app);
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<SavedAnalysis> {
        let mut known = read_measured(&measured_out);
        // Potential mode evaluates hundreds of compositions: screen at 15 fights with
        // more parallel workers, then confirm the top teams at 1,000 fights.
        let screen_iters = if potential { 15 } else { RANK_ITERATIONS };
        let workers = if potential {
            std::thread::available_parallelism()
                .map(|n| (n.get() / 2).clamp(4, 8))
                .unwrap_or(4)
        } else {
            RANK_WORKERS
        };
        let opts = Options {
            iterations: screen_iters,
            workers,
            cancel: Some(&cancel),
            known: &known,
            confirm: CONFIRM_TOP,
            confirm_multi: CONFIRM_TOP_MULTI,
            confirm_iterations: PRECISE_ITERATIONS,
            potential,
            max_levels,
            owned_weapons_only: owned_only,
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
        known.extend(measured);
        write_atomic(
            &measured_out,
            &serde_json::to_string(&known).map_err(|e| e.to_string())?,
        )?;
        let saved = SavedAnalysis {
            fingerprint: fingerprint(&acc, cache.fetched_at, &tag, &cids),
            created: now(),
            iterations: RANK_ITERATIONS,
            analysis,
            current: true,
        };
        write_atomic(
            &out,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        Ok(saved)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Re-optimizes the top `top_n` single-target compositions in the saved ranking using
/// the full coupled build solver (`solve_team`), updates their DPS when improved, and
/// re-sorts the saved ranking (progress sent as "gcsim-progress").
#[tauri::command]
pub async fn gcsim_refine_top(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    potential: Option<bool>,
    max_levels: Option<bool>,
    top_n: Option<usize>,
) -> CmdResult<SavedAnalysis> {
    use tauri::Emitter;
    let potential = potential.unwrap_or(false);
    // In Potential the DPS shown is gcsim's measure of the published build, then of the
    // team "Optimiser" built: replacing it with another figure would mix the two.
    if potential {
        return Err("Refining the ranking is not available in Potential mode".into());
    }
    let max_levels = potential && max_levels.unwrap_or(true);
    let top_n = top_n.unwrap_or(5).clamp(1, 15);
    let gcsim = gcsim(&app, &state)?;
    let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
    let raw_acc = account(&state)?;
    let out_path = analysis_file(&app, potential, max_levels, false)?;
    let saved_text =
        std::fs::read_to_string(&out_path).map_err(|_| "No saved analysis to refine")?;
    let mut saved: SavedAnalysis = serde_json::from_str(&saved_text).map_err(|e| e.to_string())?;

    if state
        .analyzing
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("An analysis is already running".into());
    }
    struct Guard(std::sync::Arc<std::sync::atomic::AtomicBool>);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.store(false, Ordering::SeqCst);
        }
    }
    let _running_guard = Guard(state.analyzing.clone());

    let work = data_dir(&app)?.join("gcsim").join("runs").join("refine");
    let measured_out = measured_path(&app)?;
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let app2 = app.clone();

    tauri::async_runtime::spawn_blocking(move || -> CmdResult<SavedAnalysis> {
        let mut known = read_measured(&measured_out);
        let indices: Vec<usize> = saved
            .analysis
            .ranked
            .iter()
            .enumerate()
            .filter(|(_, r)| r.targets <= 1)
            .take(top_n)
            .map(|(i, _)| i)
            .collect();
        let total = indices.len().max(1);
        for (step, idx) in indices.into_iter().enumerate() {
            if cancel.load(Ordering::SeqCst) {
                return Err(CmdError::Cancelled);
            }
            let _ = app2.emit(
                "gcsim-progress",
                Progress {
                    done: step,
                    total,
                },
            );
            let entry_id = saved.analysis.ranked[idx].entry_id.clone();
            let Some(entry) = cache.entries.iter().find(|e| e.id == entry_id) else {
                continue;
            };
            let acc = raw_acc.clone();
            let opts = miga_gcsim::optimize::Options {
                iterations: RANK_ITERATIONS,
                confirm_iterations: PRECISE_ITERATIONS,
                workers: RANK_WORKERS,
                cancel: Some(&cancel),
                known: &known,
                weapon_lvl90: max_levels,
                only_character: None,
                min_er_floors: BTreeMap::new(),
            };
            let Some((advice, measured)) = miga_gcsim::optimize::solve_team(
                embedded(),
                &acc,
                entry,
                &gcsim,
                &work,
                &opts,
                &|_, _| {},
            ) else {
                return Err(CmdError::Cancelled);
            };
            known.extend(measured);
            if let Some(comb) = advice.combined
                && comb.dps > saved.analysis.ranked[idx].dps
            {
                saved.analysis.ranked[idx].dps = comb.dps;
                saved.analysis.ranked[idx].sd = comb.sd;
                saved.analysis.ranked[idx].iterations = comb.iterations;
            }
        }
        let _ = app2.emit(
            "gcsim-progress",
            Progress {
                done: total,
                total,
            },
        );
        saved.analysis.ranked.sort_by(|x, y| {
            x.targets
                .cmp(&y.targets)
                .then(y.dps.total_cmp(&x.dps))
        });
        write_atomic(
            &measured_out,
            &serde_json::to_string(&known).map_err(|e| e.to_string())?,
        )?;
        write_atomic(
            &out_path,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        Ok(saved)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_changes_when_custom_rotations_change() {
        let acc = miga_account::Account::default();
        let a = fingerprint(&acc, 1000, "v2.50.0", &[]);
        let b = fingerprint(&acc, 1000, "v2.50.0", &["custom-abc".into()]);
        let c = fingerprint(&acc, 1000, "v2.50.0", &["custom-abc".into(), "custom-def".into()]);
        assert_ne!(a, b);
        assert_ne!(b, c);
        assert_eq!(a, fingerprint(&acc, 1000, "v2.50.0", &[]));
    }
}
