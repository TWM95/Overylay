//! Your own recent League and TFT games, and the summary shown after a game.
//!
//! Everything comes from the League client's own match history on this PC
//! (`/lol-match-history/...`), the same list you see in the client's profile
//! page. No Riot API key is needed, nothing is sent anywhere, and nothing is
//! saved to disk.
//!
//! Riot's rules: only **your** row is read and shown. Other players in a game
//! are never listed (ranked lobbies are anonymous), and there's no MMR or rank
//! estimate of any kind.

use crate::league::Lcu;
use futures_util::future::{join, join3};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// Games shorter than this are remakes.
const REMAKE_SECS: i64 = 300;
/// How many games of each kind the history tab shows.
pub const HISTORY_COUNT: usize = 20;

/// An item, champion, unit or trait with a name and an icon.
/// `icon` is a client image path here, and a picture link once it reaches the UI.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub name: String,
    pub icon: String,
}

/// One of your League games.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueGame {
    pub game_id: String,
    pub queue: String,
    /// Unix milliseconds when the game started.
    pub played_at: i64,
    pub duration_secs: i64,
    /// `"win"`, `"loss"` or `"remake"`.
    pub result: String,
    pub champion_id: i64,
    pub champion: Named,
    pub level: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    /// Minions plus jungle monsters.
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub vision: i64,
    /// Up to 7 items (the last is usually the trinket). Empty slots are left out.
    pub item_ids: Vec<i64>,
    pub items: Vec<Named>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TftUnit {
    pub api_name: String,
    pub name: String,
    pub icon: String,
    /// 1, 2 or 3 stars.
    pub stars: i64,
    pub rarity: i64,
    pub items: Vec<Named>,
    #[serde(skip)]
    pub item_api_names: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TftTrait {
    pub api_name: String,
    pub name: String,
    pub icon: String,
    pub units: i64,
    /// 0 inactive, 1 bronze, 2 silver, 3 gold (or unique), 4 prismatic.
    pub style: i64,
}

/// One of your TFT games.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TftGame {
    pub game_id: String,
    pub queue: String,
    /// Unix milliseconds, as the client gives it.
    pub played_at: i64,
    pub duration_secs: i64,
    /// 1 to 8 (1 to 4 in Double Up).
    pub placement: i64,
    pub level: i64,
    pub set_number: i64,
    pub units: Vec<TftUnit>,
    /// Active traits only, best first.
    pub traits: Vec<TftTrait>,
}

/// What the match history tab shows. Each side has its own error, so one
/// failing doesn't hide the other.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchHistory {
    pub league: Vec<LeagueGame>,
    pub tft: Vec<TftGame>,
    pub league_error: Option<String>,
    pub tft_error: Option<String>,
}

/// The summary shown once a game is over.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum PostGame {
    League(LeagueGame),
    Tft(TftGame),
}

impl PostGame {
    pub fn game_id(&self) -> &str {
        match self {
            PostGame::League(g) => &g.game_id,
            PostGame::Tft(g) => &g.game_id,
        }
    }
}

fn int(v: &Value, key: &str) -> i64 {
    match v.get(key) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
        Some(Value::String(s)) => s.parse().ok(),
        Some(Value::Bool(b)) => Some(*b as i64),
        _ => None,
    }
    .unwrap_or(0)
}

fn text(v: &Value, key: &str) -> String {
    match v.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

/// Friendly names for the queues people play most. Others fall back to the game mode.
pub fn queue_name(queue_id: i64, game_mode: &str) -> String {
    let name = match queue_id {
        400 => "Normal Draft",
        420 => "Ranked Solo/Duo",
        430 => "Normal Blind",
        440 => "Ranked Flex",
        450 => "ARAM",
        480 | 490 => "Quickplay",
        700 => "Clash",
        830 | 840 | 850 | 870 | 880 | 890 => "Co-op vs AI",
        900 | 1010 => "ARURF",
        1300 => "Nexus Blitz",
        1700 | 1710 => "Arena",
        1900 => "URF",
        1090 => "TFT Normal",
        1100 => "TFT Ranked",
        1130 => "TFT Hyper Roll",
        1160 => "TFT Double Up",
        1210 => "TFT Choncc's Treasure",
        1220 => "TFT Revival",
        _ => "",
    };
    if !name.is_empty() {
        return name.to_string();
    }
    match game_mode {
        "CLASSIC" => "Summoner's Rift".into(),
        "TFT" => "TFT".into(),
        "" => "Custom".into(),
        other => {
            let mut s = other.to_ascii_lowercase();
            if let Some(f) = s.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            s
        }
    }
}

/// Picks your participant from a League game: by puuid, or the only one listed.
fn my_participant<'a>(game: &'a Value, puuid: &str) -> Option<&'a Value> {
    let participants = game.get("participants")?.as_array()?;
    if participants.len() == 1 {
        return participants.first();
    }
    let identities = game.get("participantIdentities")?.as_array()?;
    let id = identities.iter().find_map(|i| {
        let player = i.get("player")?;
        (!puuid.is_empty() && player.get("puuid")?.as_str()? == puuid)
            .then(|| i.get("participantId")?.as_i64())
            .flatten()
    })?;
    participants
        .iter()
        .find(|p| p.get("participantId").and_then(Value::as_i64) == Some(id))
}

/// Reads one game from `/lol-match-history/v1/products/lol/.../matches`.
pub fn parse_league_game(game: &Value, puuid: &str) -> Option<LeagueGame> {
    let me = my_participant(game, puuid)?;
    let stats = me.get("stats")?;
    let duration_secs = int(game, "gameDuration");
    // Some older entries give the duration in milliseconds.
    let duration_secs = if duration_secs > 100_000 {
        duration_secs / 1000
    } else {
        duration_secs
    };
    let result = if duration_secs > 0 && duration_secs < REMAKE_SECS
        || stats
            .get("gameEndedInEarlySurrender")
            .and_then(Value::as_bool)
            == Some(true)
    {
        "remake"
    } else if stats.get("win").and_then(Value::as_bool) == Some(true) {
        "win"
    } else {
        "loss"
    };
    let item_ids = (0..7)
        .map(|i| int(stats, &format!("item{i}")))
        .filter(|id| *id > 0)
        .collect();
    Some(LeagueGame {
        game_id: text(game, "gameId"),
        queue: queue_name(int(game, "queueId"), &text(game, "gameMode")),
        played_at: int(game, "gameCreation"),
        duration_secs,
        result: result.into(),
        champion_id: int(me, "championId"),
        level: int(stats, "champLevel"),
        kills: int(stats, "kills"),
        deaths: int(stats, "deaths"),
        assists: int(stats, "assists"),
        cs: int(stats, "totalMinionsKilled") + int(stats, "neutralMinionsKilled"),
        gold: int(stats, "goldEarned"),
        damage: int(stats, "totalDamageDealtToChampions"),
        vision: int(stats, "visionScore"),
        item_ids,
        ..Default::default()
    })
}

/// Reads the League list. It's `{games: {games: [...]}}`, newest first.
pub fn parse_league_list(raw: &Value, puuid: &str) -> Vec<LeagueGame> {
    let games = raw
        .get("games")
        .and_then(|g| g.get("games").or(Some(g)))
        .and_then(Value::as_array);
    let mut out: Vec<LeagueGame> = games
        .into_iter()
        .flatten()
        .filter_map(|g| parse_league_game(g, puuid))
        .collect();
    out.sort_by_key(|g| std::cmp::Reverse(g.played_at));
    out
}

/// Turns `TFT13_Jinx` or `TFT_Item_InfinityEdge` into `Jinx` or `Infinity Edge`,
/// for when the client's game data has no name for it.
pub fn pretty_api_name(api: &str) -> String {
    let last = api.rsplit('_').next().unwrap_or(api);
    let mut out = String::new();
    for (i, c) in last.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() && !out.ends_with(' ') {
            let prev = last.chars().nth(i - 1).unwrap_or(' ');
            if prev.is_ascii_lowercase() {
                out.push(' ');
            }
        }
        out.push(c);
    }
    out
}

/// Reads one TFT game: your row only, from `participants`.
pub fn parse_tft_game(entry: &Value, puuid: &str) -> Option<TftGame> {
    // The client wraps each game as `{json: {...}, metadata: {...}}`.
    let game = entry.get("json").unwrap_or(entry);
    let participants = game.get("participants")?.as_array()?;
    let me = participants
        .iter()
        .find(|p| !puuid.is_empty() && p.get("puuid").and_then(Value::as_str) == Some(puuid))
        .or_else(|| (participants.len() == 1).then(|| &participants[0]))?;

    let units = me
        .get("units")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|u| {
            let api_name = text(u, "character_id");
            let item_api_names: Vec<String> = u
                .get("itemNames")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect();
            TftUnit {
                name: pretty_api_name(&api_name),
                api_name,
                stars: int(u, "tier").clamp(1, 4),
                rarity: int(u, "rarity"),
                items: item_api_names
                    .iter()
                    .map(|n| Named {
                        name: pretty_api_name(n),
                        icon: String::new(),
                    })
                    .collect(),
                item_api_names,
                ..Default::default()
            }
        })
        .filter(|u| !u.api_name.is_empty())
        .collect();

    let mut traits: Vec<TftTrait> = me
        .get("traits")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|t| {
            let api_name = text(t, "name");
            TftTrait {
                name: pretty_api_name(&api_name),
                api_name,
                units: int(t, "num_units"),
                style: int(t, "style"),
                ..Default::default()
            }
        })
        .filter(|t| t.style > 0)
        .collect();
    traits.sort_by_key(|t| (std::cmp::Reverse(t.style), std::cmp::Reverse(t.units)));

    let game_id = {
        let id = text(game, "game_id");
        if id.is_empty() {
            entry
                .get("metadata")
                .map(|m| text(m, "match_id"))
                .unwrap_or_default()
        } else {
            id
        }
    };

    Some(TftGame {
        game_id,
        queue: queue_name(int(game, "queue_id"), "TFT"),
        played_at: int(game, "game_datetime"),
        duration_secs: int(game, "game_length"),
        placement: int(me, "placement"),
        level: int(me, "level"),
        set_number: int(game, "tft_set_number"),
        units,
        traits,
    })
}

/// Reads the TFT list, `{games: [...]}`, newest first.
pub fn parse_tft_list(raw: &Value, puuid: &str) -> Vec<TftGame> {
    let mut out: Vec<TftGame> = raw
        .get("games")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|g| parse_tft_game(g, puuid))
        .collect();
    out.sort_by_key(|g| std::cmp::Reverse(g.played_at));
    out
}

pub async fn my_puuid(lcu: &Lcu<'_>) -> Result<String, String> {
    let me = lcu.get("/lol-summoner/v1/current-summoner").await?;
    me.get("puuid")
        .and_then(Value::as_str)
        .filter(|p| !p.is_empty())
        .map(String::from)
        .ok_or_else(|| "You're not signed in to the League client yet.".into())
}

/// Your recent League games, newest first (names and icons not filled in yet).
pub async fn league_games(
    lcu: &Lcu<'_>,
    puuid: &str,
    count: usize,
) -> Result<Vec<LeagueGame>, String> {
    let raw = lcu
        .get(&format!(
            "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex={}",
            count.saturating_sub(1)
        ))
        .await?;
    let mut games = parse_league_list(&raw, puuid);
    games.truncate(count);
    Ok(games)
}

/// Your recent TFT games, newest first (names and icons not filled in yet).
pub async fn tft_games(lcu: &Lcu<'_>, puuid: &str, count: usize) -> Result<Vec<TftGame>, String> {
    let raw = lcu
        .get(&format!(
            "/lol-match-history/v1/products/tft/{puuid}/matches?begin=0&count={count}"
        ))
        .await?;
    let mut games = parse_tft_list(&raw, puuid);
    games.truncate(count);
    Ok(games)
}

/// Names and icon paths from the client's game data, for filling in games.
#[derive(Default)]
pub struct GameData {
    pub champions: HashMap<i64, Named>,
    pub items: HashMap<i64, Named>,
    pub tft_units: HashMap<String, Named>,
    pub tft_traits: HashMap<String, Named>,
    pub tft_items: HashMap<String, Named>,
}

fn named(v: &Value, name_keys: &[&str], icon_keys: &[&str]) -> Named {
    let first = |keys: &[&str]| {
        keys.iter()
            .map(|k| text(v, k))
            .find(|s| !s.is_empty())
            .unwrap_or_default()
    };
    Named {
        name: first(name_keys),
        icon: first(icon_keys),
    }
}

/// `champion-summary.json` or `items.json`: `[{id, name, ...}]`.
pub fn parse_by_id(raw: &Value, icon_key: &str) -> HashMap<i64, Named> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| Some((v.get("id")?.as_i64()?, named(v, &["name"], &[icon_key]))))
        .collect()
}

/// `tftchampions.json`: `[{character_record: {character_id, display_name, squareIconPath}}]`.
pub fn parse_tft_units(raw: &Value) -> HashMap<String, Named> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let r = v.get("character_record").unwrap_or(v);
            let id = text(r, "character_id");
            (!id.is_empty()).then(|| {
                (
                    id,
                    named(
                        r,
                        &["display_name", "name"],
                        &["squareIconPath", "squareSplashIconPath"],
                    ),
                )
            })
        })
        .collect()
}

/// `tfttraits.json`: `[{trait_id, display_name, icon_path}]`.
pub fn parse_tft_traits(raw: &Value) -> HashMap<String, Named> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = text(v, "trait_id");
            (!id.is_empty()).then(|| (id, named(v, &["display_name", "name"], &["icon_path"])))
        })
        .collect()
}

/// `tftitems.json`: `[{nameId, name, squareIconPath}]`.
pub fn parse_tft_items(raw: &Value) -> HashMap<String, Named> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = text(v, "nameId");
            (!id.is_empty()).then(|| (id, named(v, &["name"], &["squareIconPath"])))
        })
        .collect()
}

impl GameData {
    /// Loads what it can. Anything missing just means plainer names and no icons.
    pub async fn load(lcu: &Lcu<'_>, league: bool, tft: bool) -> Self {
        let get = |path: &'static str| async move {
            lcu.get(&format!("/lol-game-data/assets/v1/{path}"))
                .await
                .unwrap_or(Value::Null)
        };
        // Ask for every file at once rather than one after another.
        let league_files = async {
            if !league {
                return (Value::Null, Value::Null);
            }
            join(get("champion-summary.json"), get("items.json")).await
        };
        let tft_files = async {
            if !tft {
                return (Value::Null, Value::Null, Value::Null);
            }
            join3(
                get("tftchampions.json"),
                get("tfttraits.json"),
                get("tftitems.json"),
            )
            .await
        };
        let ((champions, items), (units, traits, tft_items)) = join(league_files, tft_files).await;
        GameData {
            champions: parse_by_id(&champions, "squarePortraitPath"),
            items: parse_by_id(&items, "iconPath"),
            tft_units: parse_tft_units(&units),
            tft_traits: parse_tft_traits(&traits),
            tft_items: parse_tft_items(&tft_items),
        }
    }

    pub fn fill_league(&self, game: &mut LeagueGame) {
        game.champion = self
            .champions
            .get(&game.champion_id)
            .cloned()
            .unwrap_or_else(|| Named {
                name: format!("Champion {}", game.champion_id),
                icon: String::new(),
            });
        game.items = game
            .item_ids
            .iter()
            .map(|id| {
                self.items.get(id).cloned().unwrap_or_else(|| Named {
                    name: format!("Item {id}"),
                    icon: String::new(),
                })
            })
            .collect();
    }

    pub fn fill_tft(&self, game: &mut TftGame) {
        let better = |found: Option<&Named>, fallback: &str| match found {
            Some(n) if !n.name.is_empty() => n.clone(),
            Some(n) => Named {
                name: fallback.to_string(),
                icon: n.icon.clone(),
            },
            None => Named {
                name: fallback.to_string(),
                icon: String::new(),
            },
        };
        for unit in &mut game.units {
            let n = better(self.tft_units.get(&unit.api_name), &unit.name);
            unit.name = n.name;
            unit.icon = n.icon;
            unit.items = unit
                .item_api_names
                .iter()
                .map(|api| better(self.tft_items.get(api), &pretty_api_name(api)))
                .collect();
        }
        for t in &mut game.traits {
            let n = better(self.tft_traits.get(&t.api_name), &t.name);
            t.name = n.name;
            t.icon = n.icon;
        }
    }
}

/// Every icon path in a League game, so the caller can swap them for picture links.
pub fn league_icons_mut(game: &mut LeagueGame) -> impl Iterator<Item = &mut String> {
    std::iter::once(&mut game.champion.icon).chain(game.items.iter_mut().map(|i| &mut i.icon))
}

/// Every icon path in a TFT game.
pub fn tft_icons_mut(game: &mut TftGame) -> impl Iterator<Item = &mut String> {
    game.units
        .iter_mut()
        .flat_map(|u| std::iter::once(&mut u.icon).chain(u.items.iter_mut().map(|i| &mut i.icon)))
        .chain(game.traits.iter_mut().map(|t| &mut t.icon))
}

/// After a game, the newest game counts as "the one that just ended" only if
/// it wasn't already the newest before the game started. If the app missed the
/// start (opened mid-game), it falls back to a game that started in the last 2 hours.
pub fn is_new_result(
    newest_id: &str,
    played_at_ms: i64,
    known_before: Option<&str>,
    now_ms: i64,
) -> bool {
    if newest_id.is_empty() {
        return false;
    }
    match known_before {
        Some(before) => before != newest_id,
        None => played_at_ms > 0 && now_ms - played_at_ms < 2 * 60 * 60 * 1000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn league_list() -> Value {
        json!({
            "accountId": 1,
            "games": {
                "gameCount": 2,
                "games": [
                    {
                        "gameId": 111, "gameCreation": 1000, "gameDuration": 1800,
                        "gameMode": "CLASSIC", "queueId": 420,
                        "participants": [{
                            "participantId": 1, "championId": 222,
                            "stats": {
                                "kills": 7, "deaths": 2, "assists": 9, "win": true,
                                "totalMinionsKilled": 180, "neutralMinionsKilled": 12,
                                "champLevel": 16, "goldEarned": 12000,
                                "totalDamageDealtToChampions": 25000, "visionScore": 20,
                                "item0": 3031, "item1": 0, "item2": 3006, "item6": 3363
                            }
                        }],
                        "participantIdentities": [{"participantId": 1, "player": {"puuid": "me"}}]
                    },
                    {
                        "gameId": 112, "gameCreation": 5000, "gameDuration": 200,
                        "gameMode": "ARAM", "queueId": 450,
                        "participants": [{
                            "participantId": 3, "championId": 1,
                            "stats": {"kills": 0, "deaths": 0, "assists": 0, "win": true}
                        }]
                    }
                ]
            }
        })
    }

    #[test]
    fn reads_league_games_newest_first() {
        let games = parse_league_list(&league_list(), "me");
        assert_eq!(games.len(), 2);
        assert_eq!(games[0].game_id, "112");
        assert_eq!(games[0].result, "remake");
        assert_eq!(games[0].queue, "ARAM");
        let g = &games[1];
        assert_eq!(g.result, "win");
        assert_eq!(g.queue, "Ranked Solo/Duo");
        assert_eq!((g.kills, g.deaths, g.assists), (7, 2, 9));
        assert_eq!(g.cs, 192);
        assert_eq!(g.item_ids, vec![3031, 3006, 3363]);
        assert_eq!(g.champion_id, 222);
    }

    #[test]
    fn picks_my_row_from_a_full_game() {
        let game = json!({
            "gameId": 9, "gameDuration": 1500,
            "participants": [
                {"participantId": 1, "championId": 10, "stats": {"kills": 1, "win": false}},
                {"participantId": 2, "championId": 20, "stats": {"kills": 5, "win": true}}
            ],
            "participantIdentities": [
                {"participantId": 1, "player": {"puuid": "someone"}},
                {"participantId": 2, "player": {"puuid": "me"}}
            ]
        });
        let g = parse_league_game(&game, "me").unwrap();
        assert_eq!(g.champion_id, 20);
        assert_eq!(g.result, "win");
        // Without knowing who you are, it doesn't guess.
        assert!(parse_league_game(&game, "").is_none());
    }

    fn tft_list() -> Value {
        json!({
            "active_puuid": "me",
            "games": [{
                "metadata": {"match_id": "NA1_555"},
                "json": {
                    "game_datetime": 1700000000000i64, "game_length": 2100.5,
                    "queue_id": 1100, "tft_set_number": 13,
                    "participants": [
                        {"puuid": "other", "placement": 1, "units": [], "traits": []},
                        {
                            "puuid": "me", "placement": 3, "level": 8,
                            "traits": [
                                {"name": "TFT13_Sniper", "num_units": 2, "style": 1},
                                {"name": "TFT13_Rebel", "num_units": 1, "style": 0},
                                {"name": "TFT13_Sorcerer", "num_units": 6, "style": 3}
                            ],
                            "units": [{
                                "character_id": "TFT13_Jinx", "tier": 2, "rarity": 4,
                                "itemNames": ["TFT_Item_InfinityEdge", "TFT_Item_GuinsoosRageblade"]
                            }]
                        }
                    ]
                }
            }]
        })
    }

    #[test]
    fn reads_only_my_tft_row() {
        let games = parse_tft_list(&tft_list(), "me");
        assert_eq!(games.len(), 1);
        let g = &games[0];
        assert_eq!(g.game_id, "NA1_555");
        assert_eq!(g.placement, 3);
        assert_eq!(g.level, 8);
        assert_eq!(g.queue, "TFT Ranked");
        assert_eq!(g.duration_secs, 2100);
        assert_eq!(g.units[0].name, "Jinx");
        assert_eq!(g.units[0].stars, 2);
        assert_eq!(g.units[0].items[0].name, "Infinity Edge");
        // Inactive traits are dropped, best first.
        let traits: Vec<_> = g.traits.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(traits, ["Sorcerer", "Sniper"]);
    }

    #[test]
    fn fills_names_from_game_data() {
        let mut g = parse_tft_list(&tft_list(), "me").remove(0);
        let data = GameData {
            tft_units: parse_tft_units(&json!([{"character_record": {
                "character_id": "TFT13_Jinx", "display_name": "Jinx!", "squareIconPath": "/lol-game-data/assets/jinx.png"
            }}])),
            tft_items: parse_tft_items(
                &json!([{"nameId": "TFT_Item_InfinityEdge", "name": "IE", "squareIconPath": "/x.png"}]),
            ),
            ..Default::default()
        };
        data.fill_tft(&mut g);
        assert_eq!(g.units[0].name, "Jinx!");
        assert_eq!(g.units[0].icon, "/lol-game-data/assets/jinx.png");
        assert_eq!(g.units[0].items[0].name, "IE");
        assert_eq!(g.units[0].items[1].name, "Guinsoos Rageblade");
    }

    #[test]
    fn pretty_names() {
        assert_eq!(pretty_api_name("TFT13_Jinx"), "Jinx");
        assert_eq!(pretty_api_name("TFT_Item_InfinityEdge"), "Infinity Edge");
        assert_eq!(pretty_api_name("TFT13_JayceSummon"), "Jayce Summon");
        assert_eq!(pretty_api_name("Plain"), "Plain");
    }

    #[test]
    fn new_result_detection() {
        let now = 10 * 60 * 60 * 1000;
        assert!(is_new_result("2", 0, Some("1"), now));
        assert!(!is_new_result("1", now, Some("1"), now));
        assert!(!is_new_result("", now, None, now));
        assert!(is_new_result("2", now - 30 * 60 * 1000, None, now));
        assert!(!is_new_result("2", now - 3 * 60 * 60 * 1000, None, now));
    }

    #[test]
    fn queue_names() {
        assert_eq!(queue_name(420, "CLASSIC"), "Ranked Solo/Duo");
        assert_eq!(queue_name(99999, "CLASSIC"), "Summoner's Rift");
        assert_eq!(queue_name(99999, "ONEFORALL"), "Oneforall");
    }
}
