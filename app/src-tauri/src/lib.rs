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
    /// Final stats (out of combat) per character key.
    stats: BTreeMap<String, miga_engine::stats::FinalStats>,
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
        stats: a
            .characters
            .iter()
            .filter(|c| gd.character(&c.key).is_some())
            .map(|c| {
                let w = a.weapon_of(&c.key).map(|(_, w)| w);
                let arts: Vec<_> = a.artifacts_of(&c.key).map(|(_, x)| x).collect();
                (
                    c.key.clone(),
                    miga_engine::stats::final_stats(gd, c, w, &arts),
                )
            })
            .collect(),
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
            kb::list_sets,
            kb::reactions
        ])
        .run(tauri::generate_context!())
        .expect("error while running M.I.G.A.");
}
