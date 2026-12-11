mod champ;
mod ingame;
mod item_sets;
mod league;
mod opgg;
mod overlay;
mod tft_items;
mod tft_meta;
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

    fn in_phase(mode: &str, phase: &str) -> LeagueStatus {
        LeagueStatus {
            phase: Some(phase.into()),
            ..with_mode(Some(mode))
        }
    }

    #[test]
    fn comps_in_tft_or_outside_games() {
        use OverlayContent::*;
        assert_eq!(overlay_content(&LeagueStatus::default()), Some(Comps));
        assert_eq!(overlay_content(&with_mode(None)), Some(Comps));
        assert_eq!(overlay_content(&with_mode(Some("TFT"))), Some(Comps));
        assert_eq!(overlay_content(&in_phase("TFT", "InProgress")), Some(Comps));
    }

    #[test]
    fn build_only_once_a_league_game_starts() {
        use OverlayContent::*;
        assert_eq!(overlay_content(&with_mode(Some("CLASSIC"))), None);
        assert_eq!(overlay_content(&in_phase("CLASSIC", "Lobby")), None);
        assert_eq!(overlay_content(&in_phase("CLASSIC", "ChampSelect")), None);
        assert_eq!(
            overlay_content(&in_phase("CLASSIC", "GameStart")),
            Some(Build)
        );
        assert_eq!(
            overlay_content(&in_phase("CLASSIC", "InProgress")),
            Some(Build)
        );
        assert_eq!(
            overlay_content(&in_phase("ARAM", "InProgress")),
            Some(Build)
        );
        assert_eq!(overlay_content(&in_phase("ARAM", "EndOfGame")), None);
    }
}

use champ::{ChampRunes, ImportResult, RunePageInput};
use ingame::{BuildCard, RememberedPick};
use item_sets::{ItemSetInput, ItemSetResult};
use league::{Credentials, Lcu, LeagueStatus, OverlayContent};
use opgg::{ItemBuild, OpggClient};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};
use tft_items::{TftItemsClient, TftRecipes};
use tft_meta::{MetaComps, TftMetaClient};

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
    tft_meta: TftMetaClient,
    /// Your champion from champ select, kept in memory until the game is over.
    last_pick: Mutex<Option<RememberedPick>>,
    /// The last build card, so showing the overlay again doesn't refetch it.
    card: Mutex<Option<(CardKey, BuildCard)>>,
}

/// Champion, position, game mode, and whether online builds were on.
type CardKey = (i64, String, String, bool);

impl AppState {
    fn new() -> Self {
        Self {
            status: Mutex::default(),
            creds: Mutex::default(),
            lcu_http: league::http_client().expect("riotgames.pem should parse"),
            opgg: OpggClient::new().expect("TLS setup for OP.GG"),
            images: Mutex::default(),
            tft_items: TftItemsClient::new().expect("TLS setup for Community Dragon"),
            tft_meta: TftMetaClient::new(),
            last_pick: Mutex::default(),
            card: Mutex::default(),
        }
    }

    fn creds(&self) -> Result<Credentials, String> {
        self.creds
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| "The League client isn't running.".into())
    }

    /// A client image as a `data:` URL, cached for the session. Empty if it can't be loaded.
    async fn image(&self, lcu: &Lcu<'_>, path: &str) -> String {
        if path.is_empty() {
            return String::new();
        }
        if let Some(url) = self.images.lock().unwrap().get(path) {
            return url.clone();
        }
        match champ::asset_data_url(lcu, path).await {
            Ok(url) => {
                self.images
                    .lock()
                    .unwrap()
                    .insert(path.to_string(), url.clone());
                url
            }
            Err(_) => String::new(),
        }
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
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    let champion = champ::champion(&lcu, champion_id).await?;
    item_build(&state, &lcu, &champion, &position, &game_mode).await
}

/// OP.GG's build for a champion, with item names and icon paths from the client.
async fn item_build(
    state: &AppState,
    lcu: &Lcu<'_>,
    champion: &champ::Champion,
    position: &str,
    game_mode: &str,
) -> Result<ItemBuild, String> {
    let mode =
        champ::opgg_game_mode(game_mode).ok_or("OP.GG has no item builds for this game mode.")?;
    let champion_id = champion.id;
    let names = opgg::champion_tokens(&champion.name, &champion.alias);
    let mut build = state
        .opgg
        .item_build(
            champion_id,
            &names,
            champ::opgg_position(position, mode),
            mode,
        )
        .await?;
    if let Ok(items) = champ::item_icons(lcu).await {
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

/// The build card for the League game you're in, for the overlay.
///
/// Uses the champion from champ select, or asks the client if the app was
/// started mid-game. `online` is the champ select helper's OP.GG switch.
#[tauri::command]
async fn get_game_build(state: State<'_, AppState>, online: bool) -> Result<BuildCard, String> {
    let status = state.status.lock().unwrap().clone();
    if status.overlay != Some(OverlayContent::Build) {
        return Err("The build shows once your League game has started.".into());
    }
    let game_mode = status.game_mode.unwrap_or_default();
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    let remembered = state
        .last_pick
        .lock()
        .unwrap()
        .clone()
        .filter(|p| p.game_mode == game_mode);
    let (champion_id, position) = match remembered {
        Some(p) => (p.champion_id, p.position),
        None => ingame::fetch_game_pick(&lcu)
            .await
            .ok_or("Couldn't find your champion in this game yet.")?,
    };

    let key: CardKey = (champion_id, position.clone(), game_mode.clone(), online);
    if let Some((k, card)) = state.card.lock().unwrap().as_ref()
        && *k == key
    {
        return Ok(card.clone());
    }

    let champion = champ::champion(&lcu, champion_id).await?;
    let mut card = BuildCard {
        champion: champion.name.clone(),
        portrait: state.image(&lcu, &champion.square_portrait_path).await,
        position: position.clone(),
        game_mode: game_mode.clone(),
        ..Default::default()
    };
    if !online {
        card.note =
            Some("Online item builds are off. Turn them on in the League champ select tab.".into());
    } else if champ::opgg_game_mode(&game_mode).is_none() {
        card.note = Some("OP.GG has no item builds for this game mode.".into());
    } else {
        match item_build(&state, &lcu, &champion, &position, &game_mode).await {
            Ok(build) => ingame::card_rows(&mut card, &build),
            Err(e) => {
                card.note = Some(e);
                card.retry = true;
            }
        }
    }
    for item in ingame::card_items_mut(&mut card) {
        item.icon = state.image(&lcu, &item.icon).await;
    }
    // Keep it unless OP.GG failed, so a retry can fetch it.
    if !card.retry {
        *state.card.lock().unwrap() = Some((key, card.clone()));
    }
    Ok(card)
}

/// Item IDs you own right now, from the game's Live Client Data API.
#[tauri::command]
async fn get_owned_items(state: State<'_, AppState>) -> Result<Vec<i64>, String> {
    let in_game = state.status.lock().unwrap().overlay == Some(OverlayContent::Build);
    if !in_game {
        return Ok(Vec::new());
    }
    ingame::owned_items(&state.lcu_http).await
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

/// Saves the item build as an item set in the client, for the in-game shop.
/// Only ever replaces this app's own set for that champion.
#[tauri::command]
async fn import_item_set(
    state: State<'_, AppState>,
    set: ItemSetInput,
) -> Result<ItemSetResult, String> {
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    item_sets::import_item_set(&lcu, &set).await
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

/// The current top TFT comps from OP.GG (kept for an hour unless `refresh`).
#[tauri::command]
async fn get_tft_meta_comps(
    state: State<'_, AppState>,
    refresh: bool,
) -> Result<MetaComps, String> {
    state.tft_meta.comps(&state.opgg, refresh).await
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
        let allowed = app
            .state::<AppState>()
            .status
            .lock()
            .unwrap()
            .overlay
            .is_some();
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
        && app
            .state::<AppState>()
            .status
            .lock()
            .unwrap()
            .overlay
            .is_some();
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

/// What the overlay may show. Comp cards are TFT-only, and with no lobby or game
/// (or no client) they can be shown as a preview. In League, the overlay shows
/// your item build once the game starts, and stays off in lobbies and champ select.
fn overlay_content(status: &LeagueStatus) -> Option<OverlayContent> {
    match status.game_mode.as_deref() {
        None | Some("TFT") => Some(OverlayContent::Comps),
        Some(_) if ingame::in_game_phase(status.phase.as_deref()) => Some(OverlayContent::Build),
        Some(_) => None,
    }
}

/// Remembers your champ select pick for the game, and forgets it once the game is over.
fn remember_pick(state: &AppState, status: &LeagueStatus) {
    let mut last = state.last_pick.lock().unwrap();
    if let Some(pick) = status
        .champ_select
        .as_ref()
        .filter(|p| p.locked && p.champion_id > 0)
    {
        *last = Some(RememberedPick {
            champion_id: pick.champion_id,
            position: pick.position.clone(),
            game_mode: status.game_mode.clone().unwrap_or_default(),
        });
    } else if !ingame::keeps_pick(status.phase.as_deref()) {
        *last = None;
    }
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
            let mut status = match &creds {
                Some(creds) => league::fetch_status(&http, creds).await,
                None => LeagueStatus::default(),
            };
            status.overlay = overlay_content(&status);
            let state = app.state::<AppState>();
            *state.creds.lock().unwrap() = creds;
            remember_pick(&state, &status);
            let (changed, content_changed) = {
                let mut current = state.status.lock().unwrap();
                let changed = *current != status;
                let content_changed = current.overlay != status.overlay;
                *current = status.clone();
                (changed, content_changed)
            };
            if changed {
                // Hide when the overlay is turned off, or switches between comps
                // and build, so it never pops up with something unexpected.
                if content_changed {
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
            get_game_build,
            get_owned_items,
            get_client_images,
            import_rune_page,
            import_item_set,
            get_tft_recipes,
            get_tft_meta_comps,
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
