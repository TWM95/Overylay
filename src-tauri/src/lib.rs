mod champ;
mod league;
mod opgg;
mod overlay;
mod tft_items;
mod updater;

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

use champ::{ChampRunes, ImportResult, RunePageInput};
use league::{Credentials, Lcu, LeagueStatus};
use opgg::{ItemBuild, OpggClient};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};
use tft_items::{TftItemsClient, TftRecipes};

/// Latest known client status, shared with the `get_league_status` command.
struct AppState {
    status: Mutex<LeagueStatus>,
    /// Kept in memory only, refreshed every poll, never written to disk.
    creds: Mutex<Option<Credentials>>,
    /// Pinned to Riot's local certificate, for 127.0.0.1 only.
    lcu_http: reqwest::Client,
    opgg: OpggClient,
    images: Mutex<HashMap<String, String>>,
    tft_items: TftItemsClient,
}

impl AppState {
    fn new() -> Self {
        Self {
            status: Mutex::default(),
            creds: Mutex::default(),
            lcu_http: league::http_client().expect("riotgames.pem should parse"),
            opgg: OpggClient::new().expect("TLS setup for OP.GG"),
            images: Mutex::default(),
            tft_items: TftItemsClient::new().expect("TLS setup for Community Dragon"),
        }
    }

    fn creds(&self) -> Result<Credentials, String> {
        self.creds
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "The League client isn't running.".into())
    }
}

#[tauri::command]
fn get_league_status(state: State<'_, AppState>) -> LeagueStatus {
    state.status.lock().unwrap().clone()
}

/// Riot's own recommended rune pages (and summoner spells) for a champion.
#[tauri::command]
async fn get_champ_runes(
    state: State<'_, AppState>,
    champion_id: i64,
    position: String,
    map_id: i64,
) -> Result<ChampRunes, String> {
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    champ::recommended_runes(&lcu, champion_id, &position, map_id).await
}

/// Popular items from OP.GG, with names and icons from the League client.
#[tauri::command]
async fn get_item_build(
    state: State<'_, AppState>,
    champion_id: i64,
    position: String,
    game_mode: String,
) -> Result<ItemBuild, String> {
    let mode =
        champ::opgg_game_mode(&game_mode).ok_or("OP.GG has no item builds for this game mode.")?;
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    let champion = champ::champion(&lcu, champion_id).await?;
    let names = opgg::champion_tokens(&champion.name, &champion.alias);
    let mut build = state
        .opgg
        .item_build(
            champion_id,
            &names,
            champ::opgg_position(&position, mode),
            mode,
        )
        .await?;
    if let Ok(items) = champ::item_icons(&lcu).await {
        for set in build.sets_mut() {
            set.icons = set
                .ids
                .iter()
                .map(|id| items.get(id).map(|i| i.1.clone()).unwrap_or_default())
                .collect();
            for (i, id) in set.ids.iter().enumerate() {
                if let Some((name, _)) = items.get(id).filter(|(n, _)| !n.is_empty()) {
                    if i < set.names.len() {
                        set.names[i] = name.clone();
                    } else {
                        set.names.push(name.clone());
                    }
                }
            }
        }
    }
    Ok(build)
}

/// Client images (champion, rune, item, spell icons) as `data:` URLs.
#[tauri::command]
async fn get_client_images(
    state: State<'_, AppState>,
    paths: Vec<String>,
) -> Result<HashMap<String, String>, String> {
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    let mut out = HashMap::new();
    for path in paths.into_iter().take(64) {
        if let Some(url) = state.images.lock().unwrap().get(&path) {
            out.insert(path, url.clone());
            continue;
        }
        if let Ok(url) = champ::asset_data_url(&lcu, &path).await {
            state
                .images
                .lock()
                .unwrap()
                .insert(path.clone(), url.clone());
            out.insert(path, url);
        }
    }
    Ok(out)
}

/// Saves a rune page in the client and makes it your current page.
#[tauri::command]
async fn import_rune_page(
    state: State<'_, AppState>,
    page: RunePageInput,
    replace_current: bool,
) -> Result<ImportResult, String> {
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    champ::import_rune_page(&lcu, &page, replace_current).await
}

/// The current TFT set's item recipes, from Community Dragon (saved for 12 hours).
#[tauri::command]
async fn get_tft_recipes(
    app: AppHandle,
    state: State<'_, AppState>,
    refresh: bool,
) -> Result<TftRecipes, String> {
    state.tft_items.recipes(&app, refresh).await
}

#[tauri::command]
fn toggle_overlay(app: AppHandle) -> Result<bool, String> {
    toggle_overlay_window(&app).map_err(|e| e.to_string())
}

/// Turns move mode on or off. Returns whether it's on.
#[tauri::command]
fn set_overlay_move_mode(app: AppHandle, enabled: bool) -> Result<bool, String> {
    set_move_mode(&app, enabled).map_err(|e| e.to_string())
}

/// Puts the overlay back at its default spot and size.
#[tauri::command]
fn reset_overlay_layout(app: AppHandle) -> Result<(), String> {
    overlay::reset(&app).map_err(|e| e.to_string())
}

fn set_move_mode(app: &AppHandle, enabled: bool) -> tauri::Result<bool> {
    if enabled {
        let allowed = comp_overlay_allowed(&app.state::<AppState>().status.lock().unwrap());
        overlay::start_moving(app, allowed)
    } else {
        overlay::stop_moving(app)?;
        Ok(false)
    }
}

fn toggle_overlay_window(app: &AppHandle) -> tauri::Result<bool> {
    let Some(overlay) = app.get_webview_window("overlay") else {
        return Ok(false);
    };
    let show = !overlay.is_visible()?
        && comp_overlay_allowed(&app.state::<AppState>().status.lock().unwrap());
    if show {
        overlay::keep_on_screen(&overlay)?;
        overlay.show()?;
        // Clicks pass through to the game so the overlay never steals input.
        overlay.set_ignore_cursor_events(true)?;
    } else {
        overlay::stop_moving(app)?;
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
        overlay::stop_moving(app)?;
        overlay.hide()?;
        app.emit("overlay-visibility", false)?;
    }
    Ok(())
}

/// Polls the League client every 2 seconds and emits `league-status` on change.
fn start_league_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let http = app.state::<AppState>().lcu_http.clone();
        let mut sys = match sysinfo::System::new() {
            Ok(sys) => sys,
            Err(e) => {
                eprintln!(
                    "Can't read the process list, so the League client won't be found: {e:?}"
                );
                return;
            }
        };
        let mut tick = tokio::time::interval(Duration::from_secs(2));
        loop {
            tick.tick().await;
            let creds = league::find_client(&mut sys);
            let status = match &creds {
                Some(creds) => league::fetch_status(&http, creds).await,
                None => LeagueStatus::default(),
            };
            let state = app.state::<AppState>();
            *state.creds.lock().unwrap() = creds;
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
    let move_shortcut = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::SHIFT), Code::KeyM);

    tauri::Builder::default()
        .manage(AppState::new())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_shortcuts([toggle_shortcut, move_shortcut])
                .expect("valid shortcut")
                .with_handler(move |app, shortcut, event| {
                    if event.state != ShortcutState::Pressed {
                        return;
                    }
                    if shortcut == &toggle_shortcut {
                        let _ = toggle_overlay_window(app);
                    } else if shortcut == &move_shortcut {
                        let _ = set_move_mode(app, !overlay::moving());
                    }
                })
                .build(),
        )
        .plugin(updater::plugin())
        .invoke_handler(tauri::generate_handler![
            get_league_status,
            toggle_overlay,
            set_overlay_move_mode,
            reset_overlay_layout,
            get_champ_runes,
            get_item_build,
            get_client_images,
            import_rune_page,
            get_tft_recipes,
            updater::check_for_update,
            updater::install_update
        ])
        // Closing the main window quits the app, even while the hidden overlay exists.
        .on_window_event(|window, event| {
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                // Saves the overlay's spot if you quit while moving it.
                let _ = overlay::stop_moving(window.app_handle());
                window.app_handle().exit(0);
            }
        })
        .setup(|app| {
            if let Some(overlay) = app.get_webview_window("overlay") {
                overlay.set_ignore_cursor_events(true)?;
            }
            overlay::restore(app.handle())?;
            start_league_watcher(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
