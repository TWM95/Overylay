//! Saves the champ select item build as an item set in the League client, so it
//! shows up in the in-game shop.
//!
//! The client stores all of your item sets as one list, and saving means sending
//! the whole list back. So this reads the list, swaps in only the app's own set
//! for that champion and map, and leaves every other set exactly as it was.

use crate::league::Lcu;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Every set this app makes has a `uid` starting with this ("Overylay" in hex),
/// so it can tell its own sets apart from yours even if you rename them.
pub const UID_PREFIX: &str = "4f766572-796c-6179-";
/// Sets this app makes are named like this.
pub const SET_PREFIX: &str = "Overylay: ";

/// The build the UI asks us to save. Item ids in buying order; repeats are fine.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSetInput {
    pub champion_id: i64,
    pub champion_name: String,
    /// 11 is Summoner's Rift, 12 is Howling Abyss.
    pub map_id: i64,
    #[serde(default)]
    pub starter: Vec<i64>,
    #[serde(default)]
    pub core: Vec<i64>,
    #[serde(default)]
    pub boots: Vec<i64>,
    #[serde(default)]
    pub later: Vec<i64>,
    /// Like `["Q", "E", "W"]`.
    #[serde(default)]
    pub skill_priority: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ItemSetResult {
    pub set_name: String,
    /// True when the app's earlier set for this champion was updated.
    pub replaced: bool,
}

/// The same champion on the same map always gets the same uid, so importing
/// again updates the set instead of adding another one.
pub fn set_uid(champion_id: i64, map_id: i64) -> String {
    format!(
        "{UID_PREFIX}{:04x}-{:012x}",
        map_id.clamp(0, 0xffff),
        champion_id.max(0)
    )
}

pub fn set_name(champion: &str) -> String {
    format!("{SET_PREFIX}{champion}")
}

pub fn is_ours(set: &Value) -> bool {
    set.get("uid")
        .and_then(Value::as_str)
        .is_some_and(|u| u.starts_with(UID_PREFIX))
}

/// Counts repeats, keeping the first-seen order: `[1056, 2003, 2003]` becomes
/// Doran's Ring and 2 potions.
fn block(label: &str, ids: &[i64]) -> Option<Value> {
    let mut items: Vec<(i64, u32)> = Vec::new();
    for &id in ids.iter().filter(|&&id| id > 0) {
        match items.iter_mut().find(|(i, _)| *i == id) {
            Some((_, n)) => *n += 1,
            None => items.push((id, 1)),
        }
    }
    if items.is_empty() {
        return None;
    }
    Some(json!({
        "type": label,
        "items": items
            .iter()
            .map(|(id, n)| json!({ "id": id.to_string(), "count": n }))
            .collect::<Vec<_>>(),
        "hideIfSummonerSpell": "",
        "showIfSummonerSpell": "",
    }))
}

/// Builds the item set in the client's format, or `None` if there are no items.
pub fn build_set(input: &ItemSetInput) -> Option<Value> {
    let core_label = if input.skill_priority.is_empty() {
        "Core items".to_string()
    } else {
        format!("Core items (skills {})", input.skill_priority.join(" > "))
    };
    let blocks: Vec<Value> = [
        block("Starting items", &input.starter),
        block(&core_label, &input.core),
        block("Boots", &input.boots),
        block("Later items", &input.later),
    ]
    .into_iter()
    .flatten()
    .collect();
    if blocks.is_empty() {
        return None;
    }
    Some(json!({
        "uid": set_uid(input.champion_id, input.map_id),
        "title": set_name(&input.champion_name),
        "type": "custom",
        "map": "any",
        "mode": "any",
        "startedFrom": "blank",
        "sortrank": 0,
        "associatedChampions": [input.champion_id],
        "associatedMaps": if input.map_id > 0 { json!([input.map_id]) } else { json!([]) },
        "preferredItemSlots": [],
        "blocks": blocks,
    }))
}

/// Puts `new_set` into the client's item set list. Only a set of this app's with
/// the same uid is replaced; every other set is kept untouched and in order.
/// Returns the list to send back, and whether a set was replaced.
pub fn merge(collection: &Value, new_set: Value) -> Result<(Value, bool), String> {
    let mut out = collection.clone();
    let obj = out
        .as_object_mut()
        .ok_or("Unexpected item set list from the client.")?;
    let sets = match obj.get_mut("itemSets") {
        Some(Value::Array(sets)) => sets,
        Some(Value::Null) | None => {
            obj.insert("itemSets".into(), json!([]));
            obj.get_mut("itemSets")
                .and_then(Value::as_array_mut)
                .ok_or("Unexpected item set list from the client.")?
        }
        Some(_) => return Err("Unexpected item set list from the client.".into()),
    };
    let uid = new_set.get("uid").cloned();
    if let Some(existing) = sets
        .iter_mut()
        .find(|s| is_ours(s) && s.get("uid") == uid.as_ref())
    {
        *existing = new_set;
        return Ok((out, true));
    }
    sets.push(new_set);
    Ok((out, false))
}

pub async fn import_item_set(lcu: &Lcu<'_>, input: &ItemSetInput) -> Result<ItemSetResult, String> {
    if input.champion_id <= 0 {
        return Err("Lock in a champion first.".into());
    }
    let new_set = build_set(input).ok_or("There are no items to import.")?;
    let summoner = lcu.get("/lol-summoner/v1/current-summoner").await?;
    let summoner_id = summoner
        .get("summonerId")
        .and_then(Value::as_i64)
        .ok_or("Couldn't find your account in the League client.")?;
    let path = format!("/lol-item-sets/v1/item-sets/{summoner_id}/sets");
    // If the list can't be read, stop: saving without it would wipe your own sets.
    let current = lcu.get(&path).await?;
    let (updated, replaced) = merge(&current, new_set)?;
    lcu.send("PUT", &path, &updated).await?;
    Ok(ItemSetResult {
        set_name: set_name(&input.champion_name),
        replaced,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> ItemSetInput {
        ItemSetInput {
            champion_id: 103,
            champion_name: "Ahri".into(),
            map_id: 11,
            starter: vec![1056, 2003, 2003],
            core: vec![6655, 3020, 4645],
            boots: vec![3020],
            later: vec![3089, 0],
            skill_priority: vec!["Q".into(), "W".into(), "E".into()],
        }
    }

    #[test]
    fn uid_is_stable_and_tagged() {
        let uid = set_uid(103, 11);
        assert_eq!(uid, "4f766572-796c-6179-000b-000000000067");
        assert_eq!(uid.len(), 36);
        assert_ne!(set_uid(103, 12), uid);
    }

    #[test]
    fn builds_blocks_with_counts() {
        let s = build_set(&input()).unwrap();
        assert_eq!(s["title"], "Overylay: Ahri");
        assert_eq!(s["associatedChampions"], json!([103]));
        assert_eq!(s["associatedMaps"], json!([11]));
        let blocks = s["blocks"].as_array().unwrap();
        assert_eq!(blocks.len(), 4);
        assert_eq!(blocks[0]["type"], "Starting items");
        assert_eq!(
            blocks[0]["items"],
            json!([{"id": "1056", "count": 1}, {"id": "2003", "count": 2}])
        );
        assert_eq!(blocks[1]["type"], "Core items (skills Q > W > E)");
        assert_eq!(blocks[3]["items"], json!([{"id": "3089", "count": 1}]));
    }

    #[test]
    fn skips_empty_blocks_and_empty_builds() {
        let only_core = ItemSetInput {
            core: vec![6655],
            ..ItemSetInput::default()
        };
        let s = build_set(&only_core).unwrap();
        assert_eq!(s["blocks"].as_array().unwrap().len(), 1);
        assert_eq!(s["blocks"][0]["type"], "Core items");
        assert!(build_set(&ItemSetInput::default()).is_none());
    }

    #[test]
    fn merge_keeps_your_own_sets() {
        let yours = json!({"uid": "abc", "title": "My Ahri", "blocks": [], "weird": 1});
        let yours_named_like_ours = json!({"uid": "def", "title": "Overylay: Ahri"});
        let list =
            json!({"accountId": 5, "timestamp": 9, "itemSets": [yours, yours_named_like_ours]});
        let (out, replaced) = merge(&list, build_set(&input()).unwrap()).unwrap();
        assert!(!replaced);
        let sets = out["itemSets"].as_array().unwrap();
        assert_eq!(sets.len(), 3);
        assert_eq!(sets[0], yours);
        assert_eq!(sets[1], yours_named_like_ours);
        assert_eq!(out["accountId"], 5);
        assert_eq!(out["timestamp"], 9);
    }

    #[test]
    fn merge_replaces_only_our_set_for_that_champion() {
        let yours = json!({"uid": "abc", "title": "Mine"});
        let our_old_ahri =
            json!({"uid": set_uid(103, 11), "title": "Overylay: Ahri", "blocks": []});
        let our_lux = json!({"uid": set_uid(99, 11), "title": "Overylay: Lux"});
        let list = json!({"itemSets": [our_old_ahri, yours, our_lux]});
        let new = build_set(&input()).unwrap();
        let (out, replaced) = merge(&list, new.clone()).unwrap();
        assert!(replaced);
        let sets = out["itemSets"].as_array().unwrap();
        assert_eq!(sets.len(), 3);
        assert_eq!(sets[0], new);
        assert_eq!(sets[1], yours);
        assert_eq!(sets[2], our_lux);
    }

    #[test]
    fn merge_handles_an_empty_list() {
        let (out, _) = merge(&json!({"accountId": 1}), build_set(&input()).unwrap()).unwrap();
        assert_eq!(out["itemSets"].as_array().unwrap().len(), 1);
        let (out, _) = merge(&json!({"itemSets": null}), build_set(&input()).unwrap()).unwrap();
        assert_eq!(out["itemSets"].as_array().unwrap().len(), 1);
        assert!(merge(&json!([]), build_set(&input()).unwrap()).is_err());
        assert!(merge(&json!({"itemSets": 3}), build_set(&input()).unwrap()).is_err());
    }

    #[test]
    fn result_json() {
        let v = serde_json::to_value(ItemSetResult {
            set_name: "Overylay: Ahri".into(),
            replaced: true,
        })
        .unwrap();
        assert_eq!(v, json!({"setName": "Overylay: Ahri", "replaced": true}));
    }
}
