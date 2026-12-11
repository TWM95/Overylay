//! TFT item tier list and augment list, from OP.GG's public MCP server (the
//! same open endpoint, with no API key, that `opgg.rs` uses for League builds).
//!
//! Item tiers: OP.GG publishes, for every champion in the current set, how
//! often each set of three items was built on it and the average placement.
//! We add those up per item and rank items within their kind (craftable,
//! artifact, emblem, support) by average placement: the best 15% are S, the
//! next 25% A, the next 35% B and the rest C. Items with very few games are
//! left out so one lucky game can't make an S.
//!
//! Augments: OP.GG lists every augment with its rarity (Silver, Gold,
//! Prismatic). It publishes no augment stats, and we show none: Riot doesn't
//! allow win rates for Legends or Legend-based augments anywhere, and this
//! keeps us clear of that.
//!
//! None of this looks at a game in progress. It's a pre-game reference only,
//! shown in the main window.
//!
//! The result is saved in `tft-tiers.json` in the app's config folder,
//! refreshed at most every 12 hours, and the saved copy is used if OP.GG can't
//! be reached.

use crate::opgg::OpggClient;
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
use tokio::sync::Mutex;

const FILE_NAME: &str = "tft-tiers.json";
const CACHE_VERSION: u32 = 1;
const REFRESH_AFTER: Duration = Duration::from_secs(12 * 60 * 60);
const BUILD_TOOL: &str = "tft_get_champion_item_build";
/// How many champions to ask OP.GG about at once.
const PARALLEL: usize = 6;
/// Items with fewer games than this share of their kind's median are left out.
const MIN_SHARE_OF_MEDIAN: f64 = 0.05;
/// Item kinds we rank, in the order they're shown.
const CATEGORIES: &[&str] = &["core", "artifact", "emblem", "support"];

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemTier {
    pub api_name: String,
    pub name: String,
    /// `core` (craftable), `artifact`, `emblem` or `support`.
    pub category: String,
    /// The two components, for craftable items.
    pub components: Vec<String>,
    /// `S`, `A`, `B` or `C`.
    pub tier: String,
    pub avg_placement: f64,
    /// 0 to 1.
    pub top4_rate: f64,
    pub games: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Augment {
    pub api_name: String,
    pub name: String,
    /// Plain text; line breaks as `\n`.
    pub desc: String,
    /// `silver`, `gold` or `prismatic`.
    pub rarity: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TftTiers {
    pub version: u32,
    /// OP.GG's patch label, e.g. `19.1c`.
    pub patch: String,
    /// Best first within each category.
    pub items: Vec<ItemTier>,
    pub augments: Vec<Augment>,
    /// Games behind the item numbers.
    pub games: u64,
    /// Unix seconds when OP.GG was last checked.
    pub checked_at: u64,
    /// True when this is an older saved copy because the refresh failed.
    pub stale: bool,
}

#[derive(Default)]
struct Totals {
    games: u64,
    placement_sum: f64,
    top4: u64,
}

struct ItemInfo {
    name: String,
    category: String,
    components: Vec<String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn as_u64(v: Option<&Value>) -> u64 {
    v.and_then(|v| v.as_u64().or_else(|| v.as_f64().map(|f| f.max(0.0) as u64)))
        .unwrap_or(0)
}

/// `tft_list_item_combinations` → item names and kinds by api name.
fn item_infos(value: &Value) -> HashMap<String, ItemInfo> {
    let mut out = HashMap::new();
    for item in value
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let (Some(api), Some(name)) = (
            item.get("apiName").and_then(Value::as_str),
            item.get("name").and_then(Value::as_str),
        ) else {
            continue;
        };
        let category = item.get("category").and_then(Value::as_str).unwrap_or("");
        let components = item
            .get("composition")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        out.insert(
            api.to_string(),
            ItemInfo {
                name: name.trim().to_string(),
                category: category.to_string(),
                components,
            },
        );
    }
    out
}

/// Adds one champion's `tft_get_champion_item_build` answer to the per-item totals.
fn add_builds(totals: &mut HashMap<String, Totals>, value: &Value) {
    for build in value
        .get("data")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let count = as_u64(build.get("itemCount"));
        let Some(avg) = build.get("avgPlacement").and_then(Value::as_f64) else {
            continue;
        };
        if count == 0 || !(1.0..=8.0).contains(&avg) {
            continue;
        }
        let top4 = as_u64(build.get("top4Count")).min(count);
        let items: HashSet<&str> = build
            .get("itemNames")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        for item in items {
            let t = totals.entry(item.to_string()).or_default();
            t.games += count;
            t.placement_sum += avg * count as f64;
            t.top4 += top4;
        }
    }
}

fn tier_for(rank: usize, len: usize) -> &'static str {
    let share = (rank as f64 + 0.5) / len as f64;
    match share {
        s if s <= 0.15 => "S",
        s if s <= 0.40 => "A",
        s if s <= 0.75 => "B",
        _ => "C",
    }
}

/// Totals → ranked items, best first within each category.
fn rank_items(
    totals: &HashMap<String, Totals>,
    infos: &HashMap<String, ItemInfo>,
) -> Vec<ItemTier> {
    let mut out = Vec::new();
    for &category in CATEGORIES {
        let mut rows: Vec<ItemTier> = totals
            .iter()
            .filter_map(|(api, t)| {
                let info = infos.get(api)?;
                (info.category == category && t.games > 0 && !info.name.is_empty()).then(|| {
                    ItemTier {
                        api_name: api.clone(),
                        name: info.name.clone(),
                        category: category.to_string(),
                        components: info.components.clone(),
                        tier: String::new(),
                        avg_placement: t.placement_sum / t.games as f64,
                        top4_rate: t.top4 as f64 / t.games as f64,
                        games: t.games,
                    }
                })
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        let mut counts: Vec<u64> = rows.iter().map(|r| r.games).collect();
        counts.sort_unstable();
        let median = counts[counts.len() / 2] as f64;
        rows.retain(|r| r.games as f64 >= median * MIN_SHARE_OF_MEDIAN);
        rows.sort_by(|a, b| {
            a.avg_placement
                .total_cmp(&b.avg_placement)
                .then_with(|| b.games.cmp(&a.games))
        });
        let len = rows.len();
        for (i, r) in rows.iter_mut().enumerate() {
            r.avg_placement = (r.avg_placement * 100.0).round() / 100.0;
            r.top4_rate = (r.top4_rate * 1000.0).round() / 1000.0;
            r.tier = tier_for(i, len).to_string();
        }
        out.extend(rows);
    }
    out
}

/// `<br>` → line break, other tags dropped, a few entities decoded.
fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        match rest[start..].find('>') {
            Some(end) => {
                let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
                if tag.starts_with("br") {
                    out.push('\n');
                }
                rest = &rest[start + end + 1..];
            }
            None => {
                out.push('<');
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    let out = out
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    out.lines()
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .replace("\n\n\n", "\n\n")
}

/// `tft_list_augments` (a table of headers and rows) → augments, Prismatic first.
fn augments(value: &Value) -> Vec<Augment> {
    let headers: Vec<&str> = value
        .get("headers")
        .and_then(Value::as_array)
        .map(|h| h.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let col = |name: &str| headers.iter().position(|h| *h == name);
    let (Some(api), Some(name)) = (col("apiName"), col("name")) else {
        return Vec::new();
    };
    let (desc, tier) = (col("desc"), col("tier"));
    let cell = |row: &Vec<Value>, i: Option<usize>| {
        i.and_then(|i| row.get(i))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let mut seen = HashSet::new();
    let mut out: Vec<Augment> = value
        .get("rows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_array)
        .filter_map(|row| {
            let name = cell(row, Some(name));
            let api_name = cell(row, Some(api));
            let rarity = match cell(row, tier).to_ascii_lowercase().as_str() {
                "prism" | "prismatic" => "prismatic",
                "gold" => "gold",
                "silver" => "silver",
                _ => return None,
            };
            if name.is_empty() || name.contains('@') || !seen.insert(api_name.clone()) {
                return None;
            }
            Some(Augment {
                api_name,
                name,
                desc: plain_text(&cell(row, desc)),
                rarity: rarity.to_string(),
            })
        })
        .collect();
    let order = |r: &str| match r {
        "prismatic" => 0,
        "gold" => 1,
        _ => 2,
    };
    out.sort_by(|a, b| {
        order(&a.rarity)
            .cmp(&order(&b.rarity))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    out
}

pub struct TftTiersClient {
    memory: Mutex<Option<TftTiers>>,
}

impl TftTiersClient {
    pub fn new() -> Self {
        Self {
            memory: Mutex::new(None),
        }
    }

    /// The tier list. Uses the saved copy if it's recent, unless `refresh`.
    pub async fn tiers(
        &self,
        app: &AppHandle,
        opgg: &OpggClient,
        refresh: bool,
    ) -> Result<TftTiers, String> {
        // One caller at a time, so a double click downloads only once.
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
        match download(opgg).await {
            Ok(tiers) => {
                save(app, &tiers);
                *memory = Some(tiers.clone());
                Ok(tiers)
            }
            Err(e) => match saved {
                Some(mut old) => {
                    eprintln!("Couldn't refresh the TFT tier list, using the saved copy: {e}");
                    old.stale = true;
                    *memory = Some(old.clone());
                    Ok(old)
                }
                None => Err(e),
            },
        }
    }
}

async fn download(opgg: &OpggClient) -> Result<TftTiers, String> {
    let lang = json!({ "lang": "en_US" });
    let items = opgg
        .call_tool("tft_list_item_combinations", lang.clone())
        .await?;
    let infos = item_infos(&items);
    if infos.is_empty() {
        return Err("OP.GG sent no TFT items.".into());
    }
    let champions = opgg.tool_arg_values(BUILD_TOOL, "champion_id").await?;

    let total = champions.len();
    let calls: Vec<_> = champions
        .into_iter()
        .map(|c| async move {
            opgg.call_tool(BUILD_TOOL, json!({ "champion_id": c }))
                .await
        })
        .collect();
    let answers: Vec<Result<Value, String>> = stream::iter(calls)
        .buffer_unordered(PARALLEL)
        .collect()
        .await;
    let mut totals = HashMap::new();
    let mut ok = 0usize;
    let mut last_err = None;
    for answer in answers {
        match answer {
            Ok(v) => {
                ok += 1;
                add_builds(&mut totals, &v);
            }
            Err(e) => last_err = Some(e),
        }
    }
    // A few champions failing is fine; most of them failing isn't.
    if ok * 2 < total {
        return Err(last_err.unwrap_or_else(|| "OP.GG sent no item stats.".into()));
    }
    let ranked = rank_items(&totals, &infos);
    if ranked.is_empty() {
        return Err("OP.GG sent no item stats for this set.".into());
    }

    // The augment list is nice to have: the item tiers still work without it.
    let augments = match opgg.call_tool("tft_list_augments", lang).await {
        Ok(v) => augments(&v),
        Err(e) => {
            eprintln!("Couldn't get the TFT augment list: {e}");
            Vec::new()
        }
    };

    let games = ranked
        .iter()
        .filter(|i| i.category == "core")
        .map(|i| i.games)
        .max()
        .unwrap_or(0);
    Ok(TftTiers {
        version: CACHE_VERSION,
        patch: items
            .get("version")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        items: ranked,
        augments,
        games,
        checked_at: now(),
        stale: false,
    })
}

fn cache_path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join(FILE_NAME))
}

fn load(app: &AppHandle) -> Option<TftTiers> {
    let text = fs::read_to_string(cache_path(app)?).ok()?;
    let saved: TftTiers = serde_json::from_str(&text).ok()?;
    (saved.version == CACHE_VERSION && !saved.items.is_empty()).then_some(saved)
}

fn save(app: &AppHandle, tiers: &TftTiers) {
    let Some(path) = cache_path(app) else { return };
    let result = (|| -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, serde_json::to_vec(tiers)?)?;
        fs::rename(&tmp, &path)
    })();
    if let Err(e) = result {
        eprintln!("Couldn't save the TFT tier list: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn infos() -> HashMap<String, ItemInfo> {
        item_infos(&json!({ "set": 19, "version": "19.1c", "data": [
            { "apiName": "DA_A", "name": "Alpha", "category": "core", "composition": ["Sword", "Bow"] },
            { "apiName": "DA_B", "name": "Bravo", "category": "core", "composition": ["Sword", "Rod"] },
            { "apiName": "DA_C", "name": "Charlie", "category": "core", "composition": [] },
            { "apiName": "DA_D", "name": "Delta", "category": "core", "composition": [] },
            { "apiName": "DA_Rare", "name": "Rare", "category": "core", "composition": [] },
            { "apiName": "DA_Art", "name": "Artifact", "category": "artifact" },
            { "apiName": "DA_Rad", "name": "Radiant", "category": "radiant" },
        ]}))
    }

    fn builds() -> Value {
        json!({ "data": [
            { "itemNames": ["DA_A", "DA_B", "DA_C"], "itemCount": 1000, "top4Count": 700, "avgPlacement": 3.0 },
            { "itemNames": ["DA_A", "DA_D", "DA_D"], "itemCount": 1000, "top4Count": 500, "avgPlacement": 4.0 },
            { "itemNames": ["DA_C", "DA_D", "DA_Art"], "itemCount": 500, "top4Count": 200, "avgPlacement": 5.0 },
            { "itemNames": ["DA_Rare", "DA_Rad"], "itemCount": 10, "top4Count": 10, "avgPlacement": 1.0 },
            { "itemNames": ["DA_B"], "itemCount": 5, "top4Count": 0, "avgPlacement": 99.0 },
        ]})
    }

    #[test]
    fn ranks_items_by_average_placement() {
        let mut totals = HashMap::new();
        add_builds(&mut totals, &builds());
        // A duplicate item in one build counts once.
        assert_eq!(totals["DA_D"].games, 1500);
        let ranked = rank_items(&totals, &infos());
        let core: Vec<_> = ranked
            .iter()
            .filter(|i| i.category == "core")
            .map(|i| (i.name.as_str(), i.tier.as_str(), i.avg_placement))
            .collect();
        // Bravo 3.0, Alpha 3.5, Charlie 3.67, Delta 4.33. "Rare" has too few games.
        assert_eq!(
            core,
            [
                ("Bravo", "S", 3.0),
                ("Alpha", "A", 3.5),
                ("Charlie", "B", 3.67),
                ("Delta", "C", 4.33)
            ]
        );
        assert_eq!(
            ranked
                .iter()
                .find(|i| i.name == "Alpha")
                .unwrap()
                .components,
            ["Sword", "Bow"]
        );
        assert!(ranked.iter().any(|i| i.category == "artifact"));
        assert!(!ranked.iter().any(|i| i.category == "radiant"));
    }

    #[test]
    fn tiers_split_by_share() {
        let tiers: Vec<_> = (0..20).map(|i| tier_for(i, 20)).collect();
        assert_eq!(tiers.iter().filter(|t| **t == "S").count(), 3);
        assert_eq!(tiers.iter().filter(|t| **t == "A").count(), 5);
        assert_eq!(tiers.iter().filter(|t| **t == "B").count(), 7);
        assert_eq!(tiers.iter().filter(|t| **t == "C").count(), 5);
    }

    #[test]
    fn reads_the_augment_table() {
        let v = json!({
            "headers": ["apiName", "desc", "name", "tier", "imageUrl"],
            "rows": [
                ["DA_1", "Gain gold.<br><br>Then more &amp; more.", "Rich", "gold", "x"],
                ["DA_2", "Big.", "Huge", "prism", "x"],
                ["DA_3", "Small.", "Tiny", "silver", "x"],
                ["DA_3", "Dupe.", "Tiny", "silver", "x"],
                ["DA_4", "Odd.", "@Placeholder@", "gold", "x"],
                ["DA_5", "Odd.", "Mystery", "bronze", "x"],
            ],
        });
        let a = augments(&v);
        let names: Vec<_> = a
            .iter()
            .map(|a| (a.name.as_str(), a.rarity.as_str()))
            .collect();
        assert_eq!(
            names,
            [("Huge", "prismatic"), ("Rich", "gold"), ("Tiny", "silver")]
        );
        assert_eq!(a[1].desc, "Gain gold.\n\nThen more & more.");
    }

    #[test]
    fn plain_text_handles_tags() {
        assert_eq!(plain_text("a<br/>b <b>c</b> < d"), "a\nb c < d");
        assert_eq!(plain_text("x<br><br><br>y"), "x\n\ny");
    }

    /// Talks to the real OP.GG. Run with `cargo test -- --ignored live_opgg`.
    #[tokio::test]
    #[ignore]
    async fn live_opgg() {
        let opgg = OpggClient::new().unwrap();
        let t = download(&opgg).await.unwrap();
        let core: Vec<_> = t.items.iter().filter(|i| i.category == "core").collect();
        assert!(core.len() > 20, "{} craftable items", core.len());
        assert!(t.augments.len() > 50);
        for i in &core {
            println!("{} {:.2} {} {}", i.tier, i.avg_placement, i.games, i.name);
        }
        println!(
            "patch {} games {} augments {}",
            t.patch,
            t.games,
            t.augments.len()
        );
    }

    #[test]
    fn saved_copies_round_trip() {
        let mut totals = HashMap::new();
        add_builds(&mut totals, &builds());
        let t = TftTiers {
            version: CACHE_VERSION,
            patch: "19.1c".into(),
            items: rank_items(&totals, &infos()),
            augments: Vec::new(),
            games: 5,
            checked_at: 7,
            stale: false,
        };
        let back: TftTiers = serde_json::from_slice(&serde_json::to_vec(&t).unwrap()).unwrap();
        assert_eq!(back, t);
    }
}
