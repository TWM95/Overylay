//! The ARAM: Mayhem augment list (names, rarity and pictures), for the tier
//! letters you set yourself.
//!
//! The game keeps every Arena and Mayhem augment in `cherry-augments.json`, and
//! which ones each mode uses in `augment-lists.json` (Mayhem is `KIWI`). Both
//! come from the League client when it's running, or Community Dragon's copy
//! of the same files when it isn't.
//!
//! Static data, the same for everyone: nothing about the player is read or sent.

use crate::{images, league::Lcu, tft_assets};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

const KEEP_FOR: Duration = Duration::from_secs(6 * 60 * 60);
/// Mayhem's name in the game's data.
const MODE: &str = "KIWI";

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MayhemAugment {
    /// The game's id, the same one match history uses.
    pub id: i64,
    pub name: String,
    /// `prismatic`, `gold` or `silver`.
    pub rarity: String,
    /// Picture link (see images.rs), or empty.
    pub icon: String,
}

fn rarity(raw: &str) -> Option<&'static str> {
    match raw {
        "kPrismatic" => Some("prismatic"),
        "kGold" => Some("gold"),
        "kSilver" => Some("silver"),
        _ => None,
    }
}

fn rarity_rank(r: &str) -> u8 {
    match r {
        "prismatic" => 0,
        "gold" => 1,
        _ => 2,
    }
}

/// Mayhem's augments: the `KIWI` list matched to the full augment list by
/// name id (`Maps/ModeSpecificData/Augments/ARAM_BigBrain` ↔ `ARAM_BigBrain`).
/// Prismatic first, then gold, then silver, each by name.
pub fn parse(lists: &Value, all: &Value) -> Vec<MayhemAugment> {
    let Some(mode) = lists
        .as_array()
        .into_iter()
        .flatten()
        .find(|l| l.get("modeName").and_then(Value::as_str) == Some(MODE))
    else {
        return Vec::new();
    };
    let by_name: HashMap<String, &Value> = all
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| Some((a.get("augmentNameId")?.as_str()?.to_lowercase(), a)))
        .collect();
    let mut out: Vec<MayhemAugment> = mode
        .get("augmentList")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter_map(|path| by_name.get(&path.rsplit('/').next()?.to_lowercase()))
        .filter_map(|a| {
            let name = a.get("nameTRA")?.as_str()?.trim();
            let icon = a
                .get("augmentSmallIconPath")
                .and_then(Value::as_str)
                .filter(|p| crate::champ::is_allowed_asset(p))
                .map(images::url)
                .unwrap_or_default();
            Some(MayhemAugment {
                id: a.get("id")?.as_i64()?,
                name: name.to_string(),
                rarity: rarity(a.get("rarity")?.as_str()?)?.to_string(),
                icon,
            })
        })
        .filter(|a| !a.name.is_empty())
        .collect();
    out.sort_by(|a, b| {
        rarity_rank(&a.rarity)
            .cmp(&rarity_rank(&b.rarity))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out.dedup_by_key(|a| a.id);
    out
}

pub struct MayhemAugmentsClient {
    /// Community Dragon only.
    http: reqwest::Client,
    /// When it was read, whether it came from the client, and the list.
    cache: Mutex<Option<(Instant, bool, Vec<MayhemAugment>)>>,
}

impl MayhemAugmentsClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            cache: Mutex::new(None),
        }
    }

    pub async fn augments(&self, lcu: Option<&Lcu<'_>>) -> Result<Vec<MayhemAugment>, String> {
        let mut cache = self.cache.lock().await;
        if let Some((at, from_client, list)) = cache.as_ref()
            && at.elapsed() < KEEP_FOR
            && (*from_client || lcu.is_none())
        {
            return Ok(list.clone());
        }
        if let Some(lcu) = lcu
            && let (Ok(lists), Ok(all)) = (
                lcu.get("/lol-game-data/assets/v1/augment-lists.json").await,
                lcu.get("/lol-game-data/assets/v1/cherry-augments.json")
                    .await,
            )
        {
            let list = parse(&lists, &all);
            if !list.is_empty() {
                *cache = Some((Instant::now(), true, list.clone()));
                return Ok(list);
            }
        }
        if let Some((_, _, list)) = cache.as_ref() {
            return Ok(list.clone());
        }
        let lists = tft_assets::cdragon_json(&self.http, "augment-lists.json").await;
        let all = tft_assets::cdragon_json(&self.http, "cherry-augments.json").await;
        let list = match (lists, all) {
            (Some(lists), Some(all)) => parse(&lists, &all),
            _ => Vec::new(),
        };
        if list.is_empty() {
            return Err(
                "Couldn't load the Mayhem augment list. Open the League client, or check your internet, and try again."
                    .into(),
            );
        }
        *cache = Some((Instant::now(), false, list.clone()));
        Ok(list)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn picks_the_mayhem_list_and_sorts_it() {
        let lists = json!([
            {"modeName": "CHERRY", "augmentList": ["Maps/ModeSpecificData/Augments/ArenaOnly"]},
            {"modeName": "KIWI", "augmentList": [
                "Maps/ModeSpecificData/Augments/ShrinkEngine",
                "Maps/ModeSpecificData/Augments/ARAM_BigBrain",
                "Maps/ModeSpecificData/Augments/HextechSoul",
                "Maps/ModeSpecificData/Augments/Missing",
                "Maps/ModeSpecificData/Augments/Event"
            ]}
        ]);
        let all = json!([
            {"id": 1, "augmentNameId": "ArenaOnly", "nameTRA": "Arena Only", "rarity": "kGold"},
            {"id": 1373, "augmentNameId": "ShrinkEngine", "nameTRA": "Shrink Engine", "rarity": "kGold",
             "augmentSmallIconPath": "/lol-game-data/assets/ASSETS/UX/Cherry/Augments/Icons/ShrinkEngine_small.png"},
            {"id": 1500, "augmentNameId": "aram_bigbrain", "nameTRA": "Big Brain", "rarity": "kPrismatic"},
            {"id": 1416, "augmentNameId": "HextechSoul", "nameTRA": "Hextech Soul", "rarity": "kSilver",
             "augmentSmallIconPath": "/somewhere/else.png"},
            {"id": 9, "augmentNameId": "Event", "nameTRA": "Event", "rarity": "kEventChoice"}
        ]);
        let got = parse(&lists, &all);
        let names: Vec<_> = got
            .iter()
            .map(|a| (a.id, a.name.as_str(), a.rarity.as_str()))
            .collect();
        assert_eq!(
            names,
            vec![
                (1500, "Big Brain", "prismatic"),
                (1373, "Shrink Engine", "gold"),
                (1416, "Hextech Soul", "silver")
            ]
        );
        assert!(got[1].icon.ends_with(
            "/lol-game-data/assets/ASSETS/UX/Cherry/Augments/Icons/ShrinkEngine_small.png"
        ));
        // Only the client's own pictures.
        assert_eq!(got[2].icon, "");
    }

    #[test]
    fn no_mayhem_list_means_nothing() {
        assert!(parse(&json!([]), &json!([])).is_empty());
        assert!(parse(&json!({"oops": 1}), &json!(null)).is_empty());
    }
}
