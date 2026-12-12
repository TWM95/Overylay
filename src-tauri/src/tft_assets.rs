//! Names, details and pictures of TFT units and items, for the in-game boxes.
//!
//! Three sources, best first:
//!
//! - **OP.GG** (`tft_list_item_combinations`): the current set's item list,
//!   with each item's name, what it does, and its recipe. This is what the
//!   meta comps use, so its ids always match.
//! - **The League client** (`/lol-game-data/assets/v1/tftchampions.json` and
//!   `tftitems.json`): unit names, traits and the icon of every unit and item.
//!   The client always has the set you're playing, so pictures work on patch day.
//! - **Community Dragon** mirrors those same two files and the icons. It's
//!   used only when the client isn't running (a preview outside a game), and
//!   can be a few days behind a new set.
//!
//! When no picture can be found, the UI shows a short name instead.
//!
//! Nothing about the player is sent anywhere. These are static descriptions of
//! units and items, the same for everyone.

use crate::{
    champ,
    league::{Credentials, Lcu},
    opgg::OpggClient,
};
use futures_util::{StreamExt, stream};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

const CDRAGON_HOST: &str = "raw.communitydragon.org";
const CDRAGON_DATA: &str =
    "https://raw.communitydragon.org/latest/plugins/rcp-be-lol-game-data/global/default/v1/";
const CDRAGON_GAME: &str = "https://raw.communitydragon.org/latest/game/";
const KEEP_ITEMS_FOR: Duration = Duration::from_secs(6 * 60 * 60);
const KEEP_GAME_DATA_FOR: Duration = Duration::from_secs(6 * 60 * 60);
const MAX_ICON_BYTES: usize = 512 * 1024;
const MAX_DATA_BYTES: usize = 16 * 1024 * 1024;
/// At most this many names in one request, so a broken page can't ask for thousands.
const MAX_LOOKUPS: usize = 160;

/// The usual order of the components, so the recipe grid always looks the same.
const COMPONENT_ORDER: &[&str] = &[
    "b.f. sword",
    "recurve bow",
    "needlessly large rod",
    "tear of the goddess",
    "chain vest",
    "negatron cloak",
    "giant's belt",
    "sparring gloves",
    "spatula",
    "frying pan",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnitInfo {
    pub api_name: String,
    pub name: String,
    pub traits: Vec<String>,
    /// `data:` URL, or empty when there's no picture.
    pub icon: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemInfo {
    pub api_name: String,
    pub name: String,
    /// What the item does, as plain text (line breaks kept).
    pub desc: String,
    /// `api_name`s of the two components, for craftable items.
    pub components: Vec<String>,
    /// OP.GG's category: `component`, `core`, `emblem`, `artifact`, `radiant`, `support`…
    pub category: String,
    pub icon: String,
}

/// What the UI asked for, keyed by the exact text it asked with (an id or a name).
/// Components of every item asked for are added too, keyed by their id.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TftAssets {
    pub units: HashMap<String, UnitInfo>,
    pub items: HashMap<String, ItemInfo>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecipeInfo {
    pub from: [String; 2],
    pub item: ItemInfo,
}

/// The items box: components, and what each pair makes.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemReference {
    pub set_number: Option<u32>,
    pub components: Vec<ItemInfo>,
    pub recipes: Vec<RecipeInfo>,
}

/// One item from OP.GG's list.
#[derive(Clone, Debug, Default, PartialEq)]
struct OpggItem {
    api_name: String,
    name: String,
    desc: String,
    category: String,
    /// Component names, as OP.GG gives them ("Tear Of The Goddess").
    composition: Vec<String>,
}

#[derive(Clone, Debug, Default)]
struct OpggItems {
    set_number: Option<u32>,
    items: Vec<OpggItem>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct GameUnit {
    name: String,
    traits: Vec<String>,
    icon_path: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct GameItem {
    name: String,
    icon_path: String,
}

/// The game's own unit and item lists (from the client or Community Dragon).
#[derive(Clone, Debug, Default)]
struct GameData {
    units: HashMap<String, GameUnit>,
    items: HashMap<String, GameItem>,
}

pub struct TftAssetsClient {
    http: reqwest::Client,
    opgg_items: Mutex<Option<(Instant, OpggItems)>>,
    /// `true` when it came from the client (better than the mirror).
    game: Mutex<Option<(Instant, bool, GameData)>>,
    icons: Mutex<HashMap<String, String>>,
}

/// `<br>` becomes a line break, other tags are dropped.
fn plain_text(html: &str) -> String {
    let with_breaks = html
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    let mut out = String::new();
    let mut in_tag = false;
    for c in with_breaks.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    // OP.GG's text sometimes ends a sentence with a stray "?" (".?").
    out.replace(".?", ".").trim().to_string()
}

fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '★' | '☆' | '*'))
        .collect::<String>()
        .trim()
        .to_lowercase()
}

fn as_u32(v: Option<&Value>) -> Option<u32> {
    let v = v?;
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_str()?.trim().parse().ok())
}

fn text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn parse_opgg_items(value: &Value) -> OpggItems {
    let items = value
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let api_name = text(v, "apiName");
            let name = text(v, "name");
            (!api_name.is_empty() && !name.is_empty()).then(|| OpggItem {
                api_name,
                name,
                desc: plain_text(&text(v, "desc")),
                category: text(v, "category"),
                composition: v
                    .get("composition")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect(),
            })
        })
        .collect();
    OpggItems {
        set_number: as_u32(value.get("set")),
        items,
    }
}

/// `tftchampions.json`: `[{character_record: {character_id, display_name, traits, squareIconPath}}]`.
fn parse_game_units(raw: &Value) -> HashMap<String, GameUnit> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let r = v.get("character_record").unwrap_or(v);
            let id = text(r, "character_id");
            if id.is_empty() {
                return None;
            }
            let traits = r
                .get("traits")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|t| t.get("name").and_then(Value::as_str))
                .map(String::from)
                .collect();
            Some((
                id,
                GameUnit {
                    name: text(r, "display_name"),
                    traits,
                    icon_path: text(r, "squareIconPath"),
                },
            ))
        })
        .collect()
}

/// `tftitems.json`: `[{nameId, name, squareIconPath}]`.
fn parse_game_items(raw: &Value) -> HashMap<String, GameItem> {
    raw.as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            let id = text(v, "nameId");
            (!id.is_empty()).then(|| {
                (
                    id,
                    GameItem {
                        name: text(v, "name"),
                        icon_path: text(v, "squareIconPath"),
                    },
                )
            })
        })
        .collect()
}

/// `/lol-game-data/assets/ASSETS/Maps/TFT/Icons/X.png` →
/// `https://raw.communitydragon.org/latest/game/assets/maps/tft/icons/x.png`
fn mirror_icon_url(client_path: &str) -> Option<String> {
    let rest = client_path.strip_prefix("/lol-game-data/assets/")?;
    let rest = rest.to_lowercase();
    if rest.is_empty()
        || rest.contains("..")
        || !rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
    {
        return None;
    }
    Some(format!("{CDRAGON_GAME}{rest}"))
}

fn image_data_url(bytes: &[u8]) -> Option<String> {
    use base64::Engine;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "image/jpeg"
    } else if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else {
        return None;
    };
    Some(format!(
        "data:{mime};base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// Picks the unit a name (or id) means. Ids win. For names, a unit from the
/// current set wins (its id has the set number in it, e.g. `DA_Jhin19`).
fn find_unit<'a>(
    game: &'a GameData,
    wanted: &str,
    set_number: Option<u32>,
) -> Option<(&'a str, &'a GameUnit)> {
    if let Some((k, v)) = game.units.get_key_value(wanted) {
        return Some((k.as_str(), v));
    }
    let n = norm(wanted);
    if n.is_empty() {
        return None;
    }
    let set = set_number.map(|s| s.to_string());
    game.units
        .iter()
        .filter(|(id, u)| norm(&u.name) == n || id.to_lowercase() == n)
        .max_by_key(|(id, u)| {
            (
                set.as_deref().is_some_and(|s| id.contains(s)),
                !u.icon_path.is_empty(),
                id.as_str(),
            )
        })
        .map(|(k, v)| (k.as_str(), v))
}

/// Picks the item a name (or id) means: OP.GG's current list first, then the game's.
fn find_item<'a>(opgg: &'a OpggItems, wanted: &str) -> Option<&'a OpggItem> {
    let n = norm(wanted);
    opgg.items
        .iter()
        .find(|i| i.api_name == wanted)
        .or_else(|| opgg.items.iter().find(|i| norm(&i.name) == n))
        .or_else(|| opgg.items.iter().find(|i| i.api_name.to_lowercase() == n))
}

/// Component ids of an item, from OP.GG's component names.
fn component_ids(opgg: &OpggItems, item: &OpggItem) -> Vec<String> {
    if item.composition.len() != 2 {
        return Vec::new();
    }
    item.composition
        .iter()
        .filter_map(|c| {
            let n = norm(c);
            opgg.items
                .iter()
                .find(|i| i.category == "component" && norm(&i.name) == n)
                .map(|i| i.api_name.clone())
        })
        .collect()
}

fn component_rank(name: &str) -> usize {
    let n = norm(name);
    COMPONENT_ORDER
        .iter()
        .position(|c| *c == n)
        .unwrap_or(COMPONENT_ORDER.len())
}

/// Builds the item reference (without icons) from OP.GG's list.
fn build_reference(opgg: &OpggItems) -> ItemReference {
    let mut components: Vec<&OpggItem> = opgg
        .items
        .iter()
        .filter(|i| i.category == "component")
        .collect();
    components.sort_by_key(|c| (component_rank(&c.name), c.name.clone()));
    let rank: HashMap<&str, usize> = components
        .iter()
        .enumerate()
        .map(|(i, c)| (c.api_name.as_str(), i))
        .collect();

    let mut recipes: Vec<RecipeInfo> = opgg
        .items
        .iter()
        .filter(|i| i.category != "component")
        .filter_map(|i| {
            let mut from = component_ids(opgg, i);
            if from.len() != 2 {
                return None;
            }
            from.sort_by_key(|c| rank.get(c.as_str()).copied().unwrap_or(usize::MAX));
            Some(RecipeInfo {
                from: [from[0].clone(), from[1].clone()],
                item: item_info(opgg, i),
            })
        })
        .collect();
    // One item per pair (the first OP.GG lists wins), in grid order.
    let mut seen = std::collections::HashSet::new();
    recipes.retain(|r| seen.insert(r.from.clone()));
    recipes.sort_by_key(|r| {
        (
            rank.get(r.from[0].as_str()).copied().unwrap_or(usize::MAX),
            rank.get(r.from[1].as_str()).copied().unwrap_or(usize::MAX),
        )
    });

    ItemReference {
        set_number: opgg.set_number,
        components: components.iter().map(|c| item_info(opgg, c)).collect(),
        recipes,
    }
}

fn item_info(opgg: &OpggItems, item: &OpggItem) -> ItemInfo {
    ItemInfo {
        api_name: item.api_name.clone(),
        name: item.name.clone(),
        desc: item.desc.clone(),
        components: component_ids(opgg, item),
        category: item.category.clone(),
        icon: String::new(),
    }
}

impl TftAssetsClient {
    pub fn new() -> reqwest::Result<Self> {
        let http = reqwest::Client::builder()
            .https_only(true)
            // Only follow redirects that stay on Community Dragon.
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() < 3 && attempt.url().host_str() == Some(CDRAGON_HOST) {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(30))
            .user_agent(concat!("Overylay/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            opgg_items: Mutex::new(None),
            game: Mutex::new(None),
            icons: Mutex::new(HashMap::new()),
        })
    }

    async fn opgg_items(&self, opgg: &OpggClient) -> OpggItems {
        let mut cache = self.opgg_items.lock().await;
        if let Some((at, items)) = cache.as_ref()
            && at.elapsed() < KEEP_ITEMS_FOR
        {
            return items.clone();
        }
        match opgg
            .call_tool("tft_list_item_combinations", json!({ "lang": "en_US" }))
            .await
        {
            Ok(v) => {
                let items = parse_opgg_items(&v);
                if !items.items.is_empty() {
                    *cache = Some((Instant::now(), items.clone()));
                }
                items
            }
            Err(e) => {
                eprintln!("Couldn't get the TFT item list from OP.GG: {e}");
                // An old copy is better than nothing.
                cache.as_ref().map(|(_, i)| i.clone()).unwrap_or_default()
            }
        }
    }

    async fn mirror_json(&self, file: &str) -> Option<Value> {
        let mut resp = self
            .http
            .get(format!("{CDRAGON_DATA}{file}"))
            .send()
            .await
            .ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let mut body = Vec::new();
        while let Some(chunk) = resp.chunk().await.ok()? {
            if body.len() + chunk.len() > MAX_DATA_BYTES {
                return None;
            }
            body.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&body).ok()
    }

    /// The game's unit and item lists, from the client when it's running.
    async fn game_data(&self, lcu: Option<&Lcu<'_>>) -> GameData {
        let mut cache = self.game.lock().await;
        if let Some((at, from_client, data)) = cache.as_ref()
            && at.elapsed() < KEEP_GAME_DATA_FOR
            && (*from_client || lcu.is_none())
        {
            return data.clone();
        }
        if let Some(lcu) = lcu {
            let units = lcu
                .get("/lol-game-data/assets/v1/tftchampions.json")
                .await
                .map(|v| parse_game_units(&v))
                .unwrap_or_default();
            let items = lcu
                .get("/lol-game-data/assets/v1/tftitems.json")
                .await
                .map(|v| parse_game_items(&v))
                .unwrap_or_default();
            if !units.is_empty() || !items.is_empty() {
                let data = GameData { units, items };
                *cache = Some((Instant::now(), true, data.clone()));
                return data;
            }
        }
        if let Some((_, _, data)) = cache.as_ref() {
            return data.clone();
        }
        let units = self
            .mirror_json("tftchampions.json")
            .await
            .map(|v| parse_game_units(&v))
            .unwrap_or_default();
        let items = self
            .mirror_json("tftitems.json")
            .await
            .map(|v| parse_game_items(&v))
            .unwrap_or_default();
        let data = GameData { units, items };
        if !data.units.is_empty() || !data.items.is_empty() {
            *cache = Some((Instant::now(), false, data.clone()));
        }
        data
    }

    async fn icon(&self, lcu: Option<&Lcu<'_>>, path: &str) -> String {
        if path.is_empty() {
            return String::new();
        }
        if let Some(url) = self.icons.lock().await.get(path) {
            return url.clone();
        }
        let mut url = String::new();
        if let Some(lcu) = lcu {
            url = champ::asset_data_url(lcu, path).await.unwrap_or_default();
        }
        if url.is_empty()
            && let Some(mirror) = mirror_icon_url(path)
            && let Ok(resp) = self.http.get(mirror).send().await
            && resp.status().is_success()
            && resp
                .content_length()
                .is_none_or(|n| n as usize <= MAX_ICON_BYTES)
            && let Ok(bytes) = resp.bytes().await
            && bytes.len() <= MAX_ICON_BYTES
        {
            url = image_data_url(&bytes).unwrap_or_default();
        }
        if !url.is_empty() {
            self.icons
                .lock()
                .await
                .insert(path.to_string(), url.clone());
        }
        url
    }

    /// Fills in icons for many paths at once, a few at a time.
    async fn icons(&self, lcu: Option<&Lcu<'_>>, paths: Vec<String>) -> HashMap<String, String> {
        let mut unique = paths;
        unique.sort();
        unique.dedup();
        stream::iter(unique)
            .map(|p| async move {
                let url = self.icon(lcu, &p).await;
                (p, url)
            })
            .buffer_unordered(8)
            .collect()
            .await
    }

    /// Details and pictures for the units and items the UI names.
    pub async fn assets(
        &self,
        opgg: &OpggClient,
        lcu_http: &reqwest::Client,
        creds: Option<Credentials>,
        units: Vec<String>,
        items: Vec<String>,
    ) -> TftAssets {
        let lcu = creds.as_ref().map(|c| Lcu {
            http: lcu_http,
            creds: c,
        });
        let opgg_items = self.opgg_items(opgg).await;
        let game = self.game_data(lcu.as_ref()).await;

        let mut out = TftAssets::default();
        let mut unit_paths: HashMap<String, String> = HashMap::new();
        for wanted in units.into_iter().take(MAX_LOOKUPS) {
            let info = match find_unit(&game, &wanted, opgg_items.set_number) {
                Some((id, u)) => {
                    unit_paths.insert(wanted.clone(), u.icon_path.clone());
                    UnitInfo {
                        api_name: id.to_string(),
                        name: if u.name.is_empty() {
                            wanted.clone()
                        } else {
                            u.name.clone()
                        },
                        // Traits change every set: only show them for this set's unit.
                        traits: match opgg_items.set_number {
                            Some(n) if !id.contains(&n.to_string()) => Vec::new(),
                            _ => u.traits.clone(),
                        },
                        icon: String::new(),
                    }
                }
                None => UnitInfo {
                    api_name: wanted.clone(),
                    name: wanted.clone(),
                    ..Default::default()
                },
            };
            out.units.insert(wanted, info);
        }

        let mut wanted_items: Vec<String> = items.into_iter().take(MAX_LOOKUPS).collect();
        let mut i = 0;
        while i < wanted_items.len() {
            let wanted = wanted_items[i].clone();
            i += 1;
            if out.items.contains_key(&wanted) {
                continue;
            }
            let info = match find_item(&opgg_items, &wanted) {
                Some(item) => item_info(&opgg_items, item),
                None => match game.items.get(&wanted) {
                    Some(g) => ItemInfo {
                        api_name: wanted.clone(),
                        name: g.name.clone(),
                        ..Default::default()
                    },
                    None => ItemInfo {
                        api_name: wanted.clone(),
                        name: wanted.clone(),
                        ..Default::default()
                    },
                },
            };
            // Components too, so the UI can show recipes and carousel picks.
            for c in &info.components {
                if !wanted_items.contains(c) {
                    wanted_items.push(c.clone());
                }
            }
            out.items.insert(wanted, info);
        }

        let item_path = |api: &str| {
            game.items
                .get(api)
                .map(|g| g.icon_path.clone())
                .unwrap_or_default()
        };
        let mut paths: Vec<String> = unit_paths.values().cloned().collect();
        paths.extend(out.items.values().map(|i| item_path(&i.api_name)));
        let icons = self.icons(lcu.as_ref(), paths).await;
        for (key, unit) in out.units.iter_mut() {
            if let Some(p) = unit_paths.get(key) {
                unit.icon = icons.get(p).cloned().unwrap_or_default();
            }
        }
        for item in out.items.values_mut() {
            item.icon = icons
                .get(&item_path(&item.api_name))
                .cloned()
                .unwrap_or_default();
        }
        out
    }

    /// Components and recipes for the items box, with pictures.
    pub async fn item_reference(
        &self,
        opgg: &OpggClient,
        lcu_http: &reqwest::Client,
        creds: Option<Credentials>,
    ) -> Result<ItemReference, String> {
        let lcu = creds.as_ref().map(|c| Lcu {
            http: lcu_http,
            creds: c,
        });
        let opgg_items = self.opgg_items(opgg).await;
        let mut reference = build_reference(&opgg_items);
        if reference.recipes.is_empty() {
            return Err("Couldn't load the item list from OP.GG. Try again in a minute.".into());
        }
        let game = self.game_data(lcu.as_ref()).await;
        let path = |api: &str| {
            game.items
                .get(api)
                .map(|g| g.icon_path.clone())
                .unwrap_or_default()
        };
        let paths = reference
            .components
            .iter()
            .map(|c| path(&c.api_name))
            .chain(reference.recipes.iter().map(|r| path(&r.item.api_name)))
            .collect();
        let icons = self.icons(lcu.as_ref(), paths).await;
        let fill = |i: &mut ItemInfo| {
            i.icon = icons.get(&path(&i.api_name)).cloned().unwrap_or_default();
        };
        reference.components.iter_mut().for_each(fill);
        reference.recipes.iter_mut().for_each(|r| fill(&mut r.item));
        Ok(reference)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opgg() -> OpggItems {
        parse_opgg_items(&json!({
            "set": 19,
            "data": [
                { "apiName": "DA_Component_BFSword", "name": "B.F. Sword", "category": "component", "composition": [] },
                { "apiName": "DA_Component_TearOfTheGoddess", "name": "Tear Of The Goddess", "category": "component", "composition": [] },
                { "apiName": "DA_Component_RecurveBow", "name": "Recurve Bow", "category": "component", "composition": [] },
                { "apiName": "DA_Deathblade", "name": "Deathblade", "category": "core", "desc": "Gain AD.<br><br>Really.", "composition": ["B.F. Sword", "B.F. Sword"] },
                { "apiName": "DA_Shojin", "name": "Spear of Shojin", "category": "core", "desc": "", "composition": ["Tear of the Goddess", "B.F. Sword"] },
                { "apiName": "DA_Artifact_X", "name": "Some Artifact", "category": "artifact", "composition": [] },
                { "apiName": "", "name": "Broken" }
            ]
        }))
    }

    #[test]
    fn reads_opgg_items() {
        let o = opgg();
        assert_eq!(o.set_number, Some(19));
        assert_eq!(o.items.len(), 6);
        let db = find_item(&o, "DA_Deathblade").unwrap();
        assert_eq!(db.desc, "Gain AD.\n\nReally.");
        assert_eq!(
            component_ids(&o, db),
            ["DA_Component_BFSword", "DA_Component_BFSword"]
        );
        // Names work too, in any case, and with stars around them.
        assert_eq!(
            find_item(&o, "spear of shojin").unwrap().api_name,
            "DA_Shojin"
        );
        assert!(find_item(&o, "Nope").is_none());
    }

    #[test]
    fn builds_the_reference_in_grid_order() {
        let r = build_reference(&opgg());
        let comps: Vec<&str> = r.components.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(comps, ["B.F. Sword", "Recurve Bow", "Tear Of The Goddess"]);
        let recipes: Vec<(&str, &str)> = r
            .recipes
            .iter()
            .map(|x| (x.from[1].as_str(), x.item.name.as_str()))
            .collect();
        assert_eq!(
            recipes,
            [
                ("DA_Component_BFSword", "Deathblade"),
                ("DA_Component_TearOfTheGoddess", "Spear of Shojin")
            ]
        );
        // Sword sorts before Tear, whatever order OP.GG gives.
        assert_eq!(r.recipes[1].from[0], "DA_Component_BFSword");
    }

    #[test]
    fn finds_units_by_id_or_name_preferring_the_current_set() {
        let game = GameData {
            units: parse_game_units(&json!([
                { "character_record": { "character_id": "TFT16_Jhin", "display_name": "Jhin", "traits": [{"name": "Ionia"}], "squareIconPath": "/a.png" } },
                { "character_record": { "character_id": "DA_Jhin19", "display_name": "Jhin", "traits": [{"name": "Classical"}], "squareIconPath": "/b.png" } },
                { "character_record": { "character_id": "TFT9_Jhin", "display_name": "Jhin", "squareIconPath": "" } }
            ])),
            items: HashMap::new(),
        };
        assert_eq!(
            find_unit(&game, "TFT16_Jhin", Some(19)).unwrap().0,
            "TFT16_Jhin"
        );
        let (id, u) = find_unit(&game, "Jhin ★★★", Some(19)).unwrap();
        assert_eq!(id, "DA_Jhin19");
        assert_eq!(u.traits, ["Classical"]);
        assert!(find_unit(&game, "", Some(19)).is_none());
    }

    #[test]
    fn mirror_urls() {
        assert_eq!(
            mirror_icon_url(
                "/lol-game-data/assets/ASSETS/Maps/TFT/Icons/Items/Hexcore/TFT_Item_BFSword.png"
            )
            .as_deref(),
            Some(
                "https://raw.communitydragon.org/latest/game/assets/maps/tft/icons/items/hexcore/tft_item_bfsword.png"
            )
        );
        assert_eq!(mirror_icon_url("/lol-game-data/assets/../x.png"), None);
        assert_eq!(mirror_icon_url("https://evil.example/x.png"), None);
    }

    #[test]
    fn plain_text_drops_tags() {
        assert_eq!(plain_text("A<br>B <b>bold</b>"), "A\nB bold");
        assert_eq!(plain_text("Gain 15% AD.?"), "Gain 15% AD.");
    }
}
