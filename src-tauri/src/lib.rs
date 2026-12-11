mod league;

#[cfg(test)]
mod tests {
    use super::*;

    fn with_mode(mode: Option<&str>) -> LeagueStatus {
        LeagueStatus {
            client_running: true,
            game_mode: mode.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn overlay_only_in_tft_or_outside_games() {
        assert!(comp_overlay_allowed(&LeagueStatus::default()));
        assert!(comp_overlay_allowed(&with_mode(None)));
        assert!(comp_overlay_allowed(&with_mode(Some("TFT"))));
        assert!(!comp_overlay_allowed(&with_mode(Some("CLASSIC"))));
        assert!(!comp_overlay_allowed(&with_mode(Some("ARAM"))));
    }
}

use league::LeagueStatus;
use std::{sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};

/// Latest known client status, shared with the `get_league_status` command.
#[derive(Default)]
struct AppState {
    status: Mutex<LeagueStatus>,
}

#[tauri::command]
fn get_league_status(state: State<'_, AppState>) -> LeagueStatus {
    state.status.lock().unwrap().clone()
}

#[tauri::command]
fn toggle_overlay(app: AppHandle) -> Result<bool, String> {
    toggle_overlay_window(&app).map_err(|e| e.to_string())
}

fn toggle_overlay_window(app: &AppHandle) -> tauri::Result<bool> {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return Ok(false);
    };
    let show = !overlay.is_visible()?
        && comp_overlay_allowed(&app.state::<AppState>().status.lock().unwrap());
    if show {
        overlay.show()?;
        // Clicks pass through to the game so the overlay never steals input.
        overlay.set_ignore_cursor_events(true)?;
    } else {
        overlay.hide()?;
    }
    app.emit("overlay-visibility", show)?;
    Ok(show)
}

/// Comp cards are TFT-only, so the overlay stays hidden in League lobbies and games.
/// With no lobby or game (or no client), it can still be shown as a preview.
fn comp_overlay_allowed(status: &LeagueStatus) -> bool {
    status.game_mode.as_deref().is_none_or(|mode| mode == "TFT")
}

fn hide_overlay(app: &AppHandle) -> tauri::Result<()> {
    if let Some(overlay) = app.get_webview_window("overlay")
        && overlay.is_visible()?
    {
        overlay.hide()?;
        app.emit("overlay-visibility", false)?;
    }
    Ok(())
}

/// Polls the League client every 2 seconds and emits `league-status` on change.
fn start_league_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let http = match league::http_client() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("TLS setup failed: {e}");
                return;
            }
        };
        let mut sys = sysinfo::System::new();
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            let status = match league::find_client(&mut sys) {
                Some(creds) => league::fetch_status(&http, &creds).await,
                None => LeagueStatus::default(),
            };
            let state = app.state::<AppState>();
            let changed = {
                let mut current = state.status.lock().unwrap();
                let changed = *current != status;
                *current = status.clone();
                changed
            };
            if changed {
                if !comp_overlay_allowed(&status) {
                    let _ = hide_overlay(&app);
                }
                let _ = app.emit("league-status", status);
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let toggle_shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyO);

    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcuts([toggle_shortcut])
                .expect("valid shortcut")
                .with_handler(move |app, shortcut, event| {
                    if shortcut == &toggle_shortcut && event.state == ShortcutState::Pressed {
                        let _ = toggle_overlay_window(app);
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![get_league_status, toggle_overlay])
        // Closing the main window quits the app, even while the hidden overlay exists.
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                window.app_handle().exit(0);
            }
        })
        .setup(|app| {
            if let Some(overlay) = app.get_webview_window("overlay") {
                overlay.set_ignore_cursor_events(true)?;
            }
            start_league_watcher(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
