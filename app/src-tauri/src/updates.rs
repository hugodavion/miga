//! Updates of M.I.G.A. itself (program and game data together), signed.
//!
//! Tauri's updater downloads the installer named by the release feed and refuses
//! it unless its signature matches the public key built into this program. The key
//! and the feed address are given when the release is built
//! (`MIGA_UPDATER_PUBKEY`, `MIGA_UPDATER_ENDPOINT`, see docs/RELEASING.md); a build
//! without them says so and never looks for updates.

use crate::gcsim_cmd::CmdError;
use serde::Serialize;
use tauri_plugin_updater::UpdaterExt;

/// Public key the installers must be signed with (minisign, from `tauri signer generate`).
pub const PUBKEY: Option<&str> = option_env!("MIGA_UPDATER_PUBKEY");
/// Release feed (`latest.json`), e.g. on the project's GitHub releases.
const ENDPOINT: Option<&str> = option_env!("MIGA_UPDATER_ENDPOINT");

/// A newer M.I.G.A. as the signed feed describes it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdate {
    version: String,
    current: String,
    /// Publication date given by the feed, as written there.
    date: Option<String>,
}

fn updater(app: &tauri::AppHandle) -> Result<tauri_plugin_updater::Updater, CmdError> {
    let (Some(_), Some(endpoint)) = (PUBKEY, ENDPOINT) else {
        return Err(CmdError::UpdatesNotConfigured);
    };
    let url = endpoint.parse().map_err(|e| format!("{e}"))?;
    app.updater_builder()
        .endpoints(vec![url])
        .and_then(|b| b.build())
        .map_err(|e| CmdError::from(e.to_string()))
}

/// The newer version the feed offers, `None` when this one is the latest.
#[tauri::command]
pub async fn app_update_check(app: tauri::AppHandle) -> Result<Option<AppUpdate>, CmdError> {
    let update = updater(&app)?
        .check()
        .await
        .map_err(|e| CmdError::from(e.to_string()))?;
    Ok(update.map(|u| AppUpdate {
        version: u.version.clone(),
        current: u.current_version.clone(),
        date: u.date.map(|d| d.to_string()),
    }))
}

/// Downloads the newer version, checks its signature and starts its installer
/// (the app closes while it installs).
#[tauri::command]
pub async fn app_update_install(app: tauri::AppHandle) -> Result<(), CmdError> {
    let Some(update) = updater(&app)?
        .check()
        .await
        .map_err(|e| CmdError::from(e.to_string()))?
    else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| CmdError::from(e.to_string()))?;
    app.restart();
}
