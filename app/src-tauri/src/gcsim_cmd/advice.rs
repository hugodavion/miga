//! Advice tests on one ranked team (weapons, artifacts, progression), measured by
//! gcsim, with progress, cancellation and reuse of measurements.

use super::*;

/// Measurements of advice tests (weapons, artifacts), kept apart from the analysis
/// (which rewrites its own).
fn advice_measured_path(app: &tauri::AppHandle, kind: &str) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("gcsim")
        .join(format!("measured-{kind}-{}.json", active_release(app)?.tag)))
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
/// progress sent as "gcsim-advice-progress", stopped by [`super::analysis::gcsim_cancel`], every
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

/// Every 4-piece set each member of a ranked team can wear from owned pieces.
#[tauri::command]
pub async fn gcsim_sets(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
) -> CmdResult<miga_gcsim::optimize::SetAdvice> {
    advice(app, state, entry_id, "sets", miga_gcsim::optimize::sets).await
}
