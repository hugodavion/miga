mod kb;

use miga_account::extras::Extras;
use miga_account::{ImportWarning, import::summary, import_good_str};
use miga_audit::Audit;
use miga_audit::insights::{BuildQuality, RankedAction, actions, build_quality};
use miga_gamedata::{Meta, embedded};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// The account currently loaded (kept in memory for simulations).
#[derive(Default)]
struct AppState {
    account: Mutex<Option<miga_account::Account>>,
}
use tauri::Manager;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportView {
    source: String,
    summary: BTreeMap<&'static str, usize>,
    warnings: Vec<ImportWarning>,
    audit: Audit,
    /// Final stats (out of combat) per character key.
    stats: BTreeMap<String, miga_engine::stats::FinalStats>,
    quality: BTreeMap<String, BuildQuality>,
    /// Damage of every resolvable hit, per character (default enemy).
    damage: BTreeMap<String, Vec<miga_engine::damage::HitDamage>>,
    enemy: miga_engine::damage::Enemy,
    /// Equipped weapon/set effects not modelled yet, per character.
    unmodelled: BTreeMap<String, Vec<String>>,
    actions: Vec<RankedAction>,
    extras: Extras,
    /// Localized names of every character, weapon and set key (for action texts).
    names: BTreeMap<String, String>,
    data: &'static Meta,
}

/// Imports a GOOD/Leyline document passed as text and audits it.
#[tauri::command]
fn import_good(
    state: tauri::State<AppState>,
    json: String,
    lang: String,
) -> Result<ImportView, String> {
    let report = import_good_str(&json).map_err(|e| e.to_string())?;
    let lang = kb::lang(&lang);
    let gd = embedded();
    let a = &report.account;
    let known = a
        .characters
        .iter()
        .filter(|c| gd.character(&c.key).is_some());
    let names = gd
        .characters
        .iter()
        .map(|(k, v)| (k.clone(), v.names.get(lang).to_string()))
        .chain(
            gd.weapons
                .iter()
                .map(|(k, v)| (k.clone(), v.names.get(lang).to_string())),
        )
        .chain(
            gd.artifact_sets
                .iter()
                .map(|(k, v)| (k.clone(), v.names.get(lang).to_string())),
        )
        .collect();
    let enemy = miga_engine::damage::Enemy::default();
    let stats: BTreeMap<String, miga_engine::stats::FinalStats> = known
        .clone()
        .map(|c| {
            let w = a.weapon_of(&c.key).map(|(_, w)| w);
            let arts: Vec<_> = a.artifacts_of(&c.key).map(|(_, x)| x).collect();
            (
                c.key.clone(),
                miga_engine::stats::final_stats(gd, c, w, &arts),
            )
        })
        .collect();
    // In-combat stats (weapon passives and set effects active, default assumptions).
    let combat: BTreeMap<String, miga_engine::combat::CombatStats> = stats
        .keys()
        .filter_map(|k| {
            let c = a.character(k)?;
            let w = a.weapon_of(k).map(|(_, w)| w);
            let arts: Vec<_> = a.artifacts_of(k).map(|(_, x)| x).collect();
            Some((
                k.clone(),
                miga_engine::combat::combat_stats(gd, c, w, &arts, Default::default()),
            ))
        })
        .collect();
    let view = ImportView {
        source: a.source.clone(),
        summary: summary(a),
        audit: miga_audit::audit(a, gd, lang),
        damage: combat
            .iter()
            .filter_map(|(k, cs)| {
                let c = a.character(k)?;
                Some((
                    k.clone(),
                    miga_engine::damage::character_hits(gd, c, &cs.stats, enemy),
                ))
            })
            .collect(),
        unmodelled: combat
            .iter()
            .map(|(k, cs)| (k.clone(), cs.unmodelled.clone()))
            .collect(),
        enemy,
        stats,
        quality: known
            .map(|c| (c.key.clone(), build_quality(a, &c.key)))
            .collect(),
        actions: actions(a, gd),
        extras: a.extras.clone(),
        names,
        warnings: report.warnings.clone(),
        data: &gd.meta,
    };
    *state.account.lock().map_err(|e| e.to_string())? = Some(report.account);
    Ok(view)
}

/// The last imported account is kept in the app data folder so the player does not
/// have to import it at every launch. It never leaves the machine.
fn account_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("account.json"))
}

#[tauri::command]
fn save_account(app: tauri::AppHandle, json: String) -> Result<(), String> {
    // Validate before keeping it.
    import_good_str(&json).map_err(|e| e.to_string())?;
    std::fs::write(account_path(&app)?, json).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_account(app: tauri::AppHandle) -> Result<Option<String>, String> {
    let p = account_path(&app)?;
    if !p.exists() {
        return Ok(None);
    }
    std::fs::read_to_string(p)
        .map(Some)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn forget_account(app: tauri::AppHandle) -> Result<(), String> {
    let p = account_path(&app)?;
    if p.exists() {
        std::fs::remove_file(p).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CompareRow {
    key: String,
    name: String,
    rarity: u8,
    refinement: Option<u32>,
    owned: bool,
    current: bool,
    value: f64,
    relative: f64,
    unmodelled: Vec<String>,
    conditional: bool,
}

/// Weapon or set comparison for one character of the loaded account.
#[tauri::command]
fn compare(
    state: tauri::State<AppState>,
    character: String,
    kind: String,
    metric: miga_engine::combat::Metric,
    assumptions: miga_engine::combat::Assumptions,
    lang: String,
) -> Result<Vec<CompareRow>, String> {
    let guard = state.account.lock().map_err(|e| e.to_string())?;
    let a = guard.as_ref().ok_or("no account loaded")?;
    let gd = embedded();
    let l = kb::lang(&lang);
    let ch = a.character(&character).ok_or("unknown character")?;
    let w = a.weapon_of(&character).map(|(_, w)| w);
    let arts: Vec<_> = a.artifacts_of(&character).map(|(_, x)| x).collect();
    let enemy = miga_engine::damage::Enemy::default();
    if kind == "sets" {
        return Ok(miga_engine::combat::compare_sets(
            gd,
            ch,
            w,
            &arts,
            &metric,
            enemy,
            assumptions,
        )
        .into_iter()
        .map(|r| CompareRow {
            name: gd
                .artifact_set(&r.set)
                .map(|s| s.names.get(l).to_string())
                .unwrap_or_else(|| r.set.clone()),
            rarity: 5,
            key: r.set,
            refinement: None,
            owned: false,
            current: r.current,
            value: r.value,
            relative: r.relative,
            unmodelled: r.unmodelled,
            conditional: r.conditional,
        })
        .collect());
    }
    let mut owned: BTreeMap<String, u32> = BTreeMap::new();
    for x in &a.weapons {
        let e = owned.entry(x.key.clone()).or_insert(0);
        *e = (*e).max(x.refinement);
    }
    Ok(
        miga_engine::combat::compare_weapons(gd, ch, w, &owned, &arts, &metric, enemy, assumptions)
            .into_iter()
            .map(|r| CompareRow {
                name: gd
                    .weapon(&r.key)
                    .map(|x| x.names.get(l).to_string())
                    .unwrap_or_else(|| r.key.clone()),
                rarity: gd.weapon(&r.key).map(|x| x.rarity).unwrap_or(0),
                key: r.key,
                refinement: Some(r.refinement),
                owned: r.owned,
                current: r.current,
                value: r.value,
                relative: r.relative,
                unmodelled: r.unmodelled,
                conditional: r.conditional,
            })
            .collect(),
    )
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            import_good,
            compare,
            save_account,
            load_account,
            forget_account,
            kb::list_characters,
            kb::character_detail,
            kb::list_weapons,
            kb::weapon_detail,
            kb::list_sets,
            kb::reactions
        ])
        .run(tauri::generate_context!())
        .expect("error while running M.I.G.A.");
}
