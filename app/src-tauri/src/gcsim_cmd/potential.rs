//! Potential mode in the app: the optimised build kept for each team, stored in
//! `gcsim/potential-builds.json` and dropped when the export, the rotations or the
//! gcsim release change.

use super::*;
use miga_gcsim::potential::{MemberGear, PotentialBuild, build_from, member_gear};

/// The file: the builds kept, with what they were computed from.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    fingerprint: String,
    builds: BTreeMap<String, PotentialBuild>,
}

fn builds_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(gcsim_dir(app)?.join("potential-builds.json"))
}

fn stored_text(fingerprint: &str, builds: &BTreeMap<String, PotentialBuild>) -> String {
    serde_json::to_string(&Stored {
        fingerprint: fingerprint.to_string(),
        builds: builds.clone(),
    })
    .unwrap_or_default()
}

/// The builds in `text` when they were computed from `fingerprint`; none otherwise
/// (a new export, new rotations or another gcsim release make them stale, and their
/// weapon and piece indexes would point at other gear).
fn stored_builds(text: &str, fingerprint: &str) -> BTreeMap<String, PotentialBuild> {
    serde_json::from_str::<Stored>(text)
        .ok()
        .filter(|s| s.fingerprint == fingerprint)
        .map(|s| s.builds)
        .unwrap_or_default()
}

/// The export as the tools see `entry_id` after "Optimiser"; an error when the team
/// was not optimised yet, or cannot be optimised from what the player owns.
fn account_for(
    raw: &miga_account::Account,
    builds: &BTreeMap<String, PotentialBuild>,
    entry_id: &str,
) -> CmdResult<miga_account::Account> {
    let b = builds.get(entry_id).ok_or(CmdError::NotOptimized)?;
    if let Some(reason) = &b.not_optimizable {
        return Err(CmdError::NotOptimizable {
            reason: reason.clone(),
        });
    }
    Ok(miga_gcsim::potential::potential_account(raw, b))
}

/// What the kept builds depend on, for this export.
fn current_fingerprint(
    app: &tauri::AppHandle,
    state: &AppState,
    raw: &miga_account::Account,
) -> CmdResult<String> {
    let cache = rotations(app, state)?.ok_or(CmdError::NoRotations)?;
    Ok(super::analysis::fingerprint(
        raw,
        cache.fetched_at,
        &active_release(app)?.tag,
        &super::analysis::custom_ids(app),
    ))
}

/// The builds kept for this export (empty when none, or stale).
pub(super) fn read_builds(
    app: &tauri::AppHandle,
    state: &AppState,
    raw: &miga_account::Account,
) -> CmdResult<BTreeMap<String, PotentialBuild>> {
    let fp = current_fingerprint(app, state, raw)?;
    Ok(std::fs::read_to_string(builds_path(app)?)
        .map(|t| stored_builds(&t, &fp))
        .unwrap_or_default())
}

/// The export as the tools see `entry`'s team in Potential mode: wearing the build
/// kept by "Optimiser". `NotOptimized` when there is none: no gear is invented.
pub(super) fn potential_account(
    app: &tauri::AppHandle,
    state: &AppState,
    raw: &miga_account::Account,
    entry: &Entry,
) -> CmdResult<miga_account::Account> {
    account_for(raw, &read_builds(app, state, raw)?, &entry.id)
}

/// When the build of `entry_id` was computed: part of the key of the tests saved for
/// it, so a new optimisation never shows the old team's results.
pub(super) fn build_stamp(
    app: &tauri::AppHandle,
    state: &AppState,
    raw: &miga_account::Account,
    entry_id: &str,
) -> Option<u64> {
    read_builds(app, state, raw)
        .ok()?
        .get(entry_id)
        .map(|b| b.created)
}

/// Stores one finished team at once, so a stopped run keeps what it did.
fn store_build(
    app: &tauri::AppHandle,
    fingerprint: &str,
    build: &PotentialBuild,
) -> Result<(), String> {
    let path = builds_path(app)?;
    let mut builds = std::fs::read_to_string(&path)
        .map(|t| stored_builds(&t, fingerprint))
        .unwrap_or_default();
    builds.insert(build.entry_id.clone(), build.clone());
    super::analysis::write_atomic(&path, &stored_text(fingerprint, &builds))
}

/// A kept build as the page shows it: the build, plus each member's weapon and set
/// bonuses read from the export (computed when sent, never stored).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PotentialBuildView {
    #[serde(flatten)]
    pub build: PotentialBuild,
    /// Members whose gear could not be read from the export are left out.
    pub gear: Vec<MemberGear>,
}

fn with_gear(acc: &miga_account::Account, build: PotentialBuild) -> PotentialBuildView {
    let gear = build
        .members
        .iter()
        .filter_map(|m| member_gear(embedded(), acc, m))
        .collect();
    PotentialBuildView { build, gear }
}

/// The builds kept for the current export, by rotation id, with their gear named.
#[tauri::command]
pub fn gcsim_potential_builds(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
) -> CmdResult<BTreeMap<String, PotentialBuildView>> {
    let Ok(raw) = account(&state) else {
        return Ok(BTreeMap::new());
    };
    Ok(read_builds(&app, &state, &raw)?
        .into_iter()
        .map(|(id, b)| (id, with_gear(&raw, b)))
        .collect())
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct OptimizeProgress {
    entry_id: String,
    done: usize,
    total: usize,
    /// Seconds since this team started.
    seconds: f64,
}

/// Optimises teams from their published build, one after the other, and keeps each
/// build as soon as it is done (progress sent as "gcsim-optimize-progress", stopped
/// by [`super::analysis::gcsim_cancel`]).
#[tauri::command]
pub async fn gcsim_optimize(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    entry_ids: Vec<String>,
) -> CmdResult<Vec<PotentialBuild>> {
    let gcsim = gcsim(&app, &state)?;
    let cache = rotations(&app, &state)?.ok_or(CmdError::NoRotations)?;
    let raw_acc = account(&state)?;
    let entries: Vec<Entry> = entry_ids
        .iter()
        .map(|id| {
            cache
                .entries
                .iter()
                .find(|e| &e.id == id)
                .cloned()
                .ok_or(CmdError::from("configuration not found"))
        })
        .collect::<Result<_, _>>()?;
    let fingerprint = current_fingerprint(&app, &state, &raw_acc)?;
    // Never next to an analysis: both use every core.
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
    let work = data_dir(&app)?.join("gcsim").join("runs").join("optimize");
    let (analysis_measured, saved_path) = (
        measured_path(&app)?,
        super::advice::advice_measured_path(&app, "solver")?,
    );
    let cancel = state.cancel.clone();
    cancel.store(false, Ordering::SeqCst);
    let app2 = app.clone();
    tauri::async_runtime::spawn_blocking(move || -> CmdResult<Vec<PotentialBuild>> {
        let mut known = read_measured(&analysis_measured);
        let mut saved = read_measured(&saved_path);
        known.extend(saved.clone());
        let workers = std::thread::available_parallelism()
            .map(|n| (n.get() / 2).clamp(4, 8))
            .unwrap_or(4);
        let owned = owned_map(&raw_acc);
        let mut done = Vec::new();
        for entry in &entries {
            if cancel.load(Ordering::SeqCst) {
                return Err(CmdError::Cancelled);
            }
            let team: Vec<String> = entry
                .team
                .iter()
                .filter_map(|k| owned.get(k).cloned())
                .collect();
            // The Potential level rules: team at level 90, talents 9, weapons 90.
            let acc = miga_gcsim::analysis::with_max_levels(&raw_acc, &team);
            let opts = miga_gcsim::optimize::Options {
                iterations: RANK_ITERATIONS,
                confirm_iterations: PRECISE_ITERATIONS,
                workers,
                cancel: Some(&cancel),
                known: &known,
                weapon_lvl90: true,
                only_character: None,
                min_er_floors: BTreeMap::new(),
            };
            let started = std::time::Instant::now();
            let (advice, solved, measured) = miga_gcsim::optimize::solve_team_from_published(
                embedded(),
                &acc,
                entry,
                &gcsim,
                &work,
                &opts,
                &|d, t| {
                    let _ = app2.emit(
                        "gcsim-optimize-progress",
                        OptimizeProgress {
                            entry_id: entry.id.clone(),
                            done: d,
                            total: t,
                            seconds: started.elapsed().as_secs_f64(),
                        },
                    );
                },
            )
            .ok_or(CmdError::Cancelled)?;
            let build = build_from(&entry.id, &advice, &solved, now());
            store_build(&app2, &fingerprint, &build)?;
            saved.extend(measured.clone());
            known.extend(measured);
            done.push(build);
        }
        super::analysis::write_atomic(
            &saved_path,
            &serde_json::to_string(&saved).map_err(|e| e.to_string())?,
        )?;
        Ok(done)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use miga_gcsim::potential::PotentialBuild;

    fn build(id: &str, members: Vec<miga_gcsim::potential::MemberBuild>) -> PotentialBuild {
        PotentialBuild {
            entry_id: id.into(),
            team: vec!["Bennett".into()],
            dps: 1.0,
            sd: 0.0,
            iterations: 1,
            members,
            created: 5,
            not_optimizable: None,
        }
    }

    fn account() -> miga_account::Account {
        miga_account::import_good_str(
            r#"{"format":"GOOD","version":2,"source":"synthetic",
            "characters":[{"key":"Bennett","level":60,"constellation":0,"ascension":4,"talent":{"auto":1,"skill":1,"burst":1}}],
            "weapons":[{"key":"SkywardBlade","level":80,"ascension":5,"refinement":1,"location":"Bennett","lock":false},
                       {"key":"AquilaFavonia","level":70,"ascension":4,"refinement":2,"location":"","lock":false}],
            "artifacts":[]}"#,
        )
        .unwrap()
        .account
    }

    #[test]
    fn builds_sent_to_the_page_name_each_members_gear() {
        let m = miga_gcsim::potential::MemberBuild {
            character: "Bennett".into(),
            weapon: 0,
            pieces: [usize::MAX; 5],
        };
        let v = with_gear(&account(), build("e", vec![m]));
        assert_eq!(
            (v.gear[0].weapon.as_str(), v.gear[0].refinement),
            ("SkywardBlade", 1)
        );
        assert!(v.gear[0].sets.is_empty());
        let json = serde_json::to_value(&v).unwrap();
        assert_eq!(json["entryId"], "e");
        assert_eq!(json["gear"][0]["weapon"], "SkywardBlade");
    }

    #[test]
    fn stored_builds_are_dropped_when_the_account_changes() {
        let mut builds = BTreeMap::new();
        builds.insert("e".to_string(), build("e", vec![]));
        let text = stored_text("fp-1", &builds);
        assert_eq!(stored_builds(&text, "fp-1").len(), 1, "same account: kept");
        assert!(
            stored_builds(&text, "fp-2").is_empty(),
            "other account: dropped"
        );
        assert!(stored_builds("not json", "fp-1").is_empty());
    }

    #[test]
    fn potential_account_errors_when_the_team_was_not_optimised() {
        let acc = account();
        let none = BTreeMap::new();
        assert!(matches!(
            account_for(&acc, &none, "e"),
            Err(CmdError::NotOptimized)
        ));
        let mut stuck = build("e", vec![]);
        stuck.not_optimizable = Some(miga_gcsim::optimize::NotOptimizable::NoBuild {
            character: "Bennett".into(),
        });
        let builds = BTreeMap::from([("e".to_string(), stuck)]);
        assert!(matches!(
            account_for(&acc, &builds, "e"),
            Err(CmdError::NotOptimizable { .. })
        ));
    }
}
