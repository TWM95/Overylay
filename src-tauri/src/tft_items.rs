//! TFT item recipes (component + component = item) for the current set.
//!
//! The data comes from Community Dragon (`raw.communitydragon.org`), which
//! publishes the game's own TFT data files after every patch, so the card
//! follows new sets without anyone editing a list by hand. Static reference
//! info like this is fine under Riot's TFT policy; nothing here looks at your
//! board.
//!
//! The finished recipe list (with item icons as `data:` URLs) is saved in
//! `tft-recipes.json` in the app's config folder. It's refreshed at most every
//! 12 hours, and the saved copy is used if Community Dragon can't be reached.

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

const HOST: &str = "raw.communitydragon.org";
const DATA_URL: &str = "https://raw.communitydragon.org/latest/cdragon/tft/en_us.json";
const ICON_BASE: &str = "https://raw.communitydragon.org/latest/game/";
const FILE_NAME: &str = "tft-recipes.json";
const CACHE_VERSION: u32 = 1;
const REFRESH_AFTER: Duration = Duration::from_secs(12 * 60 * 60);
/// The data file is around 20 to 40 MB. Anything far bigger is not what we expect.
const MAX_DATA_BYTES: usize = 150 * 1024 * 1024;
const MAX_ICON_BYTES: usize = 512 * 1024;

/// The usual order of the standard components, so the grid always looks the same.
const COMPONENT_ORDER: &[&str] = &[
    "TFT_Item_BFSword",
    "TFT_Item_RecurveBow",
    "TFT_Item_NeedlesslyLargeRod",
    "TFT_Item_TearOfTheGoddess",
    "TFT_Item_ChainVest",
    "TFT_Item_NegatronCloak",
    "TFT_Item_GiantsBelt",
    "TFT_Item_SparringGloves",
    "TFT_Item_Spatula",
    "TFT_Item_FryingPan",
];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TftItem {
    pub api_name: String,
    pub name: String,
    /// The game's icon path, kept so a saved icon can be reused if it hasn't changed.
    pub icon_path: String,
    /// `data:` URL, or empty if the icon couldn't be downloaded.
    pub icon: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Recipe {
    /// `api_name`s of the two components.
    pub from: [String; 2],
    pub item: TftItem,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TftRecipes {
    pub version: u32,
    pub set_number: u32,
    pub set_name: String,
    pub components: Vec<TftItem>,
    pub recipes: Vec<Recipe>,
    /// Unix seconds when the data was last checked with Community Dragon.
    pub checked_at: u64,
    /// The data file's `Last-Modified`, to ask "has it changed?" next time.
    pub last_modified: Option<String>,
    /// True when this is an older saved copy because the refresh failed.
    pub stale: bool,
}

/// Just the parts of Community Dragon's TFT file we read. Everything else is ignored.
#[derive(Deserialize)]
struct RawData {
    #[serde(default)]
    items: Vec<RawItem>,
    #[serde(default, rename = "setData")]
    set_data: Value,
    #[serde(default)]
    sets: Value,
}

#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct RawItem {
    #[serde(rename = "apiName")]
    api_name: String,
    name: Option<String>,
    icon: Option<String>,
    composition: Vec<String>,
    tags: Vec<String>,
}

struct CurrentSet {
    number: u32,
    name: String,
    /// The set's own item list, when the file has one.
    items: Option<HashSet<String>>,
}

fn as_u32(v: &Value) -> Option<u32> {
    v.as_u64()
        .map(|n| n as u32)
        .or_else(|| v.as_str()?.parse().ok())
}

/// The live set is the highest-numbered standard set (mutator `TFTSet<N>`).
/// Modes like Double Up or Hyper Roll have other mutators and are skipped.
fn current_set(data: &RawData) -> Option<CurrentSet> {
    let entries: Vec<&Value> = match &data.set_data {
        Value::Array(a) => a.iter().collect(),
        Value::Object(o) => o.values().collect(),
        _ => Vec::new(),
    };
    let number_of = |e: &Value| e.get("number").and_then(as_u32);
    let standard = |e: &Value| {
        let m = e.get("mutator").and_then(Value::as_str);
        matches!((number_of(e), m), (Some(n), Some(m)) if m == format!("TFTSet{n}"))
    };
    let best: Option<&Value> = entries
        .iter()
        .copied()
        .filter(|e| standard(e))
        .max_by_key(|e| number_of(e))
        .or_else(|| entries.iter().copied().max_by_key(|e| number_of(e)));

    let from_sets = || {
        let o = data.sets.as_object()?;
        o.keys().filter_map(|k| k.parse::<u32>().ok()).max()
    };
    let number = best.and_then(number_of).or_else(from_sets)?;

    let items = best
        .and_then(|e| e.get("items"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect::<HashSet<_>>()
        })
        .filter(|s| !s.is_empty());

    // `sets` has the friendly name ("Into the Arcane"); setData's is often "Set13".
    let name = data
        .sets
        .get(number.to_string())
        .and_then(|s| s.get("name"))
        .and_then(Value::as_str)
        .or_else(|| best.and_then(|e| e.get("name")).and_then(Value::as_str))
        .unwrap_or_default()
        .to_string();

    Some(CurrentSet {
        number,
        name,
        items,
    })
}

fn clean_name(name: &str) -> Option<String> {
    let name = name.trim();
    // Placeholder or internal entries have no name or template text.
    if name.is_empty() || name.contains('@') || name.contains("tft_item_name") {
        None
    } else {
        Some(name.to_string())
    }
}

fn component_rank(api_name: &str) -> usize {
    COMPONENT_ORDER
        .iter()
        .position(|c| *c == api_name)
        .unwrap_or(COMPONENT_ORDER.len())
}

/// Turns Community Dragon's file into the current set's recipe list (without icons).
fn build_recipes(data: &RawData) -> Result<TftRecipes, String> {
    let set = current_set(data).ok_or("Couldn't find the current TFT set in the data.")?;
    let by_name: HashMap<&str, &RawItem> = data
        .items
        .iter()
        .map(|i| (i.api_name.as_str(), i))
        .collect();
    let set_prefix = format!("TFT{}_", set.number);

    let in_set = |item: &RawItem| match &set.items {
        Some(list) => list.contains(&item.api_name),
        // No item list in the file: shared items plus this set's own (emblems).
        None => item.api_name.starts_with("TFT_Item_") || item.api_name.starts_with(&set_prefix),
    };
    let is_component = |api: &str| {
        by_name
            .get(api)
            .is_some_and(|i| i.tags.iter().any(|t| t == "component") && i.composition.is_empty())
    };

    // One item per pair of components. Old sets' items stay in the file, so
    // when two share a recipe, prefer the one in this set's list, then the one
    // with this set's prefix, then the later one in the file (usually newer).
    let mut by_pair: HashMap<(String, String), (u8, &RawItem)> = HashMap::new();
    for item in &data.items {
        let [a, b] = item.composition.as_slice() else {
            continue;
        };
        if !in_set(item) || clean_name(item.name.as_deref().unwrap_or("")).is_none() {
            continue;
        }
        if !is_component(a) || !is_component(b) {
            continue;
        }
        let mut pair = [a.clone(), b.clone()];
        pair.sort_by_key(|c| (component_rank(c), c.clone()));
        let score = u8::from(
            set.items
                .as_ref()
                .is_some_and(|l| l.contains(&item.api_name)),
        ) * 2
            + u8::from(item.api_name.starts_with(&set_prefix));
        let key = (pair[0].clone(), pair[1].clone());
        match by_pair.get(&key) {
            Some((s, _)) if *s > score => {}
            _ => {
                by_pair.insert(key, (score, item));
            }
        }
    }
    if by_pair.is_empty() {
        return Err("The TFT data had no item recipes for the current set.".into());
    }

    let to_item = |raw: &RawItem| TftItem {
        api_name: raw.api_name.clone(),
        name: clean_name(raw.name.as_deref().unwrap_or("")).unwrap_or_else(|| raw.api_name.clone()),
        icon_path: raw.icon.clone().unwrap_or_default(),
        icon: String::new(),
    };

    let mut component_names: Vec<&str> = by_pair
        .keys()
        .flat_map(|(a, b)| [a.as_str(), b.as_str()])
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    component_names.sort_by_key(|c| (component_rank(c), c.to_string()));
    let components = component_names
        .iter()
        .filter_map(|c| by_name.get(c).map(|r| to_item(r)))
        .collect();

    let mut recipes: Vec<Recipe> = by_pair
        .into_iter()
        .map(|((a, b), (_, item))| Recipe {
            from: [a, b],
            item: to_item(item),
        })
        .collect();
    recipes.sort_by_key(|r| {
        (
            component_rank(&r.from[0]),
            component_rank(&r.from[1]),
            r.from.clone(),
        )
    });

    Ok(TftRecipes {
        version: CACHE_VERSION,
        set_number: set.number,
        set_name: set.name,
        components,
        recipes,
        ..Default::default()
    })
}

/// `ASSETS/Maps/TFT/Icons/Items/X.TFT_Set13.tex` →
/// `https://raw.communitydragon.org/latest/game/assets/maps/tft/icons/items/x.tft_set13.png`
fn icon_url(icon_path: &str) -> Option<String> {
    let path = icon_path.trim().to_lowercase();
    if path.is_empty()
        || !path.starts_with("assets/")
        || path.contains("..")
        || !path
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c))
    {
        return None;
    }
    let stem = path
        .strip_suffix(".tex")
        .or_else(|| path.strip_suffix(".dds"))
        .or_else(|| path.strip_suffix(".png"))?;
    Some(format!("{ICON_BASE}{stem}.png"))
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub struct TftItemsClient {
    http: reqwest::Client,
    memory: Mutex<Option<TftRecipes>>,
}

impl TftItemsClient {
    pub fn new() -> reqwest::Result<Self> {
        let http = reqwest::Client::builder()
            .https_only(true)
            // Only follow redirects that stay on Community Dragon.
            .redirect(reqwest::redirect::Policy::custom(|attempt| {
                if attempt.previous().len() < 3 && attempt.url().host_str() == Some(HOST) {
                    attempt.follow()
                } else {
                    attempt.stop()
                }
            }))
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(120))
            .user_agent(concat!("Overylay/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            memory: Mutex::new(None),
        })
    }

    /// The current set's recipes. Uses the saved copy if it's recent, unless `refresh`.
    pub async fn recipes(&self, app: &AppHandle, refresh: bool) -> Result<TftRecipes, String> {
        // One caller at a time, so opening both windows downloads only once.
        let mut memory = self.memory.lock().await;
        if memory.is_none() {
            *memory = load(app);
        }
        let saved = memory.clone();
        let fresh = saved.as_ref().is_some_and(|s| {
            !s.stale && now().saturating_sub(s.checked_at) < REFRESH_AFTER.as_secs()
        });
        if fresh && !refresh {
            return Ok(saved.unwrap());
        }

        match self.download(saved.as_ref()).await {
            Ok(recipes) => {
                save(app, &recipes);
                *memory = Some(recipes.clone());
                Ok(recipes)
            }
            Err(e) => match saved {
                Some(mut old) => {
                    eprintln!("Couldn't refresh TFT item recipes, using the saved copy: {e}");
                    old.stale = true;
                    *memory = Some(old.clone());
                    Ok(old)
                }
                None => Err(e),
            },
        }
    }

    async fn download(&self, saved: Option<&TftRecipes>) -> Result<TftRecipes, String> {
        let mut req = self.http.get(DATA_URL);
        if let Some(lm) = saved.and_then(|s| s.last_modified.as_deref()) {
            req = req.header(reqwest::header::IF_MODIFIED_SINCE, lm);
        }
        let mut resp = req
            .send()
            .await
            .map_err(|e| format!("Couldn't reach Community Dragon: {e}"))?;

        if resp.status() == reqwest::StatusCode::NOT_MODIFIED
            && let Some(old) = saved
        {
            let mut same = old.clone();
            same.checked_at = now();
            same.stale = false;
            return Ok(same);
        }
        if !resp.status().is_success() {
            return Err(format!("Community Dragon answered {}.", resp.status()));
        }
        if resp
            .content_length()
            .is_some_and(|n| n as usize > MAX_DATA_BYTES)
        {
            return Err("The TFT data file is unexpectedly large.".into());
        }
        let last_modified = resp
            .headers()
            .get(reqwest::header::LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .map(String::from);

        let mut body = Vec::new();
        while let Some(chunk) = resp
            .chunk()
            .await
            .map_err(|e| format!("The TFT data download was cut off: {e}"))?
        {
            if body.len() + chunk.len() > MAX_DATA_BYTES {
                return Err("The TFT data file is unexpectedly large.".into());
            }
            body.extend_from_slice(&chunk);
        }
        let data: RawData = serde_json::from_slice(&body)
            .map_err(|e| format!("Couldn't read the TFT data: {e}"))?;
        drop(body);

        let mut recipes = build_recipes(&data)?;
        recipes.checked_at = now();
        recipes.last_modified = last_modified;
        self.fill_icons(&mut recipes, saved).await;
        Ok(recipes)
    }

    /// Downloads item icons, reusing saved ones whose game path hasn't changed.
    async fn fill_icons(&self, recipes: &mut TftRecipes, saved: Option<&TftRecipes>) {
        let mut known: HashMap<String, String> = HashMap::new();
        if let Some(s) = saved {
            for i in s.components.iter().chain(s.recipes.iter().map(|r| &r.item)) {
                if !i.icon.is_empty() {
                    known.insert(i.icon_path.clone(), i.icon.clone());
                }
            }
        }
        let items = recipes
            .components
            .iter_mut()
            .chain(recipes.recipes.iter_mut().map(|r| &mut r.item));
        for item in items {
            if let Some(icon) = known.get(&item.icon_path) {
                item.icon = icon.clone();
                continue;
            }
            if let Some(icon) = self.icon(&item.icon_path).await {
                known.insert(item.icon_path.clone(), icon.clone());
                item.icon = icon;
            }
        }
    }

    async fn icon(&self, icon_path: &str) -> Option<String> {
        let url = icon_url(icon_path)?;
        let resp = self.http.get(url).send().await.ok()?;
        if !resp.status().is_success()
            || resp
                .content_length()
                .is_some_and(|n| n as usize > MAX_ICON_BYTES)
        {
            return None;
        }
        let bytes = resp.bytes().await.ok()?;
        if bytes.len() > MAX_ICON_BYTES || !bytes.starts_with(b"\x89PNG") {
            return None;
        }
        Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        ))
    }
}

fn cache_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(FILE_NAME))
}

fn load(app: &AppHandle) -> Option<TftRecipes> {
    let text = fs::read_to_string(cache_path(app)?).ok()?;
    let saved: TftRecipes = serde_json::from_str(&text).ok()?;
    (saved.version == CACHE_VERSION && !saved.recipes.is_empty()).then_some(saved)
}

fn save(app: &AppHandle, recipes: &TftRecipes) {
    let Some(path) = cache_path(app) else { return };
    let result = (|| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(recipes)?)?;
        fs::rename(&tmp, &path)
    })();
    if let Err(e) = result {
        eprintln!("Couldn't save the TFT item recipes: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn item(api: &str, name: &str, from: &[&str]) -> Value {
        json!({
            "apiName": api,
            "name": name,
            "icon": format!("ASSETS/Maps/TFT/Icons/Items/{api}.TFT_Set20.tex"),
            "composition": from,
            "tags": if from.is_empty() { vec!["component"] } else { vec![] },
            "effects": {},
            "unique": false,
        })
    }

    fn sample(set_items: Option<Vec<&str>>) -> RawData {
        let mut set20 = json!({ "number": 20, "mutator": "TFTSet20", "name": "Set20" });
        if let Some(list) = set_items {
            set20["items"] = json!(list);
        }
        serde_json::from_value(json!({
            "items": [
                item("TFT_Item_BFSword", "B.F. Sword", &[]),
                item("TFT_Item_RecurveBow", "Recurve Bow", &[]),
                item("TFT_Item_Spatula", "Spatula", &[]),
                // An old set's item with the same recipe as Deathblade.
                item("TFT_Item_OldBlade", "Old Blade", &["TFT_Item_BFSword", "TFT_Item_BFSword"]),
                item("TFT_Item_Deathblade", "Deathblade", &["TFT_Item_BFSword", "TFT_Item_BFSword"]),
                item("TFT_Item_GiantSlayer", "Giant Slayer", &["TFT_Item_RecurveBow", "TFT_Item_BFSword"]),
                item("TFT20_Item_HeroEmblemItem", "Hero Emblem", &["TFT_Item_Spatula", "TFT_Item_BFSword"]),
                item("TFT19_Item_OldEmblemItem", "Old Emblem", &["TFT_Item_Spatula", "TFT_Item_RecurveBow"]),
                item("TFT_Item_Blank", "", &["TFT_Item_RecurveBow", "TFT_Item_RecurveBow"]),
                { "apiName": "TFT_Item_Radiant", "name": "Radiant", "composition": [], "tags": [] },
            ],
            "setData": [
                { "number": 19, "mutator": "TFTSet19", "name": "Set19" },
                { "number": 21, "mutator": "TFTSet21_PairsMode", "name": "Double Up" },
                set20,
            ],
            "sets": { "19": { "name": "Old Set" }, "20": { "name": "New Set" } },
        }))
        .unwrap()
    }

    fn summary(r: &TftRecipes) -> Vec<String> {
        r.recipes
            .iter()
            .map(|r| format!("{}+{}={}", r.from[0], r.from[1], r.item.name))
            .collect()
    }

    #[test]
    fn picks_the_live_set_and_its_items() {
        let data = sample(Some(vec![
            "TFT_Item_Deathblade",
            "TFT_Item_GiantSlayer",
            "TFT20_Item_HeroEmblemItem",
        ]));
        let r = build_recipes(&data).unwrap();
        assert_eq!((r.set_number, r.set_name.as_str()), (20, "New Set"));
        assert_eq!(
            summary(&r),
            [
                "TFT_Item_BFSword+TFT_Item_BFSword=Deathblade",
                "TFT_Item_BFSword+TFT_Item_RecurveBow=Giant Slayer",
                "TFT_Item_BFSword+TFT_Item_Spatula=Hero Emblem",
            ]
        );
        let names: Vec<_> = r.components.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["B.F. Sword", "Recurve Bow", "Spatula"]);
    }

    #[test]
    fn without_a_set_item_list_it_skips_old_sets_and_keeps_one_per_recipe() {
        let r = build_recipes(&sample(None)).unwrap();
        let s = summary(&r);
        assert!(s.contains(&"TFT_Item_BFSword+TFT_Item_Spatula=Hero Emblem".to_string()));
        assert!(
            !s.iter()
                .any(|x| x.contains("Old Emblem") || x.contains("Radiant"))
        );
        // Same recipe twice: the later entry (usually the newer item) wins.
        assert!(s.contains(&"TFT_Item_BFSword+TFT_Item_BFSword=Deathblade".to_string()));
        assert_eq!(s.len(), 3);
    }

    #[test]
    fn falls_back_to_the_sets_key_for_the_set_number() {
        let data: RawData = serde_json::from_value(json!({
            "items": [
                item("TFT_Item_BFSword", "B.F. Sword", &[]),
                item("TFT_Item_Deathblade", "Deathblade", &["TFT_Item_BFSword", "TFT_Item_BFSword"]),
            ],
            "sets": { "7": { "name": "Seven" }, "12": { "name": "Twelve" } },
        }))
        .unwrap();
        let r = build_recipes(&data).unwrap();
        assert_eq!(
            (r.set_number, r.set_name.as_str(), r.recipes.len()),
            (12, "Twelve", 1)
        );
    }

    #[test]
    fn no_recipes_is_an_error() {
        let data: RawData =
            serde_json::from_value(json!({ "items": [], "sets": { "1": {} } })).unwrap();
        assert!(build_recipes(&data).is_err());
    }

    #[test]
    fn icon_urls() {
        assert_eq!(
            icon_url("ASSETS/Maps/TFT/Icons/Items/Hexcore/TFT_Item_BFSword.TFT_Set13.tex")
                .as_deref(),
            Some(
                "https://raw.communitydragon.org/latest/game/assets/maps/tft/icons/items/hexcore/tft_item_bfsword.tft_set13.png"
            )
        );
        assert_eq!(icon_url(""), None);
        assert_eq!(icon_url("ASSETS/../../etc/passwd.tex"), None);
        assert_eq!(icon_url("https://evil.example/x.tex"), None);
        assert_eq!(icon_url("ASSETS/x y.tex"), None);
    }

    #[test]
    fn saved_copies_round_trip() {
        let mut r = build_recipes(&sample(None)).unwrap();
        r.checked_at = 5;
        r.last_modified = Some("Tue, 01 Dec 2026 00:00:00 GMT".into());
        let back: TftRecipes = serde_json::from_slice(&serde_json::to_vec(&r).unwrap()).unwrap();
        assert_eq!(back, r);
    }
}
