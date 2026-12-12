//! TFT meta comps: the current top team comps from OP.GG's public MCP server.
//!
//! Two OP.GG tools are used, through the same [`OpggClient`] as League builds:
//!
//! - `tft_list_meta_decks`: the top comps with units, carry items, active
//!   traits, difficulty, the level to roll at, and stats (average placement,
//!   top 4 rate, how often it's played).
//! - `tft_list_item_combinations`: the current set's item list, used only to
//!   turn item ids (`DA_InfinityEdge`) and trait ids into readable names.
//!
//! Nothing about the player is sent. These are static guides that the player
//! browses in the main window and may copy into their own comps; nothing here
//! looks at a live game. Comp stats (placement, top 4) are allowed by Riot's
//! TFT policy; this module has no Legend or augment win rates.
//!
//! Answers are kept in memory for an hour.

use crate::opgg::OpggClient;
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::sync::Mutex;

const CACHE_FOR: Duration = Duration::from_secs(60 * 60);

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaComps {
    /// TFT set number, e.g. 19, when OP.GG says.
    pub set_number: Option<u32>,
    /// Patch, e.g. "19.1c", when OP.GG says.
    pub patch: Option<String>,
    /// When OP.GG last updated its stats (ISO 8601), if given.
    pub stats_updated: Option<String>,
    /// How many games the stats are based on, if given.
    pub games: Option<i64>,
    pub comps: Vec<MetaComp>,
    /// Unix seconds when Overylay fetched this.
    pub fetched_at: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaComp {
    pub id: String,
    pub name: String,
    /// OP.GG's tier: "OP", "S", "A", "B", "C" or "".
    pub tier: String,
    /// "Easy", "Medium" or "Hard", when OP.GG says.
    pub difficulty: Option<String>,
    /// Level to slow-roll (reroll) at, e.g. 6 or 7. None for a normal leveling comp.
    pub roll_level: Option<u32>,
    pub avg_placement: Option<f64>,
    /// 0 to 1.
    pub top4_rate: Option<f64>,
    /// 0 to 1: share of all boards that ended as this comp.
    pub pick_rate: Option<f64>,
    /// Number of games the stats come from.
    pub games: Option<i64>,
    /// Carries first (most important first), then the rest in OP.GG's order.
    pub units: Vec<MetaUnit>,
    /// Active traits only, strongest first.
    pub traits: Vec<MetaTrait>,
    /// What the board usually looks like earlier in the game.
    pub stages: Vec<MetaStage>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaUnit {
    /// OP.GG's (and the game's) id, e.g. `DA_Jhin19`.
    pub api_name: String,
    pub name: String,
    pub items: Vec<String>,
    /// Item ids, e.g. `DA_InfinityEdge`, in the same order as `items`.
    pub item_ids: Vec<String>,
    /// OP.GG marks the units the comp is built around.
    pub carry: bool,
    /// Star level the comp aims for (2 or 3), when given.
    pub stars: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaTrait {
    pub name: String,
    /// How many units of this trait the final board has.
    pub count: u32,
    /// 1 bronze, 2 silver, 3 gold, 4 gold (one-unit traits), 5 prismatic.
    pub style: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetaStage {
    /// "Early" or "Mid".
    pub label: String,
    pub level: Option<u32>,
    pub units: Vec<String>,
    /// Unit ids, in the same order as `units`.
    pub unit_ids: Vec<String>,
}

/// Readable names for the current set, from `tft_list_item_combinations`.
#[derive(Default)]
struct Names {
    items: HashMap<String, String>,
    /// Lowercased trait stem (`virtuosos`, `classical`) → display name.
    traits: HashMap<String, String>,
    set_number: Option<u32>,
    patch: Option<String>,
}

pub struct TftMetaClient {
    cache: Mutex<Option<(Instant, MetaComps)>>,
}

impl TftMetaClient {
    pub fn new() -> Self {
        Self {
            cache: Mutex::new(None),
        }
    }

    /// The current meta comps. Uses the copy from the last hour unless `refresh`.
    pub async fn comps(&self, opgg: &OpggClient, refresh: bool) -> Result<MetaComps, String> {
        // One caller at a time, so a double click fetches once.
        let mut cache = self.cache.lock().await;
        if !refresh
            && let Some((at, comps)) = cache.as_ref()
            && at.elapsed() < CACHE_FOR
        {
            return Ok(comps.clone());
        }

        let decks = opgg.call_tool("tft_list_meta_decks", json!({})).await?;
        // Names are nice to have. Without them we fall back to tidied-up ids.
        let names = match opgg
            .call_tool("tft_list_item_combinations", json!({ "lang": "en_US" }))
            .await
        {
            Ok(v) => names_from(&v),
            Err(e) => {
                eprintln!("Couldn't get TFT item names from OP.GG: {e}");
                Names::default()
            }
        };
        let mut comps = parse_meta(&decks, &names)?;
        comps.fetched_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        *cache = Some((Instant::now(), comps.clone()));
        Ok(comps)
    }
}

/// `DA_Virtuosos19` → `Virtuosos`, `DA_Seraphine19_Indie` → `Seraphine`,
/// `DA_19_Ahri` → `Ahri`, `TFT14_Jinx` → `Jinx`.
fn stem(api_name: &str) -> String {
    let rest = api_name
        .split_once('_')
        .filter(|(prefix, _)| {
            *prefix == "DA"
                || prefix.starts_with("TFT")
                || prefix.chars().all(|c| c.is_ascii_digit())
        })
        .map_or(api_name, |(_, rest)| rest);
    rest.split(|c: char| c == '_' || c.is_ascii_digit())
        .find(|p| !p.is_empty())
        .unwrap_or(rest)
        .to_string()
}

/// `TwistedFate` → `Twisted Fate`.
fn split_words(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in s.chars() {
        if c.is_ascii_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = c.is_ascii_lowercase();
        out.push(c);
    }
    out
}

/// A unit's display name from its id. OP.GG's deck list doesn't include names.
fn unit_name(api_name: &str) -> String {
    let s = stem(api_name);
    match s.as_str() {
        "KSante" => "K'Sante".into(),
        "Kaisa" => "Kai'Sa".into(),
        "DrMundo" => "Dr. Mundo".into(),
        "Chogath" => "Cho'Gath".into(),
        "Khazix" => "Kha'Zix".into(),
        "Velkoz" => "Vel'Koz".into(),
        "Reksai" | "RekSai" => "Rek'Sai".into(),
        "Belveth" => "Bel'Veth".into(),
        "AkaliKDA" => "Akali".into(),
        "MonkeyKing" => "Wukong".into(),
        _ => split_words(&s),
    }
}

fn trait_name(api_name: &str, names: &Names) -> String {
    let s = stem(api_name);
    names
        .traits
        .get(&s.to_lowercase())
        .cloned()
        .unwrap_or_else(|| match s.as_str() {
            "RnB" => "R&B".into(),
            "KDA" => "K/DA".into(),
            _ => split_words(&s),
        })
}

fn item_name(api_name: &str, names: &Names) -> String {
    names
        .items
        .get(api_name)
        .cloned()
        .unwrap_or_else(|| split_words(&stem(api_name)))
}

/// Item names, plus trait names read from the emblems
/// (`DA_Virtuosos19_Emblem` is the "Classical Emblem", so `Virtuosos` is "Classical").
fn names_from(value: &Value) -> Names {
    let mut names = Names {
        set_number: as_u32(value.get("set")),
        patch: value
            .get("version")
            .and_then(Value::as_str)
            .map(String::from),
        ..Default::default()
    };
    let Some(list) = value.get("data").and_then(Value::as_array) else {
        return names;
    };
    for item in list {
        let (Some(api), Some(name)) = (
            item.get("apiName").and_then(Value::as_str),
            item.get("name").and_then(Value::as_str),
        ) else {
            continue;
        };
        names.items.insert(api.to_string(), name.to_string());
        let Some(trait_display) = name.strip_suffix(" Emblem") else {
            continue;
        };
        if let Some(base) = api.strip_suffix("_Emblem") {
            names
                .traits
                .insert(stem(base).to_lowercase(), trait_display.to_string());
        }
        for t in item
            .get("associatedTraits")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            names
                .traits
                .entry(t.to_lowercase())
                .or_insert_with(|| trait_display.to_string());
        }
    }
    names
}

fn as_u32(v: Option<&Value>) -> Option<u32> {
    let v = v?;
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_str()?.trim().parse().ok())
}

fn difficulty(v: Option<&Value>) -> Option<String> {
    Some(
        match as_u32(v)? {
            1 => "Easy",
            2 => "Medium",
            3 => "Hard",
            _ => return None,
        }
        .to_string(),
    )
}

fn parse_traits(list: Option<&Value>, names: &Names) -> Vec<MetaTrait> {
    let mut traits: Vec<MetaTrait> = list
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let key = t.get("key")?.as_str()?;
            // One-unit "unique" traits are always on and just add noise.
            if key.contains("UniqueTrait") || key.contains("IndieTrait") {
                return None;
            }
            let style = as_u32(t.get("style")).unwrap_or(0);
            (style > 0).then(|| MetaTrait {
                name: trait_name(key, names),
                count: as_u32(t.get("numUnits")).unwrap_or(0),
                style,
            })
        })
        .collect();
    traits.sort_by(|a, b| b.style.cmp(&a.style).then(b.count.cmp(&a.count)));
    traits
}

fn parse_stage(v: Option<&Value>, label: &str) -> Option<MetaStage> {
    let v = v?;
    let unit_ids: Vec<String> = v
        .get("units")?
        .as_array()?
        .iter()
        .filter_map(|u| u.get("characterId").and_then(Value::as_str))
        .map(String::from)
        .collect();
    (!unit_ids.is_empty()).then(|| MetaStage {
        label: label.to_string(),
        level: as_u32(v.get("level")),
        units: unit_ids.iter().map(|id| unit_name(id)).collect(),
        unit_ids,
    })
}

fn parse_deck(deck: &Value, names: &Names) -> Option<MetaComp> {
    let name = match deck.get("name")? {
        Value::String(s) => s.clone(),
        n => n
            .get("en_US")
            .or_else(|| n.get("en_GB"))
            .and_then(Value::as_str)?
            .to_string(),
    };

    let mut units: Vec<(bool, u32, usize, MetaUnit)> = deck
        .get("units")?
        .as_array()?
        .iter()
        .enumerate()
        .filter_map(|(i, u)| {
            let key = u.get("key")?.as_str()?;
            let carry = u.get("isCore").and_then(Value::as_bool).unwrap_or(false);
            let priority = as_u32(u.get("priority")).unwrap_or(u32::MAX);
            let item_ids: Vec<String> = u
                .get("items")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect();
            let items = item_ids.iter().map(|i| item_name(i, names)).collect();
            Some((
                carry,
                priority,
                i,
                MetaUnit {
                    api_name: key.to_string(),
                    name: unit_name(key),
                    items,
                    item_ids,
                    carry,
                    stars: as_u32(u.get("tier")).filter(|s| (1..=4).contains(s)),
                },
            ))
        })
        .collect();
    if units.is_empty() {
        return None;
    }
    units.sort_by_key(|(carry, priority, i, _)| (!carry, *priority, *i));

    let badges: HashMap<&str, &Value> = deck
        .get("badge")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|b| Some((b.get("key")?.as_str()?, b.get("value")?)))
        .collect();

    let stat = deck.get("stat");
    let deck_stat = stat.and_then(|s| s.get("deck"));
    let f = |k: &str| deck_stat.and_then(|d| d.get(k)).and_then(Value::as_f64);

    Some(MetaComp {
        id: deck
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or(&name)
            .to_string(),
        tier: stat
            .and_then(|s| s.get("opTier"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        difficulty: difficulty(badges.get("difficulty").copied()),
        roll_level: as_u32(badges.get("reroll").copied()).filter(|l| (1..=10).contains(l)),
        avg_placement: f("avgPlacement"),
        top4_rate: f("top4Rate"),
        pick_rate: f("pickRate"),
        games: deck_stat
            .and_then(|d| d.get("compsCount"))
            .and_then(Value::as_i64),
        units: units.into_iter().map(|(_, _, _, u)| u).collect(),
        traits: parse_traits(deck.get("traits"), names),
        stages: [("early", "Early"), ("middle", "Mid")]
            .iter()
            .filter_map(|(k, label)| parse_stage(deck.get(*k), label))
            .collect(),
        name,
    })
}

const TIER_ORDER: &[&str] = &["OP", "S", "A", "B", "C", "D"];

fn parse_meta(decks: &Value, names: &Names) -> Result<MetaComps, String> {
    let list = decks
        .get("data")
        .and_then(Value::as_array)
        .ok_or("OP.GG sent a comp list we couldn't read.")?;
    let mut comps: Vec<MetaComp> = list.iter().filter_map(|d| parse_deck(d, names)).collect();
    if comps.is_empty() {
        return Err("OP.GG has no meta comps right now. Try again later.".into());
    }
    // Best tier first; OP.GG's own order within a tier.
    comps.sort_by_key(|c| {
        TIER_ORDER
            .iter()
            .position(|t| *t == c.tier)
            .unwrap_or(TIER_ORDER.len())
    });
    let meta = decks.get("metadata");
    Ok(MetaComps {
        set_number: names.set_number,
        patch: names.patch.clone(),
        stats_updated: meta
            .and_then(|m| m.get("gameStatDateTime"))
            .and_then(Value::as_str)
            .map(String::from),
        games: meta
            .and_then(|m| m.get("gameStatCounts"))
            .and_then(Value::as_i64),
        comps,
        fetched_at: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_names() -> Names {
        names_from(&json!({
            "set": 19,
            "data": [
                { "apiName": "DA_InfinityEdge", "name": "Infinity Edge", "associatedTraits": [] },
                { "apiName": "DA_LastWhisper", "name": "Last Whisper", "associatedTraits": [] },
                { "apiName": "DA_Virtuosos19_Emblem", "name": "Classical Emblem", "associatedTraits": ["Classical"] },
                { "apiName": "DA_Oceansong19_Emblem", "name": "Beach Pop Emblem", "associatedTraits": ["BeachPop"] },
                { "apiName": "TFT_Emblem_CHANGEME", "name": "Prodigy Emblem", "associatedTraits": ["Prodigy"] }
            ]
        }))
    }

    fn sample_decks() -> Value {
        json!({
            "data": [
                {
                    "id": "b",
                    "name": { "en_US": "Pentakill Mordekaiser" },
                    "units": [{ "key": "DA_Mordekaiser19", "items": [], "tier": 2, "isCore": true, "priority": 1 }],
                    "traits": [],
                    "badge": [],
                    "stat": { "opTier": "A", "deck": {} }
                },
                {
                    "id": "a",
                    "name": { "en_US": "Classical Thresh", "ko_KR": "클래식 쓰레쉬" },
                    "units": [
                        { "key": "DA_KSante19", "items": [], "tier": 2, "isCore": false, "priority": null },
                        { "key": "DA_Jhin19", "items": ["DA_InfinityEdge", "DA_LastWhisper", "DA_Mystery"], "tier": 3, "isCore": true, "priority": 2 },
                        { "key": "DA_Thresh19", "items": [], "tier": 2, "isCore": true, "priority": 1 },
                        { "key": "DA_Seraphine19_Indie", "items": [], "tier": 2, "isCore": false, "priority": null }
                    ],
                    "traits": [
                        { "key": "DA_Jazz19", "style": 1, "numUnits": 2 },
                        { "key": "DA_Virtuosos19", "style": 3, "numUnits": 4 },
                        { "key": "DA_OceanSong19", "style": 2, "numUnits": 3 },
                        { "key": "DA_Hitmaker19", "style": 0, "numUnits": 1 },
                        { "key": "DA_Garen19_UniqueTrait", "style": 4, "numUnits": 1 },
                        { "key": "DA_RnB19", "style": 1, "numUnits": 2 }
                    ],
                    "badge": [
                        { "key": "difficulty", "value": 1 },
                        { "key": "reroll", "value": 7 },
                        { "key": "honey", "value": false }
                    ],
                    "stat": {
                        "opTier": "OP",
                        "deck": { "compsCount": 151169, "avgPlacement": 2.68, "top4Rate": 0.857, "pickRate": 0.0289, "winRate": 0.29 }
                    },
                    "early": { "level": "5", "units": [{ "characterId": "DA_Katarina19" }, { "characterId": "DA_19_Ahri" }] },
                    "middle": { "level": "7", "units": [] }
                }
            ],
            "metadata": { "gameStatCounts": 7230672, "gameStatDateTime": "2026-12-11T22:25:54.000Z" }
        })
    }

    #[test]
    fn stems_and_names() {
        assert_eq!(stem("DA_Virtuosos19"), "Virtuosos");
        assert_eq!(stem("DA_Seraphine19_Indie"), "Seraphine");
        assert_eq!(stem("DA_19_Ahri"), "Ahri");
        assert_eq!(stem("DA_Akali_TrueDamage19"), "Akali");
        assert_eq!(stem("TFT14_Jinx"), "Jinx");
        assert_eq!(unit_name("DA_TwistedFate19"), "Twisted Fate");
        assert_eq!(unit_name("DA_KSante19"), "K'Sante");
        assert_eq!(unit_name("DA_AkaliKDA19"), "Akali");
        assert_eq!(unit_name("DA_RenataGlasc19"), "Renata Glasc");
    }

    #[test]
    fn parses_decks() {
        let meta = parse_meta(&sample_decks(), &sample_names()).unwrap();
        assert_eq!(meta.games, Some(7230672));
        assert_eq!(meta.set_number, Some(19));
        assert_eq!(meta.comps.len(), 2);
        let c = &meta.comps[0];
        assert_eq!(c.name, "Classical Thresh");
        assert_eq!(c.tier, "OP");
        assert_eq!(c.difficulty.as_deref(), Some("Easy"));
        assert_eq!(c.roll_level, Some(7));
        assert_eq!(c.avg_placement, Some(2.68));
        assert_eq!(c.games, Some(151169));

        // Carries first, by priority, then the rest in order.
        let names: Vec<&str> = c.units.iter().map(|u| u.name.as_str()).collect();
        assert_eq!(names, ["Thresh", "Jhin", "K'Sante", "Seraphine"]);
        assert_eq!(
            c.units[1].items,
            ["Infinity Edge", "Last Whisper", "Mystery"]
        );
        assert_eq!(c.units[1].stars, Some(3));

        // Active traits only, strongest first, names from emblems.
        let traits: Vec<(&str, u32)> = c
            .traits
            .iter()
            .map(|t| (t.name.as_str(), t.count))
            .collect();
        assert_eq!(
            traits,
            [("Classical", 4), ("Beach Pop", 3), ("Jazz", 2), ("R&B", 2)]
        );

        assert_eq!(c.stages.len(), 1);
        assert_eq!(c.stages[0].level, Some(5));
        assert_eq!(c.stages[0].units, ["Katarina", "Ahri"]);
        assert_eq!(c.stages[0].unit_ids, ["DA_Katarina19", "DA_19_Ahri"]);
        assert_eq!(c.units[1].api_name, "DA_Jhin19");
        assert_eq!(c.units[1].item_ids[0], "DA_InfinityEdge");

        assert_eq!(meta.comps[1].tier, "A");
        assert_eq!(meta.comps[1].difficulty, None);
    }

    #[test]
    fn rejects_empty_or_garbage() {
        assert!(parse_meta(&json!({ "data": [] }), &Names::default()).is_err());
        assert!(parse_meta(&json!({ "oops": 1 }), &Names::default()).is_err());
    }

    #[test]
    fn works_without_names() {
        let meta = parse_meta(&sample_decks(), &Names::default()).unwrap();
        assert_eq!(meta.comps[0].units[1].items[0], "Infinity Edge");
        assert_eq!(meta.comps[0].traits[0].name, "Virtuosos");
    }
}
