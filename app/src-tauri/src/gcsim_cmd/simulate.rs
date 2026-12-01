//! One character's final stats, one rotation's exact configuration, and a precise
//! run of one rotation with the player's builds.

use super::*;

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
