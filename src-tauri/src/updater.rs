//! Automatic updates from GitHub Releases.
//!
//! The release workflow writes the public half of the update signing key into
//! `plugins.updater.pubkey` (see `scripts/prepare-release.mjs`). An update is only
//! installed if its installer was signed with the matching private key, which lives
//! only in a GitHub secret. Builds made with `npm run tauri dev` have an empty key,
//! so they never check.

use serde::Serialize;
use tauri::{AppHandle, Runtime, plugin::TauriPlugin};
use tauri_plugin_updater::UpdaterExt;

pub fn plugin<R: Runtime>() -> TauriPlugin<R, tauri_plugin_updater::Config> {
    tauri_plugin_updater::Builder::new().build()
}

/// True only in release builds that carry a signing public key.
fn enabled(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .is_some_and(|k| !k.trim().is_empty())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

/// Returns the newer version if one is published, or `None`.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    if !enabled(&app) {
        return Ok(None);
    }
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo {
        version: u.version,
        notes: u.body,
    }))
}

/// Downloads the signed installer, checks its signature, and runs it.
/// On Windows the installer closes the app and opens the new version.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    if !enabled(&app) {
        return Err("Updates are off in development builds.".into());
    }
    let Some(update) = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
    else {
        return Err("No update available.".into());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart();
}
