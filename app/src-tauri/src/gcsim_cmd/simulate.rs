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

/// A one-second fight takes well under a second: the roster asks for every character
/// in turn, so a stuck run must not hold the others back for the usual two minutes.
const STATS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

#[tauri::command]
pub async fn gcsim_character_stats(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    key: String,
) -> CmdResult<CharacterStats> {
    let gcsim = gcsim(&app, &state)?;
    let tag = active_release(&app)?.tag;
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
        let r = miga_gcsim::run::run_with_timeout(&gcsim, &cfg, &work, STATS_TIMEOUT)?
            .from_release(&tag);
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
    potential: bool,
) -> CmdResult<(String, BTreeMap<String, String>)> {
    let cache = rotations(app, state)?.ok_or(CmdError::NoRotations)?;
    let entry = cache
        .entries
        .iter()
        .find(|e| e.id == entry_id)
        .ok_or("configuration not found")?;
    let raw_acc = account(state)?;
    // Potential: the team as "Optimiser" left it (an error before that).
    let acc = if potential {
        super::potential::potential_account(app, state, &raw_acc, entry)?
    } else {
        raw_acc
    };
    let owned = owned_map(&acc);
    let yours: Vec<String> = entry
        .team
        .iter()
        .filter_map(|k| owned.get(k).cloned())
        .collect();
    let cfg = with_account_builds(embedded(), &acc, entry, &yours)
        .map_err(|problems| CmdError::NotSimulable { problems })?;
    let secs = entry.fight_seconds();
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
) -> CmdResult<String> {
    Ok(entry_config(
        &app,
        &state,
        &entry_id,
        RANK_ITERATIONS,
        potential.unwrap_or(false),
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
) -> CmdResult<SimView> {
    let gcsim = gcsim(&app, &state)?;
    let tag = active_release(&app)?.tag;
    let (cfg, owned) = entry_config(
        &app,
        &state,
        &entry_id,
        PRECISE_ITERATIONS,
        potential.unwrap_or(false),
    )?;
    // One folder per rotation: two precise runs never share a result file.
    let work = data_dir(&app)?.join("gcsim").join("runs").join(format!(
        "sim-{}",
        entry_id.replace(|c: char| !c.is_ascii_alphanumeric(), "_")
    ));
    tauri::async_runtime::spawn_blocking(move || {
        let result = miga_gcsim::run::run(&gcsim, &cfg, &work)?
            .keyed_by(&owned)
            .from_release(&tag);
        Ok(SimView { result })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One fight gcsim played with a rotation (`-sample`), for the Rotation tab. The
/// configuration is the one shown in "Config gcsim" (the player's builds, or the
/// optimised team in Potential mode) or, with `author`, the published one as is.
/// `run == false` only returns what was kept for this exact configuration; `run`
/// plays one fight (a second or so) and keeps the extract.
#[tauri::command]
pub async fn gcsim_rotation_sample(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_id: String,
    potential: Option<bool>,
    author: Option<bool>,
    run: bool,
) -> CmdResult<Option<miga_gcsim::sample::RotationSample>> {
    use miga_gcsim::sample::RotationSample;
    let (cfg, by_key) = if author.unwrap_or(false) {
        let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
        let entry = cache
            .entries
            .iter()
            .find(|e| e.id == entry_id)
            .ok_or("configuration not found")?;
        // Names are mapped to GOOD keys when an export is loaded; else kept as gcsim's.
        let keys = account(&state).map(|a| owned_map(&a)).unwrap_or_default();
        (entry.config.clone(), keys)
    } else {
        entry_config(&app, &state, &entry_id, RANK_ITERATIONS, potential.unwrap_or(false))?
    };
    let cfg = miga_gcsim::with_iterations(&cfg, 1);
    let key = miga_gcsim::analysis::config_key(&cfg);
    let tag = active_release(&app)?.tag.to_string();
    let store = data_dir(&app)?
        .join("gcsim")
        .join(format!("rotation-samples-{tag}.json"));
    let read_store = move |p: &std::path::Path| -> BTreeMap<String, RotationSample> {
        std::fs::read_to_string(p)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    };
    if let Some(kept) = read_store(&store).get(&key) {
        return Ok(Some(kept.clone()));
    }
    if !run {
        return Ok(None);
    }
    // Only a new fight needs the binary: a kept one is read without it.
    let gcsim = gcsim(&app, &state)?;
    // One folder per configuration: two runs at once (another team picked meanwhile)
    // must not overwrite each other's config.txt or sample.json. Removed after use.
    let work = data_dir(&app)?.join("gcsim").join("runs").join(format!("sample-{key}"));
    let cancel = state.cancels.begin("rotation");
    tauri::async_runtime::spawn_blocking(move || {
        let json = miga_gcsim::run::run_sample(
            &gcsim,
            &cfg,
            &work,
            std::time::Duration::from_secs(60),
            Some(&cancel),
        );
        // Also on failure: a timed-out run leaves a partial sample.json of several MB.
        let _ = std::fs::remove_dir_all(&work);
        let sample = miga_gcsim::sample::read_sample(&json?, &tag, &by_key)
            .map_err(|message| CmdError::Other { message })?;
        // Read-modify-write under a lock, written to a temporary file then renamed:
        // concurrent runs keep both entries, and a crash never leaves a cut file.
        static STORE_LOCK: Mutex<()> = Mutex::new(());
        let _guard = STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut all = read_store(&store);
        all.insert(key, sample.clone());
        if let Ok(t) = serde_json::to_string(&all) {
            let tmp = store.with_extension("json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, &store);
            }
        }
        Ok(Some(sample))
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
    crate::open_external(format!("{}/db/{entry_id}", miga_gcsim::kqm::DB_URL))
        .map_err(CmdError::from)
}

/// Opens teyvat.me in the system's default browser so the player can export their GOOD JSON.
#[tauri::command]
pub fn open_teyvat_me() -> CmdResult<()> {
    crate::open_external("https://teyvat.me").map_err(CmdError::from)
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

/// Returns the build the optimiser kept for `key` in `entry_id` (level 90, talents
/// 9 or more), or `None` when the team was not optimised.
#[tauri::command]
pub fn gcsim_potential_build(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    entry_id: String,
    key: String,
) -> CmdResult<Option<crate::BuildView>> {
    let Some(cache) = rotations(&app, &state)? else {
        return Ok(None);
    };
    let Some(entry) = cache.entries.iter().find(|e| e.id == entry_id) else {
        return Ok(None);
    };
    let raw_acc = account(&state)?;
    let acc = match super::potential::potential_account(&app, &state, &raw_acc, entry) {
        Ok(a) => a,
        Err(CmdError::NotOptimized | CmdError::NotOptimizable { .. }) => return Ok(None),
        Err(e) => return Err(e),
    };
    let Some(ch) = acc.characters.iter().find(|c| c.key == key) else {
        return Ok(None);
    };
    Ok(Some(crate::build_view(embedded(), &acc, ch)))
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
) -> CmdResult<()> {
    let gcsim = gcsim(&app, &state)?;
    let (cfg, _) = entry_config(
        &app,
        &state,
        &entry_id,
        PRECISE_ITERATIONS,
        potential.unwrap_or(false),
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
