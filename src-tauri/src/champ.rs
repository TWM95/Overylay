//! League champ select: which champion you locked, Riot's own recommended rune
//! pages for it, and importing one of those pages into the client.
//!
//! Everything here goes through the League client on this PC (see `league.rs`).

use crate::league::Lcu;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;

/// Pages this app creates start with this, so it can reuse them next time.
pub const PAGE_PREFIX: &str = "Overylay: ";
/// The client rejects longer rune page names.
const MAX_PAGE_NAME: usize = 25;

/// Your pick in the current champ select.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectPick {
    /// 0 until you hover or pick a champion.
    pub champion_id: i64,
    /// True once the pick is locked in (or assigned, as in ARAM).
    pub locked: bool,
    /// `top`, `jungle`, `middle`, `bottom`, `utility`, or empty in blind pick and ARAM.
    pub position: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    local_player_cell_id: i64,
    #[serde(default)]
    my_team: Vec<TeamMember>,
    #[serde(default)]
    actions: Vec<Vec<Action>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TeamMember {
    cell_id: i64,
    #[serde(default)]
    champion_id: i64,
    #[serde(default)]
    assigned_position: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Action {
    actor_cell_id: i64,
    #[serde(default)]
    champion_id: i64,
    #[serde(default)]
    completed: bool,
    #[serde(rename = "type", default)]
    kind: String,
}

/// Reads your pick from `/lol-champ-select/v1/session`.
pub fn pick_from_session(session: &Value) -> Option<ChampSelectPick> {
    let s: Session = serde_json::from_value(session.clone()).ok()?;
    let me = s
        .my_team
        .iter()
        .find(|m| m.cell_id == s.local_player_cell_id)?;
    let my_picks: Vec<&Action> = s
        .actions
        .iter()
        .flatten()
        .filter(|a| a.actor_cell_id == s.local_player_cell_id && a.kind == "pick")
        .collect();
    let locked_pick = my_picks.iter().find(|a| a.completed && a.champion_id > 0);
    // ARAM and some other modes hand you a champion with no pick action.
    let locked = locked_pick.is_some() || (my_picks.is_empty() && me.champion_id > 0);
    let champion_id = locked_pick.map(|a| a.champion_id).unwrap_or(me.champion_id);
    Some(ChampSelectPick {
        champion_id,
        locked: locked && champion_id > 0,
        position: me.assigned_position.to_ascii_lowercase(),
    })
}

pub async fn fetch_pick(lcu: &Lcu<'_>) -> Option<ChampSelectPick> {
    let session = lcu.get("/lol-champ-select/v1/session").await.ok()?;
    pick_from_session(&session)
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Champion {
    pub id: i64,
    pub name: String,
    pub alias: String,
    #[serde(default)]
    pub square_portrait_path: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Perk {
    pub id: i64,
    pub name: String,
    pub icon_path: String,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SummonerSpell {
    pub id: i64,
    pub name: String,
    pub icon_path: String,
}

/// One of Riot's recommended rune pages, plus its summoner spells.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunePage {
    pub position: String,
    pub is_default: bool,
    pub primary_style_id: i64,
    pub sub_style_id: i64,
    /// Keystone first, then the rest of the primary tree, secondary tree, and shards.
    pub perks: Vec<Perk>,
    pub summoner_spells: Vec<SummonerSpell>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampRunes {
    pub champion: Champion,
    pub pages: Vec<RunePage>,
}

/// Riot's position names for the recommended-pages endpoint.
pub fn riot_position(position: &str) -> &'static str {
    match position {
        "top" => "TOP",
        "jungle" => "JUNGLE",
        "middle" => "MIDDLE",
        "bottom" => "BOTTOM",
        "utility" => "UTILITY",
        _ => "NONE",
    }
}

/// OP.GG's position name, or `None` when OP.GG should pick the champion's main role.
///
/// OP.GG wants a lane even for ARAM, where it ignores it, so ARAM asks for `mid`.
pub fn opgg_position(position: &str, game_mode: &str) -> Option<&'static str> {
    if game_mode != "ranked" {
        return Some("mid");
    }
    match position {
        "top" => Some("top"),
        "jungle" => Some("jungle"),
        "middle" => Some("mid"),
        "bottom" => Some("adc"),
        "utility" => Some("support"),
        _ => None,
    }
}

/// OP.GG's game mode for Riot's `gameMode`, or `None` when it has no builds for it.
///
/// ARAM: Mayhem (`KIWI`) is played on the ARAM map, so it uses OP.GG's ARAM builds.
/// URF, Arena (`CHERRY`) and the rest have none: OP.GG's server turns URF down.
pub fn opgg_game_mode(game_mode: &str) -> Option<&'static str> {
    match game_mode {
        "CLASSIC" => Some("ranked"),
        "ARAM" | "KIWI" => Some("aram"),
        _ => None,
    }
}

/// What to show when OP.GG has no item builds for a mode.
pub fn no_builds_note(game_mode: &str) -> String {
    let mode = match game_mode {
        "CHERRY" => "Arena",
        "URF" | "ARURF" => "URF",
        "NEXUSBLITZ" => "Nexus Blitz",
        "ONEFORALL" => "One for All",
        "ULTBOOK" => "Ultimate Spellbook",
        "STRAWBERRY" => "Swarm",
        _ => "this game mode",
    };
    format!("OP.GG doesn't have item builds for {mode}. Runes above still work.")
}

pub async fn champion(lcu: &Lcu<'_>, id: i64) -> Result<Champion, String> {
    let list = lcu
        .get("/lol-game-data/assets/v1/champion-summary.json")
        .await?;
    let list: Vec<Champion> = serde_json::from_value(list).map_err(|e| e.to_string())?;
    list.into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("Unknown champion {id}"))
}

pub async fn recommended_runes(
    lcu: &Lcu<'_>,
    champion_id: i64,
    position: &str,
    map_id: i64,
) -> Result<ChampRunes, String> {
    let champion = champion(lcu, champion_id).await?;
    let path = format!(
        "/lol-perks/v1/recommended-pages/champion/{champion_id}/position/{}/map/{map_id}",
        riot_position(position)
    );
    let raw = lcu.get(&path).await?;
    let spells = lcu
        .get("/lol-game-data/assets/v1/summoner-spells.json")
        .await
        .unwrap_or(Value::Null);
    Ok(ChampRunes {
        champion,
        pages: parse_recommended(&raw, &spells),
    })
}

fn str_field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Reads `/lol-perks/v1/recommended-pages/...`, default position first, at most 3 pages.
pub fn parse_recommended(raw: &Value, spells: &Value) -> Vec<RunePage> {
    let spell_by_id: HashMap<i64, &Value> = spells
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| Some((s.get("id")?.as_i64()?, s)))
                .collect()
        })
        .unwrap_or_default();

    let mut pages: Vec<RunePage> = raw
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let perks: Vec<Perk> = p
                .get("perks")?
                .as_array()?
                .iter()
                .filter_map(|k| {
                    Some(Perk {
                        id: k.get("id")?.as_i64()?,
                        name: str_field(k, "name"),
                        icon_path: str_field(k, "iconPath"),
                    })
                })
                .collect();
            if perks.len() != 9 {
                return None;
            }
            let summoner_spells = p
                .get("summonerSpellIds")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_i64)
                .map(|id| SummonerSpell {
                    id,
                    name: spell_by_id
                        .get(&id)
                        .map(|s| str_field(s, "name"))
                        .unwrap_or_default(),
                    icon_path: spell_by_id
                        .get(&id)
                        .map(|s| str_field(s, "iconPath"))
                        .unwrap_or_default(),
                })
                .collect();
            Some(RunePage {
                position: str_field(p, "position"),
                is_default: p
                    .get("isDefaultPosition")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                primary_style_id: p.get("primaryPerkStyleId")?.as_i64()?,
                sub_style_id: p.get("secondaryPerkStyleId")?.as_i64()?,
                perks,
                summoner_spells,
            })
        })
        .collect();
    pages.sort_by_key(|p| !p.is_default);
    pages.truncate(3);
    pages
}

/// Item names and icons, from the client's own game data.
pub async fn item_icons(lcu: &Lcu<'_>) -> Result<HashMap<i64, (String, String)>, String> {
    let items = lcu.get("/lol-game-data/assets/v1/items.json").await?;
    Ok(items
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|i| {
            Some((
                i.get("id")?.as_i64()?,
                (str_field(i, "name"), str_field(i, "iconPath")),
            ))
        })
        .collect())
}

/// Only the client's own game-data images may be fetched, nothing else.
///
/// `%` and backslashes are refused too: the URL parser turns `%2e%2e` into `..`
/// and a backslash into `/`, which would let a path climb out of
/// `/lol-game-data/assets/` to another client endpoint.
pub fn is_allowed_asset(path: &str) -> bool {
    path.starts_with("/lol-game-data/assets/")
        && path.is_ascii()
        && !path.contains(['?', '#', '%', '\\'])
        && !path.split('/').any(|seg| seg == "." || seg == "..")
        && !path.contains("..")
}

/// The rune page the UI asks us to import.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunePageInput {
    pub champion_name: String,
    pub primary_style_id: i64,
    pub sub_style_id: i64,
    pub perk_ids: Vec<i64>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
pub enum ImportResult {
    /// Made a new page.
    Created { page_name: String },
    /// Updated this app's earlier page, or the page you agreed to replace.
    Updated { page_name: String },
    /// No free page slot: ask before overwriting `replace_name`.
    NeedsReplace { replace_name: String },
}

pub fn page_name(champion: &str) -> String {
    format!("{PAGE_PREFIX}{champion}")
        .chars()
        .take(MAX_PAGE_NAME)
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
enum ImportPlan {
    Reuse(i64),
    Create,
    Ask(String),
    Replace(i64),
    NoEditablePage,
}

/// Decides where the page goes, never overwriting your own page without asking.
fn plan_import(pages: &[Value], can_add: bool, replace_current: bool) -> ImportPlan {
    let editable = |p: &&Value| p.get("isEditable").and_then(Value::as_bool) == Some(true);
    let id = |p: &Value| p.get("id").and_then(Value::as_i64);
    if let Some(p) = pages
        .iter()
        .filter(editable)
        .find(|p| str_field(p, "name").starts_with(PAGE_PREFIX))
        .and_then(id)
    {
        return ImportPlan::Reuse(p);
    }
    if can_add {
        return ImportPlan::Create;
    }
    let target = pages
        .iter()
        .filter(editable)
        .find(|p| p.get("current").and_then(Value::as_bool) == Some(true))
        .or_else(|| pages.iter().find(editable));
    match (target, replace_current) {
        (None, _) => ImportPlan::NoEditablePage,
        (Some(p), false) => ImportPlan::Ask(str_field(p, "name")),
        (Some(p), true) => id(p).map_or(ImportPlan::NoEditablePage, ImportPlan::Replace),
    }
}

pub async fn import_rune_page(
    lcu: &Lcu<'_>,
    page: &RunePageInput,
    replace_current: bool,
) -> Result<ImportResult, String> {
    if page.perk_ids.len() != 9 {
        return Err("A rune page needs exactly 9 runes.".into());
    }
    let name = page_name(&page.champion_name);
    let content = json!({
        "name": name,
        "primaryStyleId": page.primary_style_id,
        "subStyleId": page.sub_style_id,
        "selectedPerkIds": page.perk_ids,
        "current": true,
    });

    let pages = lcu.get("/lol-perks/v1/pages").await?;
    let pages = pages.as_array().cloned().unwrap_or_default();
    let can_add = lcu
        .get("/lol-perks/v1/inventory")
        .await
        .ok()
        .and_then(|i| i.get("canAddCustomPage").and_then(Value::as_bool))
        .unwrap_or(false);

    let target = match plan_import(&pages, can_add, replace_current) {
        ImportPlan::Create => {
            let created = lcu.send("POST", "/lol-perks/v1/pages", &content).await?;
            if let Some(id) = created.get("id").and_then(Value::as_i64) {
                lcu.send("PUT", "/lol-perks/v1/currentpage", &json!(id))
                    .await?;
            }
            return Ok(ImportResult::Created { page_name: name });
        }
        ImportPlan::Ask(replace_name) => return Ok(ImportResult::NeedsReplace { replace_name }),
        ImportPlan::NoEditablePage => {
            return Err("You have no editable rune page. Make one in the client first.".into());
        }
        ImportPlan::Reuse(id) | ImportPlan::Replace(id) => id,
    };

    let mut updated = pages
        .iter()
        .find(|p| p.get("id").and_then(Value::as_i64) == Some(target))
        .cloned()
        .unwrap_or_else(|| json!({ "id": target }));
    if let (Some(obj), Some(new)) = (updated.as_object_mut(), content.as_object()) {
        for (k, v) in new {
            obj.insert(k.clone(), v.clone());
        }
    }
    lcu.send("PUT", &format!("/lol-perks/v1/pages/{target}"), &updated)
        .await?;
    lcu.send("PUT", "/lol-perks/v1/currentpage", &json!(target))
        .await?;
    Ok(ImportResult::Updated { page_name: name })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_locked_pick() {
        let s = json!({
            "localPlayerCellId": 2,
            "myTeam": [
                {"cellId": 1, "championId": 99, "assignedPosition": "top"},
                {"cellId": 2, "championId": 103, "assignedPosition": "MIDDLE"}
            ],
            "actions": [[{"actorCellId": 2, "championId": 103, "completed": true, "type": "pick"}],
                        [{"actorCellId": 2, "championId": 55, "completed": true, "type": "ban"}]]
        });
        assert_eq!(
            pick_from_session(&s).unwrap(),
            ChampSelectPick {
                champion_id: 103,
                locked: true,
                position: "middle".into()
            }
        );
    }

    #[test]
    fn hover_is_not_locked() {
        let s = json!({
            "localPlayerCellId": 0,
            "myTeam": [{"cellId": 0, "championId": 0, "championPickIntent": 103, "assignedPosition": ""}],
            "actions": [[{"actorCellId": 0, "championId": 103, "completed": false, "type": "pick"}]]
        });
        let p = pick_from_session(&s).unwrap();
        assert!(!p.locked);
    }

    #[test]
    fn aram_champion_counts_as_locked() {
        let s = json!({
            "localPlayerCellId": 0,
            "myTeam": [{"cellId": 0, "championId": 22, "assignedPosition": ""}],
            "actions": []
        });
        assert!(pick_from_session(&s).unwrap().locked);
    }

    #[test]
    fn maps_positions() {
        assert_eq!(riot_position("middle"), "MIDDLE");
        assert_eq!(riot_position(""), "NONE");
        assert_eq!(opgg_position("bottom", "ranked"), Some("adc"));
        assert_eq!(opgg_position("", "ranked"), None);
        assert_eq!(opgg_position("", "aram"), Some("mid"));
        assert_eq!(opgg_game_mode("CLASSIC"), Some("ranked"));
        assert_eq!(opgg_game_mode("ARAM"), Some("aram"));
        assert_eq!(opgg_game_mode("KIWI"), Some("aram"));
        assert_eq!(opgg_game_mode("CHERRY"), None);
        assert_eq!(opgg_game_mode("URF"), None);
        assert!(no_builds_note("CHERRY").contains("Arena"));
    }

    #[test]
    fn parses_recommended_pages() {
        let perk = |id: i64| json!({"id": id, "name": format!("P{id}"), "iconPath": "/lol-game-data/assets/x.png"});
        let page = |default: bool, pos: &str| {
            json!({
                "isDefaultPosition": default, "position": pos,
                "primaryPerkStyleId": 8100, "secondaryPerkStyleId": 8200,
                "perks": (1..=9).map(perk).collect::<Vec<_>>(),
                "summonerSpellIds": [4, 14]
            })
        };
        let raw = json!([page(false, "TOP"), page(true, "MIDDLE"), {"perks": []}]);
        let spells = json!([{"id": 4, "name": "Flash", "iconPath": "/f.png"}]);
        let pages = parse_recommended(&raw, &spells);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].position, "MIDDLE");
        assert_eq!(pages[0].summoner_spells[0].name, "Flash");
        assert_eq!(pages[0].summoner_spells[1].name, "");
    }

    #[test]
    fn only_client_images() {
        assert!(is_allowed_asset(
            "/lol-game-data/assets/v1/perk-images/x.png"
        ));
        assert!(!is_allowed_asset("/lol-perks/v1/pages"));
        assert!(!is_allowed_asset(
            "/lol-game-data/assets/../../lol-perks/v1/pages"
        ));
        assert!(!is_allowed_asset("https://example.com/x.png"));
        assert!(!is_allowed_asset(
            "/lol-game-data/assets/%2e%2e/%2E%2e/lol-summoner/v1/current-summoner"
        ));
        assert!(!is_allowed_asset("/lol-game-data/assets/.%2e/x.png"));
        assert!(!is_allowed_asset("/lol-game-data/assets/a\\..\\x.png"));
        assert!(!is_allowed_asset("/lol-game-data/assets/./v1/x.png"));
        assert!(is_allowed_asset(
            "/lol-game-data/assets/ASSETS/Items/Icons2D/1001_Class_T1_BootsofSpeed.png"
        ));
    }

    #[test]
    fn import_result_json() {
        let v = serde_json::to_value(ImportResult::NeedsReplace {
            replace_name: "Mine".into(),
        })
        .unwrap();
        assert_eq!(v, json!({"kind": "needsReplace", "replaceName": "Mine"}));
    }

    #[test]
    fn page_names_fit() {
        assert_eq!(page_name("Ahri"), "Overylay: Ahri");
        assert_eq!(page_name("Nunu & Willump the Great").chars().count(), 25);
    }

    fn page(id: i64, name: &str, editable: bool, current: bool) -> Value {
        json!({"id": id, "name": name, "isEditable": editable, "current": current})
    }

    #[test]
    fn import_reuses_own_page() {
        let pages = [
            page(1, "Mine", true, true),
            page(2, "Overylay: Ahri", true, false),
        ];
        assert_eq!(plan_import(&pages, false, false), ImportPlan::Reuse(2));
    }

    #[test]
    fn import_creates_when_slot_free() {
        let pages = [page(1, "Mine", true, true)];
        assert_eq!(plan_import(&pages, true, false), ImportPlan::Create);
    }

    #[test]
    fn import_asks_before_replacing() {
        let pages = [
            page(9, "Riot default", false, false),
            page(1, "Mine", true, true),
        ];
        assert_eq!(
            plan_import(&pages, false, false),
            ImportPlan::Ask("Mine".into())
        );
        assert_eq!(plan_import(&pages, false, true), ImportPlan::Replace(1));
        assert_eq!(
            plan_import(&[page(9, "Riot", false, true)], false, true),
            ImportPlan::NoEditablePage
        );
    }
}
