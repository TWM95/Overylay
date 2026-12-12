// Prototype for our own augment tier lists; see the module docs. Public so the
// `augment_tiers` example can run it on saved match JSON.
pub mod augment_stats;
mod champ;
mod history;
mod images;
mod ingame;
mod item_sets;
mod league;
mod mayhem_augments;
mod opgg;
mod opgg_tft;
mod overlay;
mod saved;
mod tft_assets;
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
    fn mayhem_games_add_the_augment_box() {
        let mut s = in_phase("KIWI", "InProgress");
        s.overlay = overlay_content(&s);
        assert_eq!(overlay_labels(&s), &overlay::MAYHEM_WINDOWS);
        let mut s = in_phase("ARAM", "InProgress");
        s.overlay = overlay_content(&s);
        assert_eq!(overlay_labels(&s), &[overlay::BUILD]);
        let mut s = with_mode(Some("TFT"));
        s.overlay = overlay_content(&s);
        assert_eq!(overlay_labels(&s), &overlay::TFT_BOXES);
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
use history::{MatchHistory, PostGame};
use images::ImageStore;
use ingame::{BuildCard, RememberedPick};
use item_sets::{ItemSetInput, ItemSetResult};
use league::{Credentials, Lcu, LeagueStatus, OverlayContent};
use mayhem_augments::{MayhemAugment, MayhemAugmentsClient};
use opgg::{ItemBuild, OpggClient};
use opgg_tft::{TftTiers, TftTiersClient};
use std::{collections::HashMap, sync::Mutex, time::Duration};
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};
use tauri_plugin_global_shortcut::{Code, Modifiers, Shortcut, ShortcutState};
use tft_assets::{ItemReference, TftAssets, TftAssetsClient};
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
    images: ImageStore,
    tft_items: TftItemsClient,
    tft_tiers: TftTiersClient,
    tft_meta: TftMetaClient,
    tft_assets: TftAssetsClient,
    mayhem_augments: MayhemAugmentsClient,
    /// Your champion from champ select, kept in memory until the game is over.
    last_pick: Mutex<Option<RememberedPick>>,
    /// The last build card, so showing the overlay again doesn't refetch it.
    card: Mutex<Option<(CardKey, BuildCard)>>,
    /// The game that's running (for the post-game summary) and the last summary.
    post_game: Mutex<PostGameState>,
}

#[derive(Default)]
struct PostGameState {
    /// Set when a game starts: whether it's TFT, and your newest game id before it.
    watching: Option<(bool, Option<String>)>,
    /// Kept in memory until the app closes or you dismiss it.
    last: Option<PostGame>,
}

/// Champion, position, game mode, and whether online builds were on.
type CardKey = (i64, String, String, bool);

impl AppState {
    fn new() -> Self {
        let cdragon = tft_assets::cdragon_client().expect("TLS setup for Community Dragon");
        Self {
            status: Mutex::default(),
            creds: Mutex::default(),
            lcu_http: league::http_client().expect("riotgames.pem should parse"),
            opgg: OpggClient::new().expect("TLS setup for OP.GG"),
            images: ImageStore::new(cdragon.clone()),
            tft_items: TftItemsClient::new().expect("TLS setup for Community Dragon"),
            tft_tiers: TftTiersClient::new(),
            tft_meta: TftMetaClient::new(),
            tft_assets: TftAssetsClient::new(cdragon.clone()),
            mayhem_augments: MayhemAugmentsClient::new(cdragon),
            last_pick: Mutex::default(),
            card: Mutex::default(),
            post_game: Mutex::default(),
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

/// Your recent League and TFT games, from the League client's own match history.
#[tauri::command]
async fn get_match_history(state: State<'_, AppState>) -> Result<MatchHistory, String> {
    let creds = state.creds()?;
    let lcu = Lcu {
        http: &state.lcu_http,
        creds: &creds,
    };
    let puuid = history::my_puuid(&lcu).await?;
    let mut out = MatchHistory::default();
    match history::league_games(&lcu, &puuid, history::HISTORY_COUNT).await {
        Ok(games) => out.league = games,
        Err(e) => out.league_error = Some(e),
    }
    match history::tft_games(&lcu, &puuid, history::HISTORY_COUNT).await {
        Ok(games) => out.tft = games,
        Err(e) => out.tft_error = Some(e),
    }
    let data = history::GameData::load(&lcu, !out.league.is_empty(), !out.tft.is_empty()).await;
    out.league.iter_mut().for_each(|g| data.fill_league(g));
    out.tft.iter_mut().for_each(|g| data.fill_tft(g));
    let icons = (out.league.iter_mut().flat_map(history::league_icons_mut))
        .chain(out.tft.iter_mut().flat_map(history::tft_icons_mut));
    state.images.fill(&lcu, icons).await;
    Ok(out)
}

/// The summary of the game that just ended, if there is one.
#[tauri::command]
fn get_post_game(state: State<'_, AppState>) -> Option<PostGame> {
    state.post_game.lock().unwrap().last.clone()
}

#[tauri::command]
fn dismiss_post_game(state: State<'_, AppState>) {
    state.post_game.lock().unwrap().last = None;
}

/// Your newest game of one kind, or `None` if it can't be read.
async fn newest_game(lcu: &Lcu<'_>, tft: bool) -> Option<PostGame> {
    let puuid = history::my_puuid(lcu).await.ok()?;
    if tft {
        let game = history::tft_games(lcu, &puuid, 1)
            .await
            .ok()?
            .into_iter()
            .next()?;
        Some(PostGame::Tft(game))
    } else {
        let game = history::league_games(lcu, &puuid, 1)
            .await
            .ok()?
            .into_iter()
            .next()?;
        Some(PostGame::League(game))
    }
}

/// A game just started: remember your newest game so the next one can be spotted.
fn on_game_start(app: &AppHandle, tft: bool) {
    app.state::<AppState>().post_game.lock().unwrap().watching = Some((tft, None));
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<AppState>();
        let Ok(creds) = state.creds() else { return };
        let lcu = Lcu {
            http: &state.lcu_http,
            creds: &creds,
        };
        let before = newest_game(&lcu, tft)
            .await
            .map(|g| g.game_id().to_string());
        let mut post = state.post_game.lock().unwrap();
        if let Some((t, known)) = post.watching.as_mut()
            && *t == tft
        {
            *known = before;
        }
    });
}

/// A game just ended: wait for it to reach your match history, then send the summary.
/// A League game is usually there within a minute. A TFT game only arrives once the
/// whole lobby has finished, so that waits up to 30 minutes (League: 8 minutes).
fn on_game_end(app: &AppHandle) {
    let Some((tft, before)) = app
        .state::<AppState>()
        .post_game
        .lock()
        .unwrap()
        .watching
        .take()
    else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let tries = if tft { 120 } else { 32 };
        for _ in 0..tries {
            tokio::time::sleep(Duration::from_secs(15)).await;
            let state = app.state::<AppState>();
            let Ok(creds) = state.creds() else { continue };
            let lcu = Lcu {
                http: &state.lcu_http,
                creds: &creds,
            };
            let Some(mut game) = newest_game(&lcu, tft).await else {
                continue;
            };
            let played_at = match &game {
                PostGame::League(g) => g.played_at,
                PostGame::Tft(g) => g.played_at,
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            if !history::is_new_result(game.game_id(), played_at, before.as_deref(), now) {
                continue;
            }
            let data = history::GameData::load(&lcu, !tft, tft).await;
            match &mut game {
                PostGame::League(g) => {
                    data.fill_league(g);
                    state.images.fill(&lcu, history::league_icons_mut(g)).await;
                }
                PostGame::Tft(g) => {
                    data.fill_tft(g);
                    state.images.fill(&lcu, history::tft_icons_mut(g)).await;
                }
            }
            state.post_game.lock().unwrap().last = Some(game.clone());
            let _ = app.emit("post-game", game);
            return;
        }
    });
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
        portrait: state
            .images
            .link(&lcu, &champion.square_portrait_path)
            .await,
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
    let icons = ingame::card_items_mut(&mut card).map(|item| &mut item.icon);
    state.images.fill(&lcu, icons).await;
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

/// Links to client images (champion, rune, item, spell icons).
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
    let mut links = state
        .images
        .links(Some(&lcu), paths.into_iter().take(64), false)
        .await;
    links.retain(|_, link| !link.is_empty());
    Ok(links)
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

/// TFT item tiers and the augment list, from OP.GG (saved for 12 hours).
#[tauri::command]
async fn get_tft_tiers(
    app: AppHandle,
    state: State<'_, AppState>,
    refresh: bool,
) -> Result<TftTiers, String> {
    state.tft_tiers.tiers(&app, &state.opgg, refresh).await
}

/// The current top TFT comps from OP.GG (kept for an hour unless `refresh`).
#[tauri::command]
async fn get_tft_meta_comps(
    state: State<'_, AppState>,
    refresh: bool,
) -> Result<MetaComps, String> {
    state.tft_meta.comps(&state.opgg, refresh).await
}

/// Names, details and pictures of TFT units and items, for the in-game boxes.
/// Each list holds ids (`DA_Jhin19`) or plain names (`Jhin`).
#[tauri::command]
async fn get_tft_assets(
    state: State<'_, AppState>,
    units: Vec<String>,
    items: Vec<String>,
) -> Result<TftAssets, String> {
    let creds = state.creds.lock().unwrap().clone();
    Ok(state
        .tft_assets
        .assets(
            &state.opgg,
            &state.images,
            &state.lcu_http,
            creds,
            units,
            items,
        )
        .await)
}

/// Components and what each pair makes, with pictures, for the TFT items box.
#[tauri::command]
async fn get_tft_item_reference(state: State<'_, AppState>) -> Result<ItemReference, String> {
    let creds = state.creds.lock().unwrap().clone();
    state
        .tft_assets
        .item_reference(&state.opgg, &state.images, &state.lcu_http, creds)
        .await
}

/// Every ARAM: Mayhem augment (name, rarity, picture), for your own tier letters.
#[tauri::command]
async fn get_mayhem_augments(state: State<'_, AppState>) -> Result<Vec<MayhemAugment>, String> {
    let creds = state.creds.lock().unwrap().clone();
    let lcu = creds.as_ref().map(|creds| Lcu {
        http: &state.lcu_http,
        creds,
    });
    state.mayhem_augments.augments(lcu.as_ref()).await
}

/// Minimizes the box that asks to a small tab, or opens it back up.
/// A box can only change itself.
#[tauri::command]
fn set_box_minimized(app: AppHandle, window: WebviewWindow, minimized: bool) -> Result<(), String> {
    overlay::set_minimized(&app, &window, minimized).map_err(|e| e.to_string())
}

/// Whether the box that asks is minimized.
#[tauri::command]
fn get_box_minimized(window: WebviewWindow) -> bool {
    overlay::is_minimized(window.label())
}

// Async, because creating a window from a plain command can hang on Windows.
#[tauri::command]
async fn toggle_overlay(app: AppHandle) -> Result<bool, String> {
    toggle_overlay_window(&app).map_err(|e| e.to_string())
}

/// Turns move mode on or off. Returns whether it's on.
#[tauri::command]
async fn set_overlay_move_mode(app: AppHandle, enabled: bool) -> Result<bool, String> {
    set_move_mode(&app, enabled).map_err(|e| e.to_string())
}

/// Whether move mode is on, for an overlay window that just opened.
#[tauri::command]
fn get_overlay_move_mode() -> bool {
    overlay::moving()
}

/// Puts the overlay back at its default spot and size.
#[tauri::command]
fn reset_overlay_layout(app: AppHandle) -> Result<(), String> {
    overlay::reset(&app).map_err(|e| e.to_string())
}

/// The overlay windows that go with what the overlay shows now. ARAM: Mayhem
/// games add the augment box next to the build card.
fn overlay_labels(status: &LeagueStatus) -> &'static [&'static str] {
    match status.overlay {
        Some(OverlayContent::Comps) => &overlay::TFT_BOXES,
        Some(OverlayContent::Build) if status.game_mode.as_deref() == Some("KIWI") => {
            &overlay::MAYHEM_WINDOWS
        }
        Some(OverlayContent::Build) => &[overlay::BUILD],
        None => &[],
    }
}

fn current_labels(app: &AppHandle) -> &'static [&'static str] {
    overlay_labels(&app.state::<AppState>().status.lock().unwrap())
}

fn set_move_mode(app: &AppHandle, enabled: bool) -> tauri::Result<bool> {
    if enabled {
        overlay::start_moving(app, current_labels(app))
    } else {
        overlay::stop_moving(app)?;
        Ok(false)
    }
}

fn toggle_overlay_window(app: &AppHandle) -> tauri::Result<bool> {
    let any_visible = overlay::ALL.iter().any(|l| {
        app.get_webview_window(l)
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false)
    });
    let labels = current_labels(app);
    let show = !any_visible && !labels.is_empty();
    if show {
        for label in labels {
            let window = overlay::ensure(app, label)?;
            overlay::keep_on_screen(&window)?;
            window.show()?;
            // The build card lets clicks pass through to the game, so it never
            // steals input. Boxes take the mouse only over their own area.
            window.set_ignore_cursor_events(*label == overlay::BUILD)?;
        }
        app.emit("overlay-visibility", true)?;
    } else {
        hide_overlay(app)?;
    }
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
    overlay::stop_moving(app)?;
    let mut hid = false;
    for label in overlay::ALL {
        if let Some(window) = app.get_webview_window(label)
            && window.is_visible()?
        {
            window.hide()?;
            hid = true;
        }
    }
    if hid {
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
                let was_in_game = ingame::in_game_phase(current.phase.as_deref());
                let in_game = ingame::in_game_phase(status.phase.as_deref());
                if in_game && !was_in_game {
                    on_game_start(&app, status.game_mode.as_deref() == Some("TFT"));
                } else if was_in_game && !in_game && status.client_running {
                    on_game_end(&app);
                }
                *current = status.clone();
                (changed, content_changed)
            };
            if changed {
                // Hide when the overlay is turned off, or switches between comps
                // and build, so it never pops up with something unexpected.
                if content_changed {
                    let _ = hide_overlay(&app);
                    overlay::close_others(&app, overlay_labels(&status));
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
                    // Off the main thread, since these may create an overlay
                    // window, which can hang inside an event handler on Windows.
                    let app = app.clone();
                    let toggle = shortcut == &toggle_shortcut;
                    let toggle_move = shortcut == &move_shortcut;
                    tauri::async_runtime::spawn(async move {
                        if toggle {
                            let _ = toggle_overlay_window(&app);
                        } else if toggle_move {
                            let _ = set_move_mode(&app, !overlay::moving());
                        }
                    });
                })
                .build(),
        )
        .plugin(updater::plugin())
        .register_asynchronous_uri_scheme_protocol(images::SCHEME, |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                let creds = state.creds.lock().unwrap().clone();
                let response = state.images.serve(&state.lcu_http, creds, &request).await;
                responder.respond(response);
            });
        })
        .invoke_handler(tauri::generate_handler![
            get_league_status,
            toggle_overlay,
            set_overlay_move_mode,
            get_overlay_move_mode,
            reset_overlay_layout,
            get_champ_runes,
            get_item_build,
            get_game_build,
            get_owned_items,
            get_client_images,
            import_rune_page,
            import_item_set,
            get_match_history,
            get_post_game,
            dismiss_post_game,
            get_tft_recipes,
            get_tft_tiers,
            get_tft_meta_comps,
            get_tft_assets,
            get_tft_item_reference,
            get_mayhem_augments,
            set_box_minimized,
            get_box_minimized,
            updater::check_for_update,
            updater::install_update
        ])
        // Closing the main window quits the app, even while the hidden overlay exists.
        .on_window_event(|window, event| {
            // A TFT box was dragged or resized: remember where it is.
            if matches!(
                event,
                tauri::WindowEvent::Moved(_) | tauri::WindowEvent::Resized(_)
            ) && overlay::is_box(window.label())
                && let Some(w) = window.app_handle().get_webview_window(window.label())
            {
                overlay::box_changed(&w);
            }
            if window.label() == "main"
                && matches!(event, tauri::WindowEvent::CloseRequested { .. })
            {
                // Saves the overlay's spot if you quit while moving it.
                let _ = overlay::stop_moving(window.app_handle());
                window.app_handle().exit(0);
            }
        })
        .setup(|app| {
            start_league_watcher(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
