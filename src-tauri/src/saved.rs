//! Small JSON files in the app's config folder (overlay spots, saved TFT data).

use serde::{Serialize, de::DeserializeOwned};
use std::{fs, path::PathBuf};
use tauri::{AppHandle, Manager};

fn path(app: &AppHandle, file: &str) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(file))
}

/// Reads a saved file, or `None` if it's missing or doesn't parse.
pub fn read<T: DeserializeOwned>(app: &AppHandle, file: &str) -> Option<T> {
    let text = fs::read_to_string(path(app, file)?).ok()?;
    serde_json::from_str(&text).ok()
}

/// Saves a file. `what` names it in the log if saving fails.
pub fn write<T: Serialize>(app: &AppHandle, file: &str, value: &T, pretty: bool, what: &str) {
    let Some(path) = path(app, file) else { return };
    let result = (|| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let bytes = if pretty {
            serde_json::to_vec_pretty(value)?
        } else {
            serde_json::to_vec(value)?
        };
        // Write a temp file, then rename, so a crash never leaves a half-written file.
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, bytes)?;
        fs::rename(&tmp, &path)
    })();
    if let Err(e) = result {
        eprintln!("Couldn't save {what}: {e}");
    }
}

/// Deletes a saved file, if there is one.
pub fn remove(app: &AppHandle, file: &str) {
    if let Some(path) = path(app, file) {
        let _ = fs::remove_file(path);
    }
}
