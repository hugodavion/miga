mod kb;

use miga_account::{ImportWarning, import::summary, import_good_str};
use miga_audit::Audit;
use miga_gamedata::{Meta, embedded};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportView {
    source: String,
    summary: BTreeMap<&'static str, usize>,
    warnings: Vec<ImportWarning>,
    audit: Audit,
    data: &'static Meta,
}

/// Imports a GOOD/Leyline document passed as text and audits it. Nothing is written to disk.
#[tauri::command]
fn import_good(json: String, lang: String) -> Result<ImportView, String> {
    let report = import_good_str(&json).map_err(|e| e.to_string())?;
    let lang = kb::lang(&lang);
    let gd = embedded();
    let a = &report.account;
    Ok(ImportView {
        source: a.source.clone(),
        summary: summary(a),
        audit: miga_audit::audit(a, gd, lang),
        warnings: report.warnings,
        data: &gd.meta,
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            import_good,
            kb::list_characters,
            kb::character_detail,
            kb::list_weapons,
            kb::weapon_detail,
            kb::list_sets
        ])
        .run(tauri::generate_context!())
        .expect("error while running M.I.G.A.");
}
