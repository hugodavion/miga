use miga_account::{ImportWarning, import::summary, import_good_str};
use serde::Serialize;
use std::collections::BTreeMap;

/// One roster line for the first account view.
#[derive(Serialize)]
struct RosterRow {
    key: String,
    constellation: u32,
    weapon: Option<String>,
    refinement: Option<u32>,
    sets: Vec<(String, usize)>,
}

#[derive(Serialize)]
struct ImportView {
    source: String,
    summary: BTreeMap<&'static str, usize>,
    roster: Vec<RosterRow>,
    warnings: Vec<ImportWarning>,
}

/// Imports a GOOD/Leyline document passed as text. Nothing is written to disk.
#[tauri::command]
fn import_good(json: String) -> Result<ImportView, String> {
    let report = import_good_str(&json).map_err(|e| e.to_string())?;
    let a = &report.account;
    let mut roster: Vec<RosterRow> = a
        .characters
        .iter()
        .map(|c| {
            let weapon = a.weapon_of(&c.key).map(|(_, w)| w);
            RosterRow {
                key: c.key.clone(),
                constellation: c.constellation,
                weapon: weapon.map(|w| w.key.clone()),
                refinement: weapon.map(|w| w.refinement),
                sets: a.equipped_sets(&c.key),
            }
        })
        .collect();
    roster.sort_by(|x, y| y.constellation.cmp(&x.constellation).then_with(|| x.key.cmp(&y.key)));
    Ok(ImportView {
        source: a.source.clone(),
        summary: summary(a),
        roster,
        warnings: report.warnings.clone(),
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![import_good])
        .run(tauri::generate_context!())
        .expect("error while running M.I.G.A.");
}
