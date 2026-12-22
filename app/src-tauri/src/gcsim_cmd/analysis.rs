//! The ranking of every published rotation the player can field, its saved copy
//! and its cancellation.

use super::*;

/// Stops the running calculation of `kind` ("analysis", "advice", "potential" or
/// "rotation"; every one without a kind): its gcsim processes are killed and what was
/// saved before is kept.
#[tauri::command]
pub fn gcsim_cancel(state: tauri::State<AppState>, kind: Option<String>) {
    state.cancels.cancel(kind.as_deref());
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
    format!("{:016x}-{fetched_at}-{tag}-{ANALYSIS_FORMAT}", hash(&text))
}

/// FNV-1a: stable from one version of the app to the next.
fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h: u64, b| {
        (h ^ b as u64).wrapping_mul(0x0100_0000_01b3)
    })
}

/// What the results kept for one rotation (optimised build, advice tests) depend on:
/// the export's builds, that rotation as gcsim plays it, and the gcsim release. The
/// date the rotations were fetched is left out on purpose: fetching them again must
/// not throw away hours of measurements on rotations that did not change.
pub(super) struct RotationScope {
    builds: u64,
    tag: String,
}

impl RotationScope {
    /// The export is read once here, then every rotation is cheap to check.
    pub(super) fn new(acc: &miga_account::Account, tag: &str) -> Self {
        let text = serde_json::to_string(&(&acc.characters, &acc.weapons, &acc.artifacts))
            .unwrap_or_default();
        Self {
            builds: hash(&text),
            tag: tag.to_string(),
        }
    }

    pub(super) fn fingerprint(&self, entry: &Entry) -> String {
        let rotation = hash(&entry.simulated_text());
        format!("{:016x}-r{rotation:016x}-{}-{ANALYSIS_FORMAT}", self.builds, self.tag)
    }
}

/// What a saved ranking was computed from. Potential rankings also carry the rule
/// they follow ("best of the current gear and the published build"), so one saved
/// before it is shown as out of date.
fn ranking_fingerprint(
    potential: bool,
    acc: &miga_account::Account,
    fetched_at: u64,
    tag: &str,
    custom_ids: &[String],
) -> String {
    let fp = fingerprint(acc, fetched_at, tag, custom_ids);
    if potential { format!("{fp}-own") } else { fp }
}

/// The gcsim release in a [`ranking_fingerprint`] (`hash-fetched-TAG-format[-own]`), so
/// a ranking measured before gcsim changed never shows the release in use now.
fn measured_with(ranking_fingerprint: &str) -> Option<String> {
    let fp = ranking_fingerprint
        .strip_suffix("-own")
        .unwrap_or(ranking_fingerprint);
    let (head, _format) = fp.rsplit_once('-')?;
    head.splitn(3, '-').nth(2).map(str::to_string)
}

/// Lifts a Potential ranking with the saved Current ranking of the same export, rotations
/// and gcsim (see [`miga_gcsim::analysis::overlay_current`]). `current_text` is the Current
/// ranking file; anything computed from something else is ignored.
fn lift_with_current(potential: &mut SavedAnalysis, current_text: &str, current_fingerprint: &str) {
    if let Ok(current) = serde_json::from_str::<SavedAnalysis>(current_text)
        && current.fingerprint == current_fingerprint
    {
        miga_gcsim::analysis::overlay_current(&mut potential.analysis, &current.analysis);
    }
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
    /// The gcsim release that measured it (read from the fingerprint when sent).
    #[serde(default)]
    gcsim_tag: Option<String>,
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
    owned_weapons_only: bool,
) -> Result<PathBuf, String> {
    // The "my weapons only" box changes which variants are kept: its own file, so
    // switching it never shows the other ranking.
    if potential && owned_weapons_only {
        Ok(gcsim_dir(app)?.join("analysis-potential-owned.json"))
    } else if potential {
        // Potential always simulates at level 90; the name is kept so analyses saved
        // before the "max levels" switch was removed stay readable.
        Ok(gcsim_dir(app)?.join("analysis-potential-max.json"))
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

/// The owned characters no rotation can field, and when the rotations were read.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Absences {
    fetched_at: u64,
    characters: std::collections::BTreeMap<String, miga_gcsim::analysis::Absence>,
}

/// Why owned characters are in no ranking; nothing before the rotations are read.
#[tauri::command]
pub fn gcsim_absences(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
) -> CmdResult<Option<Absences>> {
    let Some(cache) = rotations(&app, &state)? else {
        return Ok(None);
    };
    let Ok(acc) = account(&state) else {
        return Ok(None);
    };
    Ok(Some(Absences {
        fetched_at: cache.fetched_at,
        characters: miga_gcsim::analysis::absences(embedded(), &acc, &cache.entries),
    }))
}

/// The last analysis, if any (flagged when the builds or rotations changed since).
#[tauri::command]
pub fn gcsim_analysis(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    potential: Option<bool>,
    owned_weapons_only: Option<bool>,
) -> CmdResult<Option<SavedAnalysis>> {
    let pot = potential.unwrap_or(false);
    let path = analysis_file(&app, pot, pot && owned_weapons_only.unwrap_or(false))?;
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
    saved.gcsim_tag = measured_with(&saved.fingerprint);
    let fetched = rotations(&app, &state)?.map(|c| c.fetched_at).unwrap_or(0);
    let tag = active_release(&app)?.tag;
    let cids = custom_ids(&app);
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    saved.current = guard
        .as_ref()
        .is_some_and(|a| ranking_fingerprint(pot, a, fetched, &tag, &cids) == saved.fingerprint);
    if pot
        && let Some(a) = guard.as_ref()
        && let Ok(text) = std::fs::read_to_string(analysis_path(&app)?)
    {
        lift_with_current(&mut saved, &text, &fingerprint(a, fetched, &tag, &cids));
    }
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
    owned_weapons_only: Option<bool>,
) -> CmdResult<SavedAnalysis> {
    use tauri::Emitter;
    let potential = potential.unwrap_or(false);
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
    let out = analysis_file(&app, potential, owned_only)?;
    let measured_out = measured_path(&app)?;
    let current_out = analysis_path(&app)?;
    let tag = active_release(&app)?.tag;
    let cids = custom_ids(&app);
    let cancel = state.cancels.begin("analysis");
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
            own_iterations: RANK_ITERATIONS,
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
        let mut saved = SavedAnalysis {
            fingerprint: ranking_fingerprint(potential, &acc, cache.fetched_at, &tag, &cids),
            created: now(),
            iterations: RANK_ITERATIONS,
            analysis,
            current: true,
            gcsim_tag: Some(tag.to_string()),
        };
        write_atomic(
            &out,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        if potential && let Ok(text) = std::fs::read_to_string(&current_out) {
            let fp = fingerprint(&acc, cache.fetched_at, &tag, &cids);
            lift_with_current(&mut saved, &text, &fp);
        }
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

    #[test]
    fn a_rotation_result_depends_on_what_gcsim_plays_and_nothing_else() {
        let acc = miga_account::Account::default();
        let entry = miga_gcsim::kqm::parse_custom_entry(
            "id".into(),
            "before".into(),
            "bennett char lvl=90/90 cons=0 talent=9,9,9;\nactive bennett;\nbennett attack;\n",
        )
        .unwrap();
        let of = |e: &Entry| RotationScope::new(&acc, "v2.52.1").fingerprint(e);
        let base = of(&entry);
        // What the database rewrites without changing the fight.
        let mut same = entry.clone();
        same.description = "after".into();
        same.published_dps += 10.0;
        same.sim_duration = 90.004;
        assert_eq!(of(&same), base);
        // What changes the fight, the player's gear or the simulator.
        let mut other = entry.clone();
        other.config = other.config.replace("bennett attack", "bennett skill");
        assert_ne!(of(&other), base);
        let mut longer = entry.clone();
        longer.sim_duration = 120.0;
        assert_ne!(of(&longer), base);
        assert_ne!(RotationScope::new(&acc, "v2.53.0").fingerprint(&entry), base);
        let mut richer = acc.clone();
        richer.weapons.push(miga_account::model::Weapon {
            key: "AquilaFavonia".into(),
            level: 90,
            ascension: 6,
            refinement: 1,
            lock: false,
            equipped_by: None,
        });
        assert_ne!(RotationScope::new(&richer, "v2.52.1").fingerprint(&entry), base);
    }

    #[test]
    fn a_ranking_says_which_gcsim_measured_it() {
        let acc = miga_account::Account::default();
        for tag in ["v2.50.0", "v3.0.0-rc.1"] {
            for potential in [false, true] {
                let fp = ranking_fingerprint(potential, &acc, 1000, tag, &[]);
                assert_eq!(measured_with(&fp).as_deref(), Some(tag), "{fp}");
            }
        }
        assert_eq!(measured_with("unreadable"), None);
    }

    #[test]
    fn a_potential_ranking_saved_before_the_best_of_rule_is_out_of_date() {
        let acc = miga_account::Account::default();
        let old = fingerprint(&acc, 1000, "v2.50.0", &[]);
        assert_ne!(ranking_fingerprint(true, &acc, 1000, "v2.50.0", &[]), old);
        assert_eq!(ranking_fingerprint(false, &acc, 1000, "v2.50.0", &[]), old);
    }
}
