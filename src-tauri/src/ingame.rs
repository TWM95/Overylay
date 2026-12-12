//! The League build card shown in the overlay during a game.
//!
//! The champion comes from champ select when the app saw it (remembered in
//! memory only), or from the client's game session if the app was started
//! mid-game. The items are the same OP.GG build as the champ select helper.
//!
//! "Already bought" ticks come from Riot's Live Client Data API, which the game
//! itself serves on `https://127.0.0.1:2999` for tools like this one. Only your
//! own inventory is read, which is what you can already see on screen. It is the
//! same pinned connection as the League client (Riot's local root, 127.0.0.1 only).

use crate::league::Lcu;
use crate::opgg::{ItemBuild, ItemSet};
use serde::Serialize;
use serde_json::Value;

const LIVE_CLIENT: &str = "https://127.0.0.1:2999/liveclientdata";

/// The champion you locked in champ select, kept until the game is over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RememberedPick {
    pub champion_id: i64,
    pub position: String,
    pub game_mode: String,
}

/// Phases where a game is loading or running.
pub fn in_game_phase(phase: Option<&str>) -> bool {
    matches!(phase, Some("GameStart" | "InProgress" | "Reconnect"))
}

/// Phases where the pick from champ select still belongs to the current game.
pub fn keeps_pick(phase: Option<&str>) -> bool {
    in_game_phase(phase)
        || matches!(
            phase,
            Some("ChampSelect" | "WaitingForStats" | "PreEndOfGame" | "EndOfGame")
        )
}

/// One item on the card, with its icon as a picture link (or empty if missing).
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardItem {
    pub id: i64,
    pub name: String,
    pub icon: String,
}

/// Everything the overlay needs to draw the build. Pictures are app-only links
/// (images.rs), so the overlay window never talks to the client or the internet itself.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildCard {
    pub champion: String,
    pub portrait: String,
    /// `top`, `jungle`, `middle`, `bottom`, `utility`, or empty.
    pub position: String,
    pub game_mode: String,
    pub starter: Vec<CardItem>,
    pub core: Vec<CardItem>,
    pub boots: Vec<CardItem>,
    pub later: Vec<CardItem>,
    pub skill_priority: Vec<String>,
    pub games: Option<i64>,
    pub win_rate: Option<f64>,
    /// Why there are no items, e.g. online builds are off.
    pub note: Option<String>,
    /// True when OP.GG couldn't be reached, so it's worth asking again soon.
    pub retry: bool,
}

fn items(set: Option<&ItemSet>) -> Vec<CardItem> {
    set.map(|s| {
        s.ids
            .iter()
            .enumerate()
            .map(|(i, id)| CardItem {
                id: *id,
                name: s
                    .names
                    .get(i)
                    .filter(|n| !n.is_empty())
                    .cloned()
                    .unwrap_or_else(|| format!("Item {id}")),
                // Filled in with the image later.
                icon: s.icons.get(i).cloned().unwrap_or_default(),
            })
            .collect()
    })
    .unwrap_or_default()
}

/// Lays out an OP.GG build as card rows. Icons are still client paths here.
pub fn card_rows(card: &mut BuildCard, build: &ItemBuild) {
    card.starter = items(build.starter.as_ref());
    card.core = items(build.core.as_ref());
    card.boots = items(build.boots.as_ref());
    // The first item of each popular later pick, without repeats.
    let mut later: Vec<CardItem> = Vec::new();
    for set in &build.situational {
        if let Some(item) = items(Some(set)).into_iter().next()
            && !later.iter().any(|i| i.id == item.id)
            && !card.core.iter().any(|i| i.id == item.id)
        {
            later.push(item);
        }
    }
    later.truncate(6);
    card.later = later;
    card.skill_priority = build.skill_priority.clone();
    card.games = build.games;
    card.win_rate = build.win_rate;
}

/// All the card's items, to fill in their icons.
pub fn card_items_mut(card: &mut BuildCard) -> impl Iterator<Item = &mut CardItem> {
    card.starter
        .iter_mut()
        .chain(card.core.iter_mut())
        .chain(card.boots.iter_mut())
        .chain(card.later.iter_mut())
}

/// Finds your champion and position in `/lol-gameflow/v1/session`, for when
/// the app wasn't running during champ select.
pub fn pick_from_gameflow(session: &Value, puuid: &str) -> Option<(i64, String)> {
    if puuid.is_empty() {
        return None;
    }
    let data = session.get("gameData")?;
    let mut players = ["teamOne", "teamTwo", "playerChampionSelections"]
        .iter()
        .filter_map(|k| data.get(*k).and_then(Value::as_array))
        .flatten();
    let me = players.find(|p| {
        p.get("puuid").and_then(Value::as_str) == Some(puuid)
            && p.get("championId").and_then(Value::as_i64).unwrap_or(0) > 0
    })?;
    let champion_id = me.get("championId")?.as_i64()?;
    let position = me
        .get("selectedPosition")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_ascii_lowercase();
    let position = match position.as_str() {
        "top" | "jungle" | "middle" | "bottom" | "utility" => position,
        _ => String::new(),
    };
    Some((champion_id, position))
}

pub async fn fetch_game_pick(lcu: &Lcu<'_>) -> Option<(i64, String)> {
    let me = lcu.get("/lol-summoner/v1/current-summoner").await.ok()?;
    let puuid = me.get("puuid")?.as_str()?.to_string();
    let session = lcu.get("/lol-gameflow/v1/session").await.ok()?;
    pick_from_gameflow(&session, &puuid)
}

/// Your item IDs from the Live Client Data API's `activeplayername` and `playerlist`.
pub fn owned_from_playerlist(active_name: &Value, players: &Value) -> Vec<i64> {
    let Some(name) = active_name.as_str().filter(|n| !n.is_empty()) else {
        return Vec::new();
    };
    let field = |p: &Value, k: &str| p.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    let me = players.as_array().into_iter().flatten().find(|p| {
        let riot_id = format!(
            "{}#{}",
            field(p, "riotIdGameName"),
            field(p, "riotIdTagLine")
        );
        field(p, "riotId") == name || field(p, "summonerName") == name || riot_id == name
    });
    me.and_then(|p| p.get("items"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|i| i.get("itemID").and_then(Value::as_i64))
        .collect()
}

/// Your current items, read from the game (only works while a game is running).
pub async fn owned_items(http: &reqwest::Client) -> Result<Vec<i64>, String> {
    let get = |path: &'static str| async move {
        http.get(format!("{LIVE_CLIENT}{path}"))
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("The game isn't answering yet: {e}"))?
            .json::<Value>()
            .await
            .map_err(|e| format!("Unexpected game response: {e}"))
    };
    let name = get("/activeplayername").await?;
    let players = get("/playerlist").await?;
    Ok(owned_from_playerlist(&name, &players))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn set(ids: &[i64], names: &[&str]) -> ItemSet {
        ItemSet {
            ids: ids.to_vec(),
            names: names.iter().map(|s| s.to_string()).collect(),
            icons: ids
                .iter()
                .map(|id| format!("/lol-game-data/assets/{id}.png"))
                .collect(),
            games: 10,
            win_rate: Some(0.5),
        }
    }

    #[test]
    fn phases() {
        assert!(in_game_phase(Some("InProgress")));
        assert!(in_game_phase(Some("GameStart")));
        assert!(!in_game_phase(Some("ChampSelect")));
        assert!(!in_game_phase(None));
        assert!(keeps_pick(Some("ChampSelect")));
        assert!(keeps_pick(Some("EndOfGame")));
        assert!(!keeps_pick(Some("Lobby")));
        assert!(!keeps_pick(Some("None")));
    }

    #[test]
    fn lays_out_the_build() {
        let build = ItemBuild {
            starter: Some(set(&[1055, 2003], &["Doran's Blade", "Health Potion"])),
            core: Some(set(&[3031, 3094], &["Infinity Edge", ""])),
            boots: Some(set(&[3006], &["Berserker's Greaves"])),
            situational: vec![
                set(&[3036], &["Lord Dominik's Regards"]),
                set(&[3036], &["Lord Dominik's Regards"]),
                set(&[3031], &["Infinity Edge"]),
                set(&[3072, 3026], &["Bloodthirster", "Guardian Angel"]),
            ],
            skill_priority: vec!["Q".into(), "W".into(), "E".into()],
            win_rate: Some(0.51),
            games: Some(1000),
        };
        let mut card = BuildCard::default();
        card_rows(&mut card, &build);
        assert_eq!(card.starter.len(), 2);
        assert_eq!(card.core[1].name, "Item 3094");
        assert_eq!(card.boots[0].icon, "/lol-game-data/assets/3006.png");
        // Repeats and core items are left out of "later".
        let later: Vec<i64> = card.later.iter().map(|i| i.id).collect();
        assert_eq!(later, vec![3036, 3072]);
        assert_eq!(card.skill_priority, vec!["Q", "W", "E"]);
        assert_eq!(card_items_mut(&mut card).count(), 7);
    }

    #[test]
    fn finds_me_in_the_game_session() {
        let session = json!({
            "phase": "InProgress",
            "gameData": {
                "teamOne": [
                    {"puuid": "someone", "championId": 1, "selectedPosition": "TOP"},
                    {"puuid": "me", "championId": 222, "selectedPosition": "BOTTOM"}
                ],
                "teamTwo": [{"puuid": "other", "championId": 3}]
            }
        });
        assert_eq!(
            pick_from_gameflow(&session, "me"),
            Some((222, "bottom".to_string()))
        );
        assert_eq!(pick_from_gameflow(&session, "nobody"), None);
        assert_eq!(pick_from_gameflow(&session, ""), None);
    }

    #[test]
    fn falls_back_to_champion_selections_without_a_position() {
        let session = json!({
            "gameData": {
                "teamOne": [{"puuid": "me", "championId": 0, "selectedPosition": "NONE"}],
                "playerChampionSelections": [{"puuid": "me", "championId": 157}]
            }
        });
        assert_eq!(
            pick_from_gameflow(&session, "me"),
            Some((157, String::new()))
        );
    }

    #[test]
    fn reads_my_items_only() {
        let players = json!([
            {"riotId": "Enemy#NA1", "items": [{"itemID": 3157}]},
            {"riotIdGameName": "Me", "riotIdTagLine": "EUW", "summonerName": "",
             "items": [{"itemID": 1055}, {"itemID": 3006, "count": 1}]}
        ]);
        assert_eq!(
            owned_from_playerlist(&json!("Me#EUW"), &players),
            vec![1055, 3006]
        );
        assert_eq!(
            owned_from_playerlist(&json!("Enemy#NA1"), &players),
            vec![3157]
        );
        assert!(owned_from_playerlist(&json!(""), &players).is_empty());
        assert!(owned_from_playerlist(&json!("Me#EUW"), &json!({})).is_empty());
    }
}
