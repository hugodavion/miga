//! Advice tests on one ranked team (weapons, artifacts, progression), measured by
//! gcsim, with progress, cancellation and reuse of measurements.

use super::*;

/// Measurements of advice tests (weapons, artifacts), kept apart from the analysis
/// (which rewrites its own).
pub(super) fn advice_measured_path(app: &tauri::AppHandle, kind: &str) -> Result<PathBuf, String> {
    Ok(data_dir(app)?
        .join("gcsim")
        .join(format!("measured-{kind}-{}.json", active_release(app)?.tag)))
}

/// Results of one kind of advice test, by rotation, kept between sessions (one file
/// per gcsim release).
fn advice_saved_path(app: &tauri::AppHandle, kind: &str) -> Result<PathBuf, String> {
    Ok(gcsim_dir(app)?.join(format!("advice-{kind}-{}.json", active_release(app)?.tag)))
}

/// An advice test's result as it was measured, with what it depends on.
#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SavedAdvice {
    /// Unix seconds.
    pub created: u64,
    /// Builds, rotation and gcsim release it was measured with (see
    /// [`super::analysis::RotationScope`]).
    pub fingerprint: String,
    pub result: serde_json::Value,
}

fn read_saved(p: &std::path::Path) -> BTreeMap<String, SavedAdvice> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Normalizes optional per-character manual ER floors (`GOOD key -> %`): keeps
/// only finite entries strictly above 100%, rounded to integer percent points for
/// deterministic cache keys and solver behavior.
fn normalize_er_floors(raw: Option<BTreeMap<String, f64>>) -> BTreeMap<String, f64> {
    let Some(map) = raw else {
        return BTreeMap::new();
    };
    map.into_iter()
        .filter_map(|(k, v)| {
            if !k.is_empty() && v.is_finite() && v > 100.0 {
                Some((k, v.clamp(100.0, 400.0).round()))
            } else {
                None
            }
        })
        .collect()
}

fn advice_cache_key(
    entry_id: &str,
    potential: bool,
    max_levels: bool,
    weapon_lvl90: bool,
    only_character: Option<&str>,
    er_floors: &BTreeMap<String, f64>,
) -> String {
    let base = match (potential, potential && max_levels, weapon_lvl90) {
        (false, _, false) => entry_id.to_string(),
        (false, _, true) => format!("{entry_id}@w90"),
        (true, false, false) => format!("{entry_id}@pot"),
        (true, false, true) => format!("{entry_id}@pot-w90"),
        (true, true, _) => format!("{entry_id}@pot90"),
    };
    let with_only = match only_character {
        Some(c) if !c.is_empty() => format!("{base}#only={c}"),
        _ => base,
    };
    if er_floors.is_empty() {
        with_only
    } else {
        let er_str: String = er_floors
            .iter()
            .map(|(k, v)| format!("{k}:{}", *v as u32))
            .collect::<Vec<_>>()
            .join(",");
        format!("{with_only}#er={er_str}")
    }
}

/// The key a rotation's saved test results are kept under: in Potential mode it
/// carries when the team's optimised build was computed, so a new optimisation never
/// shows the previous build's results. `None` in Potential mode when the team has no
/// optimised build (nothing to show, nothing was measured).
fn saved_entry_key(
    app: &tauri::AppHandle,
    state: &AppState,
    raw: &miga_account::Account,
    entry_id: &str,
    potential: bool,
) -> Option<String> {
    if !potential {
        return Some(entry_id.to_string());
    }
    super::potential::build_stamp(app, state, raw, entry_id).map(|t| format!("{entry_id}@t{t}"))
}

/// The last result of an advice test on a rotation, when it was measured with the
/// account's current builds, this rotation as it is now and the gcsim release in use.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn gcsim_saved_advice(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    kind: String,
    entry_id: String,
    potential: Option<bool>,
    weapon_lvl90: Option<bool>,
    only_character: Option<String>,
    er_floors: Option<BTreeMap<String, f64>>,
) -> CmdResult<Option<SavedAdvice>> {
    if !matches!(
        kind.as_str(),
        "weapons" | "artifacts" | "sets" | "farm" | "progression" | "solver"
    ) {
        return Err("unknown advice".into());
    }
    let Some(cache) = rotations(&app, &state)? else {
        return Ok(None);
    };
    let Ok(acc) = account(&state) else {
        return Ok(None);
    };
    let tag = active_release(&app)?.tag;
    let cids = super::analysis::custom_ids(&app);
    let Some(entry) = cache.entries.iter().find(|e| e.id == entry_id) else {
        return Ok(None);
    };
    let now = super::analysis::RotationScope::new(&acc, &tag).fingerprint(entry);
    // Results saved before fingerprints were kept per rotation.
    let before = super::analysis::fingerprint(&acc, cache.fetched_at, &tag, &cids);
    let pot = potential.unwrap_or(false);
    let max_lv = pot; // Potential always raises levels (level 90, talents 9)
    let w90 = weapon_lvl90.unwrap_or(max_lv);
    let floors = normalize_er_floors(er_floors);
    let Some(entry_key) = saved_entry_key(&app, &state, &acc, &entry_id, pot) else {
        return Ok(None);
    };
    let cache_key = advice_cache_key(
        &entry_key,
        pot,
        max_lv,
        w90,
        only_character.as_deref(),
        &floors,
    );
    Ok(read_saved(&advice_saved_path(&app, &kind)?)
        .remove(&cache_key)
        .filter(|s| s.fingerprint == now || s.fingerprint == before))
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
#[allow(clippy::too_many_arguments)]
async fn advice<T: Send + Serialize + 'static>(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    kind: &'static str,
    potential: bool,
    weapon_lvl90: bool,
    only_character: Option<String>,
    min_er_floors: BTreeMap<String, f64>,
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
    let raw_acc = account(&state)?;
    let max_lv = potential; // Potential always raises levels (level 90, talents 9)
    // Potential: the team as "Optimiser" left it (an error before that, no gear is invented).
    let acc = if potential {
        super::potential::potential_account(&app, &state, &raw_acc, &entry)?
    } else {
        raw_acc.clone()
    };
    let entry_key = saved_entry_key(&app, &state, &raw_acc, &entry.id, potential)
        .ok_or(CmdError::NotOptimized)?;
    let work = data_dir(&app)?.join("gcsim").join("runs").join(kind);
    let (analysis_measured, saved_path) = (measured_path(&app)?, advice_measured_path(&app, kind)?);
    let results_path = advice_saved_path(&app, kind)?;
    let fingerprint = super::analysis::RotationScope::new(&raw_acc, &active_release(&app)?.tag)
        .fingerprint(&entry);
    let cache_key = advice_cache_key(
        &entry_key,
        potential,
        max_lv,
        weapon_lvl90,
        only_character.as_deref(),
        &min_er_floors,
    );
    let cancel = state.cancels.begin("advice");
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
            weapon_lvl90,
            only_character,
            min_er_floors,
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
        super::analysis::write_atomic(
            &saved_path,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        let mut results = read_saved(&results_path);
        results.insert(
            cache_key,
            SavedAdvice {
                created: now(),
                fingerprint,
                result: serde_json::to_value(&out).map_err(|e| e.to_string())?,
            },
        );
        super::analysis::write_atomic(
            &results_path,
            &serde_json::to_string(&results).map_err(|e| e.to_string())?,
        )?;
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
    potential: Option<bool>,
    only_character: Option<String>,
) -> CmdResult<Vec<miga_gcsim::optimize::MemberWeapons>> {
    let pot = potential.unwrap_or(false);
    advice(
        app,
        state,
        entry_id,
        "weapons",
        pot,
        false,
        only_character,
        BTreeMap::new(),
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
    potential: Option<bool>,
    only_character: Option<String>,
) -> CmdResult<Vec<miga_gcsim::optimize::StepGain>> {
    let pot = potential.unwrap_or(false);
    advice(
        app,
        state,
        entry_id,
        "progression",
        pot,
        false,
        only_character,
        BTreeMap::new(),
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
    potential: Option<bool>,
    only_character: Option<String>,
) -> CmdResult<miga_gcsim::optimize::ArtifactAdvice> {
    let pot = potential.unwrap_or(false);
    advice(
        app,
        state,
        entry_id,
        "artifacts",
        pot,
        false,
        only_character,
        BTreeMap::new(),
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
    potential: Option<bool>,
    only_character: Option<String>,
) -> CmdResult<miga_gcsim::optimize::SetAdvice> {
    let pot = potential.unwrap_or(false);
    advice(
        app,
        state,
        entry_id,
        "sets",
        pot,
        false,
        only_character,
        BTreeMap::new(),
        miga_gcsim::optimize::sets,
    )
    .await
}

/// Hypothetical 4-piece set farming guide (tests every released 4pc bonus at equal stats).
#[tauri::command]
pub async fn gcsim_farm_sets(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    potential: Option<bool>,
    only_character: Option<String>,
) -> CmdResult<miga_gcsim::optimize::FarmAdvice> {
    let pot = potential.unwrap_or(false);
    advice(
        app,
        state,
        entry_id,
        "farm",
        pot,
        false,
        only_character,
        BTreeMap::new(),
        miga_gcsim::optimize::farm_sets,
    )
    .await
}

/// Coupled global build solver (weapon × set × 5★ artifacts under the rotation's ER threshold).
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn gcsim_solve(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    potential: Option<bool>,
    weapon_lvl90: Option<bool>,
    only_character: Option<String>,
    er_floors: Option<BTreeMap<String, f64>>,
) -> CmdResult<miga_gcsim::optimize::SolverAdvice> {
    let pot = potential.unwrap_or(false);
    let max_lv = pot; // Potential always raises levels (level 90, talents 9)
    let w90 = weapon_lvl90.unwrap_or(max_lv);
    let floors = normalize_er_floors(er_floors);
    advice(
        app,
        state,
        entry_id,
        "solver",
        pot,
        w90,
        only_character,
        floors,
        miga_gcsim::optimize::solve_team,
    )
    .await
}

/// Joint conflict-free build solver for a pair of Spiral Abyss teams (8 characters,
/// zero shared weapons or artifacts across both halves).
#[tauri::command]
pub async fn gcsim_solve_pair(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_a: String,
    entry_b: String,
    potential: Option<bool>,
) -> CmdResult<miga_gcsim::optimize::AbyssPairAdvice> {
    use tauri::Emitter;
    let pot = potential.unwrap_or(false);
    let max_lv = pot; // Potential always raises levels (level 90, talents 9)
    let gcsim = gcsim(&app, &state)?;
    let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
    let a = cache
        .entries
        .iter()
        .find(|e| e.id == entry_a)
        .cloned()
        .ok_or("configuration not found")?;
    let b = cache
        .entries
        .iter()
        .find(|e| e.id == entry_b)
        .cloned()
        .ok_or("configuration not found")?;
    let raw_acc = account(&state)?;
    // Potential: both teams raised to level 90, each member rebuilt from the published
    // build (the pair is never read from what the export wears).
    let acc = if pot {
        let owned = owned_map(&raw_acc);
        let team: Vec<String> = a
            .team
            .iter()
            .chain(b.team.iter())
            .filter_map(|k| owned.get(k).cloned())
            .collect();
        miga_gcsim::analysis::with_max_levels(&raw_acc, &team)
    } else {
        raw_acc
    };
    let work = data_dir(&app)?.join("gcsim").join("runs").join("pair");
    let (analysis_measured, saved_path) =
        (measured_path(&app)?, advice_measured_path(&app, "solver")?);
    let cancel = state.cancels.begin("advice");
    let app2 = app.clone();
    let pair_key = format!("{entry_a}+{entry_b}");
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
            weapon_lvl90: max_lv,
            only_character: None,
            min_er_floors: BTreeMap::new(),
        };
        let (out, measured) = miga_gcsim::optimize::solve_abyss_pair(
            embedded(),
            &acc,
            &a,
            &b,
            pot,
            &gcsim,
            &work,
            &opts,
            &|done, total| {
                let _ = app2.emit(
                    "gcsim-advice-progress",
                    AdviceProgress {
                        kind: "pair",
                        entry_id: pair_key.clone(),
                        done,
                        total,
                    },
                );
            },
        )
        .ok_or(CmdError::Cancelled)?;
        saved.extend(measured);
        super::analysis::write_atomic(
            &saved_path,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        Ok(out)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn er_floor_normalization_and_cache_keys_are_deterministic() {
        let raw = BTreeMap::from([
            ("Furina".to_string(), 180.4),
            ("Xiangling".to_string(), 210.0),
            ("TooLow".to_string(), 100.0),
            ("Invalid".to_string(), f64::NAN),
            ("Huge".to_string(), 999.0),
        ]);
        let norm = normalize_er_floors(Some(raw));
        assert_eq!(norm.get("Furina"), Some(&180.0));
        assert_eq!(norm.get("Xiangling"), Some(&210.0));
        assert_eq!(norm.get("Huge"), Some(&400.0));
        assert!(!norm.contains_key("TooLow"));
        assert!(!norm.contains_key("Invalid"));

        let k_none = advice_cache_key("abc", false, false, false, None, &BTreeMap::new());
        let k_er = advice_cache_key("abc", false, false, false, None, &norm);
        assert_eq!(k_none, "abc");
        assert_eq!(k_er, "abc#er=Furina:180,Huge:400,Xiangling:210");
    }
}
