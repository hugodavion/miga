//! Potential mode in the app: the optimised build kept for each team, stored in
//! `gcsim/potential-builds.json` and dropped when the export, that team's rotation or
//! the gcsim release change.

use super::*;
use miga_gcsim::potential::{MemberGear, PotentialBuild, build_from, member_gear};

/// One build, with what it was computed from (see [`super::analysis::RotationScope`]).
#[derive(Clone, Serialize, Deserialize)]
struct Kept {
    fingerprint: String,
    build: PotentialBuild,
}

/// The file: the builds kept, by rotation id.
#[derive(Serialize, Deserialize)]
struct Stored {
    kept: BTreeMap<String, Kept>,
}

/// The file before each build had its own fingerprint: one for all, which changed
/// whenever the rotations were fetched again.
#[derive(Deserialize)]
struct StoredBefore {
    fingerprint: String,
    builds: BTreeMap<String, PotentialBuild>,
}

/// Reading may rewrite the file (see [`read_builds`]) while an optimisation adds to it.
static FILE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn builds_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    Ok(gcsim_dir(app)?.join("potential-builds.json"))
}

fn stored_text(kept: &BTreeMap<String, Kept>) -> String {
    serde_json::to_string(&Stored { kept: kept.clone() }).unwrap_or_default()
}

/// The builds in `text` that still hold: `now` gives a rotation's fingerprint today
/// (`None` when it is no longer published). The others are left out (another export,
/// another gcsim release or a changed rotation: their weapon and piece indexes would
/// point at other gear, or their DPS at another fight). A file in the older format is
/// read when nothing changed since (`before`); the flag then asks to rewrite it.
fn kept_builds(
    text: &str,
    before: &str,
    now: &dyn Fn(&str) -> Option<String>,
) -> (BTreeMap<String, Kept>, bool) {
    if let Ok(s) = serde_json::from_str::<Stored>(text) {
        let holds = |id: &str, k: &Kept| now(id).as_deref() == Some(k.fingerprint.as_str());
        return (s.kept.into_iter().filter(|(id, k)| holds(id, k)).collect(), false);
    }
    let old = serde_json::from_str::<StoredBefore>(text)
        .ok()
        .filter(|s| s.fingerprint == before)
        .map(|s| s.builds)
        .unwrap_or_default();
    let kept: BTreeMap<String, Kept> = old
        .into_iter()
        .filter_map(|(id, build)| Some((id.clone(), Kept { fingerprint: now(&id)?, build })))
        .collect();
    let rewrite = !kept.is_empty();
    (kept, rewrite)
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

/// What tells which kept builds still hold, for this export and the rotations in use.
struct Validity {
    cache: Arc<Cache>,
    scope: super::analysis::RotationScope,
    /// The fingerprint of the older file format.
    before: String,
}

impl Validity {
    fn new(
        app: &tauri::AppHandle,
        state: &AppState,
        raw: &miga_account::Account,
    ) -> CmdResult<Self> {
        let cache = rotations(app, state)?.ok_or(CmdError::NoRotations)?;
        let tag = active_release(app)?.tag;
        let custom = super::analysis::custom_ids(app);
        Ok(Self {
            before: super::analysis::fingerprint(raw, cache.fetched_at, &tag, &custom),
            scope: super::analysis::RotationScope::new(raw, &tag),
            cache,
        })
    }

    fn of(&self, entry_id: &str) -> Option<String> {
        let entry = self.cache.entries.iter().find(|e| e.id == entry_id)?;
        Some(self.scope.fingerprint(entry))
    }

    fn read(&self, path: &std::path::Path) -> (BTreeMap<String, Kept>, bool) {
        std::fs::read_to_string(path)
            .map(|t| kept_builds(&t, &self.before, &|id| self.of(id)))
            .unwrap_or_default()
    }
}

/// The builds that still hold for this export (empty when none).
pub(super) fn read_builds(
    app: &tauri::AppHandle,
    state: &AppState,
    raw: &miga_account::Account,
) -> CmdResult<BTreeMap<String, PotentialBuild>> {
    let validity = Validity::new(app, state, raw)?;
    let path = builds_path(app)?;
    let _file = FILE.lock().map_err(|e| e.to_string())?;
    let (kept, rewrite) = validity.read(&path);
    if rewrite {
        // At once: the older format does not survive the next fetch of the rotations.
        // A failed write only means trying again next time, the builds are still good.
        let _ = super::analysis::write_atomic(&path, &stored_text(&kept));
    }
    Ok(kept.into_iter().map(|(id, k)| (id, k.build)).collect())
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
    validity: &Validity,
    build: &PotentialBuild,
) -> Result<(), String> {
    let path = builds_path(app)?;
    let fingerprint = validity.of(&build.entry_id).ok_or("configuration not found")?;
    let _file = FILE.lock().map_err(|e| e.to_string())?;
    let (mut kept, _) = validity.read(&path);
    let build = build.clone();
    kept.insert(build.entry_id.clone(), Kept { fingerprint, build });
    super::analysis::write_atomic(&path, &stored_text(&kept))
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
    let validity = Validity::new(&app, &state, &raw_acc)?;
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
    let cancel = state.cancels.begin("potential");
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
            store_build(&app2, &validity, &build)?;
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

    fn kept(fingerprint: &str, id: &str) -> (String, Kept) {
        let fingerprint = fingerprint.to_string();
        (id.to_string(), Kept { fingerprint, build: build(id, vec![]) })
    }

    #[test]
    fn each_build_is_kept_while_its_own_rotation_holds() {
        let text = stored_text(&BTreeMap::from([
            kept("fp-a", "a"),
            kept("fp-b", "b"),
            kept("fp-c", "c"),
        ]));
        // The rotations were fetched again: "b" changed, "c" is no longer published.
        let now = |id: &str| match id {
            "a" => Some("fp-a".to_string()),
            "b" => Some("fp-b2".to_string()),
            _ => None,
        };
        let (left, rewrite) = kept_builds(&text, "", &now);
        assert_eq!(left.keys().collect::<Vec<_>>(), ["a"]);
        assert!(!rewrite);
        assert!(kept_builds("not json", "", &now).0.is_empty());
    }

    #[test]
    fn a_file_in_the_older_format_is_taken_over_when_nothing_changed() {
        let builds = BTreeMap::from([("a", build("a", vec![])), ("gone", build("gone", vec![]))]);
        let text = serde_json::json!({ "fingerprint": "all-1", "builds": builds }).to_string();
        let now = |id: &str| (id == "a").then(|| "fp-a".to_string());
        let (left, rewrite) = kept_builds(&text, "all-1", &now);
        assert_eq!(left.len(), 1);
        assert_eq!(left["a"].fingerprint, "fp-a");
        assert!(rewrite);
        // Rewritten, it no longer depends on the older fingerprint.
        assert_eq!(kept_builds(&stored_text(&left), "all-2", &now).0.len(), 1);
        assert!(kept_builds(&text, "all-2", &now).0.is_empty(), "something changed since");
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
