//! One character's final stats, one rotation's exact configuration, and a precise
//! run of one rotation with the player's builds.

use super::*;
use std::sync::Mutex;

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

/// If `entry` was ER-rescued in the saved potential analysis, re-apply the exact same
/// ER Sands / ER weapon swap so Config gcsim, viewer, precise runs, and advice tabs
/// all match the ranking baseline.
pub(super) fn apply_saved_er_rescue(
    app: &tauri::AppHandle,
    mut acc: miga_account::Account,
    entry: &Entry,
    potential: bool,
    max_lv: bool,
) -> miga_account::Account {
    let owned = owned_map(&acc);
    let yours: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    if potential
        && let Ok(dir) = gcsim_dir(app)
        && let Ok(text) = std::fs::read_to_string(dir.join(if max_lv {
            "analysis-potential-max.json"
        } else {
            "analysis-potential.json"
        }))
        && let Ok(val) = serde_json::from_str::<serde_json::Value>(&text)
        && let Some(ranked) = val["analysis"]["ranked"].as_array()
        && let Some(hit) = ranked
            .iter()
            .find(|r| r["entryId"].as_str() == Some(entry.id.as_str()))
        && hit["erRescued"].as_bool() == Some(true)
    {
        let stalled: Vec<String> = hit["erRescueStalled"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let with_fav = hit["erRescueFav"].as_bool().unwrap_or(false);
        if !stalled.is_empty() {
            acc = miga_gcsim::analysis::apply_er_rescue(
                embedded(),
                &acc,
                &yours,
                &stalled,
                with_fav,
                max_lv,
            );
        }
    }
    acc
}

/// The published rotation `entry_id` with the player's builds, as a fixed fight of
/// its published length (90 s when unknown) and `iterations` fights: exactly what
/// gcsim is given.
fn entry_config(
    app: &tauri::AppHandle,
    state: &AppState,
    entry_id: &str,
    iterations: u32,
    potential: bool,
    max_levels: bool,
) -> CmdResult<(String, BTreeMap<String, String>)> {
    let cache = rotations(app, state)?.ok_or(CmdError::NoRotations)?;
    let entry = cache
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .ok_or("configuration not found")?;
    let raw_acc = account(state)?;
    let max_lv = potential && max_levels;
    let acc = miga_gcsim::analysis::prepare_entry_account(
        embedded(),
        &raw_acc,
        entry,
        potential,
        max_lv,
    );
    let acc = apply_saved_er_rescue(app, acc, entry, potential, max_lv);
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
    potential: Option<bool>,
    max_levels: Option<bool>,
) -> CmdResult<String> {
    Ok(entry_config(
        &app,
        &state,
        &entry_id,
        RANK_ITERATIONS,
        potential.unwrap_or(false),
        max_levels.unwrap_or(false),
    )?
    .0)
}

/// Runs a published configuration with the player's builds, 1,000 fights.
#[tauri::command]
pub async fn gcsim_simulate(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    potential: Option<bool>,
    max_levels: Option<bool>,
) -> CmdResult<SimView> {
    let gcsim = gcsim(&app, &state)?;
    let (cfg, owned) = entry_config(
        &app,
        &state,
        &entry_id,
        PRECISE_ITERATIONS,
        potential.unwrap_or(false),
        max_levels.unwrap_or(false),
    )?;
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

/// Opens one rotation's page on the KQM Sim Database (https://db.kqm.gg/db/<id>) in
/// the default browser. Nothing from the account is sent: only the public id.
#[tauri::command]
pub fn kqm_open(entry_id: String) -> CmdResult<()> {
    if entry_id.is_empty()
        || !entry_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err("bad rotation id".into());
    }
    std::process::Command::new("explorer")
        .arg(format!("{}/db/{entry_id}", miga_gcsim::kqm::DB_URL))
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string().into())
}

/// Opens teyvat.me in the system's default browser so the player can export their GOOD JSON.
#[tauri::command]
pub fn open_teyvat_me() -> CmdResult<()> {
    std::process::Command::new("explorer")
        .arg("https://teyvat.me")
        .spawn()
        .map(|_| ())
        .map_err(|e| e.to_string().into())
}

/// Generates the gcsim character block (level, talents, weapon, sets, stats) for one owned character.
fn character_config_block(acc: &miga_account::Account, key: &str) -> CmdResult<String> {
    let cfg = miga_gcsim::config(
        embedded(),
        acc,
        &[key.to_string()],
        "",
        &miga_gcsim::Settings::default(),
    )
    .map_err(|problems| CmdError::NotSimulable { problems })?;
    // Keep only the character lines (`<char> char ...`, `<char> add ...`).
    let prefix = format!("{} ", char_key(key));
    let lines: Vec<&str> = cfg.lines().filter(|l| l.starts_with(&prefix)).collect();
    Ok(lines.join("\n"))
}

#[tauri::command]
pub fn gcsim_character_config(state: tauri::State<AppState>, key: String) -> CmdResult<String> {
    let acc = account(&state)?;
    character_config_block(&acc, &key)
}

/// Returns the exact build simulated for `key` in potential mode for `entry_id`
/// (lvl 90 / talents >= 9, KQM-aware 4pc auto-equip, and any saved ER-rescue swap).
#[tauri::command]
pub fn gcsim_potential_build(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    entry_id: String,
    key: String,
    max_levels: Option<bool>,
) -> CmdResult<Option<crate::BuildView>> {
    let Some(cache) = rotations(&app, &state)? else {
        return Ok(None);
    };
    let Some(entry) = cache.entries.iter().find(|e| e.id == entry_id) else {
        return Ok(None);
    };
    let raw_acc = account(&state)?;
    let max_lv = max_levels.unwrap_or(true);
    let acc = miga_gcsim::analysis::prepare_entry_account(
        embedded(),
        &raw_acc,
        entry,
        true,
        max_lv,
    );
    let acc = apply_saved_er_rescue(&app, acc, entry, true, max_lv);
    let Some(ch) = acc.characters.iter().find(|c| c.key == key) else {
        return Ok(None);
    };
    Ok(Some(crate::build_view(&acc, ch)))
}

/// Longest gcsim waits for its viewer to read a result before it is stopped.
const VIEWER_WAIT: std::time::Duration = std::time::Duration::from_secs(600);

/// Shows a rotation played with the player's builds in gcsim's own viewer
/// (`gcsim -s`, see [`miga_gcsim::run::serve`]): gcsim runs the fights, opens
/// https://gcsim.app/local and serves the result from this PC. Returns once gcsim
/// is started; a previous viewer run is stopped first (same port).
#[tauri::command]
pub fn gcsim_view(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    entry_id: String,
    potential: Option<bool>,
    max_levels: Option<bool>,
) -> CmdResult<()> {
    let gcsim = gcsim(&app, &state)?;
    let (cfg, _) = entry_config(
        &app,
        &state,
        &entry_id,
        PRECISE_ITERATIONS,
        potential.unwrap_or(false),
        max_levels.unwrap_or(false),
    )?;
    let work = data_dir(&app)?.join("gcsim").join("runs").join("view");
    let mut slot = state.viewer.lock().map_err(|e| e.to_string())?;
    if let Some(mut old) = slot.take() {
        let _ = old.kill();
        let _ = old.wait();
    }
    let child = std::sync::Arc::new(Mutex::new(miga_gcsim::run::serve(&gcsim, &cfg, &work)?));
    *slot = Some(ViewerRun(child.clone()));
    // Never left running: stopped if the viewer has not read the result in time.
    std::thread::spawn(move || {
        std::thread::sleep(VIEWER_WAIT);
        if let Ok(mut c) = child.lock() {
            let _ = c.kill();
            let _ = c.wait();
        }
    });
    Ok(())
}

/// The gcsim process serving the viewer, shared with its stop timer.
pub struct ViewerRun(std::sync::Arc<Mutex<std::process::Child>>);

impl ViewerRun {
    pub(crate) fn kill(&mut self) -> std::io::Result<()> {
        self.0
            .lock()
            .map_err(|e| std::io::Error::other(e.to_string()))?
            .kill()
    }
    pub(crate) fn wait(&mut self) -> std::io::Result<std::process::ExitStatus> {
        self.0
            .lock()
            .map_err(|e| std::io::Error::other(e.to_string()))?
            .wait()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_config_block_outputs_only_character_lines() {
        let json = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../fixtures/synthetic/beginner.json"
        ))
        .unwrap();
        let acc = miga_account::import_good_str(&json).unwrap().account;
        let block = character_config_block(&acc, "Amber").unwrap();
        assert!(block.contains("amber char "), "missing char line: {block}");
        assert!(block.contains("amber add weapon="), "missing weapon line: {block}");
        assert!(!block.contains("options "), "unexpected options line: {block}");
        assert!(!block.contains("target "), "unexpected target line: {block}");
    }
}
