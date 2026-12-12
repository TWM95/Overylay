//! Item builds from OP.GG's public MCP server (`https://mcp-api.op.gg/mcp`).
//!
//! OP.GG publishes this endpoint openly, with no API key or account. We only
//! send a champion name, a position and a game mode. Nothing about the player
//! (no Riot ID, no account) ever leaves the PC.
//!
//! The HTTP client trusts the standard public CAs, only speaks HTTPS, never
//! follows redirects, and the URL is a constant, so it can't be pointed anywhere
//! else.
//!
//! Responses come back as a compact text format:
//!
//! ```text
//! class CoreItems: ids,ids_names,play,win,pick_rate
//!
//! Root(CoreItems([3118,4645],["Malignance","Shadowflame"],18844,10080,0.13))
//! ```
//!
//! [`parse_dsl`] turns that into ordinary JSON using the `class` headers as field names.

use serde::Serialize;
use serde_json::{Map, Value, json};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;

const ENDPOINT: &str = "https://mcp-api.op.gg/mcp";
const CACHE_FOR: Duration = Duration::from_secs(60 * 60);

/// One recommended set of items, e.g. the core build.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSet {
    pub ids: Vec<i64>,
    pub names: Vec<String>,
    /// Client image paths, filled in from the client's own item data.
    pub icons: Vec<String>,
    pub games: i64,
    /// 0 to 1.
    pub win_rate: Option<f64>,
}

impl ItemBuild {
    pub fn sets_mut(&mut self) -> impl Iterator<Item = &mut ItemSet> {
        self.starter
            .iter_mut()
            .chain(self.boots.iter_mut())
            .chain(self.core.iter_mut())
            .chain(self.situational.iter_mut())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemBuild {
    pub starter: Option<ItemSet>,
    pub boots: Option<ItemSet>,
    pub core: Option<ItemSet>,
    /// Popular 4th, 5th and 6th items and late-game picks, most played first.
    pub situational: Vec<ItemSet>,
    /// Skill max order, e.g. `["Q", "W", "E"]`.
    pub skill_priority: Vec<String>,
    pub win_rate: Option<f64>,
    pub games: Option<i64>,
}

/// Talks to OP.GG and remembers answers for an hour.
pub struct OpggClient {
    http: reqwest::Client,
    session: Mutex<Option<String>>,
    cache: Mutex<HashMap<String, (Instant, ItemBuild)>>,
}

impl OpggClient {
    pub fn new() -> reqwest::Result<Self> {
        let http = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(12))
            .user_agent(concat!("Overylay/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            http,
            session: Mutex::new(None),
            cache: Mutex::new(HashMap::new()),
        })
    }

    /// Item build for one champion. `names` are spellings to try, best first.
    /// With no `position` (e.g. Normal Blind), uses the champion's most played role.
    pub async fn item_build(
        &self,
        champion_id: i64,
        names: &[String],
        position: Option<&str>,
        game_mode: &str,
    ) -> Result<ItemBuild, String> {
        let key = format!("{champion_id}:{}:{game_mode}", position.unwrap_or(""));
        if let Some((at, build)) = self.cache.lock().await.get(&key)
            && at.elapsed() < CACHE_FOR
        {
            return Ok(build.clone());
        }

        let mut last_err = "OP.GG has no build for this champion yet.".to_string();
        for name in names {
            let position = match position {
                Some(p) => p.to_string(),
                None => match self.main_position(name, game_mode).await {
                    Ok(Some(p)) => p,
                    Ok(None) => continue,
                    Err(e) => {
                        last_err = e;
                        continue;
                    }
                },
            };
            let args = json!({
                "game_mode": game_mode,
                "champion": name,
                "position": position,
                "lang": "en_US",
                "desired_output_fields": [
                    "data.summary.id",
                    "data.summary.average_stats.{play,win_rate}",
                    "data.starter_items.{ids[],ids_names[],play,win}",
                    "data.boots.{ids[],ids_names[],play,win}",
                    "data.core_items.{ids[],ids_names[],play,win}",
                    "data.fourth_items[].{ids[],ids_names[],play,win}",
                    "data.fifth_items[].{ids[],ids_names[],play,win}",
                    "data.sixth_items[].{ids[],ids_names[],play,win}",
                    "data.last_items[].{ids[],ids_names[],play,win}",
                    "data.skill_masteries.ids[]"
                ]
            });
            match self.call_tool("lol_get_champion_analysis", args).await {
                Ok(value) => match build_from_analysis(&value, champion_id) {
                    Some(build) => {
                        self.cache
                            .lock()
                            .await
                            .insert(key, (Instant::now(), build.clone()));
                        return Ok(build);
                    }
                    None => continue,
                },
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    /// The champion's most played role on OP.GG, as OP.GG spells it (`adc`, `mid`…).
    async fn main_position(&self, name: &str, game_mode: &str) -> Result<Option<String>, String> {
        let args = json!({
            "game_mode": game_mode,
            "champion": name,
            // Required, but the role list covers every role whatever we send.
            "position": "mid",
            "lang": "en_US",
            "desired_output_fields": [
                "data.summary.positions[].name",
                "data.summary.positions[].stats.{play,role_rate}"
            ]
        });
        let value = self.call_tool("lol_get_champion_analysis", args).await?;
        Ok(main_position_from(&value))
    }

    /// Calls one OP.GG tool and returns its answer as JSON. Shared by the
    /// League build lookup and the TFT features.
    pub(crate) async fn call_tool(&self, tool: &str, mut args: Value) -> Result<Value, String> {
        // OP.GG asks apps to say who they are. Only the app name and version.
        if let Some(obj) = args.as_object_mut() {
            obj.entry("client_app")
                .or_insert_with(|| json!(concat!("Overylay/", env!("CARGO_PKG_VERSION"))));
        }
        for attempt in 0..2 {
            let session = self.session_id().await?;
            let res = self
                .post(
                    Some(&session),
                    json!({
                        "jsonrpc": "2.0",
                        "id": 2,
                        "method": "tools/call",
                        "params": { "name": tool, "arguments": args }
                    }),
                )
                .await?;
            let status = res.status();
            if attempt == 0
                && (status == reqwest::StatusCode::NOT_FOUND
                    || status == reqwest::StatusCode::BAD_REQUEST)
            {
                // Session expired: start a new one and try once more.
                *self.session.lock().await = None;
                continue;
            }
            if !status.is_success() {
                return Err(format!("OP.GG returned HTTP {status}"));
            }
            let body = res.text().await.map_err(|e| e.to_string())?;
            return tool_result(&body);
        }
        Err("Could not open a session with OP.GG.".into())
    }

    /// The allowed values of one argument of one tool, from the server's tool list.
    /// TFT tools list the current set's champions this way.
    pub(crate) async fn tool_arg_values(
        &self,
        tool: &str,
        arg: &str,
    ) -> Result<Vec<String>, String> {
        let session = self.session_id().await?;
        let res = self
            .post(
                Some(&session),
                json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/list" }),
            )
            .await?;
        if !res.status().is_success() {
            *self.session.lock().await = None;
            return Err(format!("OP.GG returned HTTP {}", res.status()));
        }
        let body = res.text().await.map_err(|e| e.to_string())?;
        let envelope = rpc_envelope(&body).ok_or("OP.GG sent a reply we couldn't read.")?;
        tool_arg_enum(&envelope, tool, arg)
            .ok_or_else(|| format!("OP.GG doesn't list the {tool} tool any more."))
    }

    async fn session_id(&self) -> Result<String, String> {
        let mut guard = self.session.lock().await;
        if let Some(id) = guard.as_ref() {
            return Ok(id.clone());
        }
        let res = self
            .post(
                None,
                json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {
                        "protocolVersion": "2025-03-26",
                        "capabilities": {},
                        "clientInfo": { "name": "overylay", "version": env!("CARGO_PKG_VERSION") }
                    }
                }),
            )
            .await?;
        if !res.status().is_success() {
            return Err(format!("OP.GG returned HTTP {}", res.status()));
        }
        let id = res
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
            .ok_or("OP.GG did not start a session.")?;
        // Required by the protocol before calling tools. The reply doesn't matter.
        let _ = self
            .post(
                Some(&id),
                json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }),
            )
            .await;
        *guard = Some(id.clone());
        Ok(id)
    }

    async fn post(&self, session: Option<&str>, body: Value) -> Result<reqwest::Response, String> {
        let mut req = self
            .http
            .post(ENDPOINT)
            .header("Accept", "application/json, text/event-stream")
            .json(&body);
        if let Some(id) = session {
            req = req.header("Mcp-Session-Id", id);
        }
        req.send()
            .await
            .map_err(|e| format!("Could not reach OP.GG: {e}"))
    }
}

/// The JSON-RPC reply, whether it came as plain JSON or as server-sent events.
fn rpc_envelope(body: &str) -> Option<Value> {
    serde_json::from_str(body.trim()).ok().or_else(|| {
        body.lines()
            .filter_map(|l| l.strip_prefix("data:"))
            .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
            .find(|v| v.get("result").is_some() || v.get("error").is_some())
    })
}

/// `tools/list` reply → the `enum` of one tool's argument.
fn tool_arg_enum(envelope: &Value, tool: &str, arg: &str) -> Option<Vec<String>> {
    let tools = envelope.pointer("/result/tools")?.as_array()?;
    let found = tools
        .iter()
        .find(|t| t.get("name").and_then(Value::as_str) == Some(tool))?;
    let values: Vec<String> = found
        .pointer(&format!("/inputSchema/properties/{arg}/enum"))?
        .as_array()?
        .iter()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect();
    (!values.is_empty()).then_some(values)
}

/// Picks the role with the highest role rate from a `data.summary.positions[]` answer.
fn main_position_from(value: &Value) -> Option<String> {
    value
        .pointer("/data/summary/positions")?
        .as_array()?
        .iter()
        .filter_map(|p| {
            let name = p.get("name")?.as_str()?.to_ascii_lowercase();
            let rate = p
                .pointer("/stats/role_rate")
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
            Some((name, rate))
        })
        .filter(|(name, _)| ["top", "jungle", "mid", "adc", "support"].contains(&name.as_str()))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(name, _)| name)
}

/// OP.GG's error text, or a plain sentence when it's a raw validation dump like
/// `{"position":["The selected position is invalid."]}`.
fn friendly_error(msg: &str) -> String {
    let first = msg.lines().next().unwrap_or(msg).trim();
    if first.starts_with('{') || first.starts_with('[') {
        "OP.GG couldn't give a build for this champion and mode right now.".into()
    } else {
        format!("OP.GG: {first}")
    }
}

/// Pulls the tool's text out of a JSON-RPC reply (plain JSON or server-sent events).
fn tool_result(body: &str) -> Result<Value, String> {
    let envelope = rpc_envelope(body).ok_or("OP.GG sent a reply we couldn't read.")?;

    if let Some(err) = envelope.get("error") {
        let msg = err
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("unknown error");
        return Err(friendly_error(msg));
    }
    let result = envelope.get("result").ok_or("OP.GG sent an empty reply.")?;
    let text = result
        .get("content")
        .and_then(Value::as_array)
        .and_then(|c| c.iter().find_map(|p| p.get("text").and_then(Value::as_str)))
        .ok_or("OP.GG sent an empty reply.")?;
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(friendly_error(text));
    }
    serde_json::from_str(text)
        .ok()
        .or_else(|| parse_dsl(text))
        .ok_or_else(|| "OP.GG sent data we couldn't read.".into())
}

/// Turns a parsed `lol_get_champion_analysis` answer into an [`ItemBuild`].
/// Returns `None` if the answer is for a different champion or has no items.
pub fn build_from_analysis(value: &Value, champion_id: i64) -> Option<ItemBuild> {
    let data = value.get("data")?;
    let summary = data.get("summary");
    if let Some(id) = summary.and_then(|s| s.get("id")).and_then(Value::as_i64)
        && id != champion_id
    {
        return None;
    }
    let average = summary.and_then(|s| s.get("average_stats"));

    let mut situational: Vec<ItemSet> =
        ["fourth_items", "fifth_items", "sixth_items", "last_items"]
            .iter()
            .filter_map(|k| data.get(*k).and_then(Value::as_array))
            .flatten()
            .filter_map(item_set)
            .collect();
    situational.sort_by_key(|s| std::cmp::Reverse(s.games));
    // Skip items already in the core build or boots.
    let mut seen: std::collections::HashSet<i64> = ["core_items", "boots"]
        .iter()
        .filter_map(|k| data.get(*k).and_then(item_set))
        .flat_map(|s| s.ids)
        .collect();
    situational.retain(|s| s.ids.len() == 1 && seen.insert(s.ids[0]));
    situational.truncate(6);

    let build = ItemBuild {
        starter: data.get("starter_items").and_then(item_set),
        boots: data.get("boots").and_then(item_set),
        core: data.get("core_items").and_then(item_set),
        situational,
        skill_priority: data
            .get("skill_masteries")
            .and_then(|s| s.get("ids"))
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default(),
        win_rate: average
            .and_then(|a| a.get("win_rate"))
            .and_then(Value::as_f64),
        games: average.and_then(|a| a.get("play")).and_then(Value::as_i64),
    };
    (build.core.is_some() || build.starter.is_some()).then_some(build)
}

fn item_set(v: &Value) -> Option<ItemSet> {
    let ids: Vec<i64> = v
        .get("ids")?
        .as_array()?
        .iter()
        .filter_map(Value::as_i64)
        .collect();
    if ids.is_empty() {
        return None;
    }
    let names = v
        .get("ids_names")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    let games = v.get("play").and_then(Value::as_i64).unwrap_or(0);
    let win = v.get("win").and_then(Value::as_i64);
    Some(ItemSet {
        ids,
        names,
        icons: Vec::new(),
        games,
        win_rate: win.filter(|_| games > 0).map(|w| w as f64 / games as f64),
    })
}

/// Names OP.GG might use for a champion, e.g. "Kai'Sa" → `KAI_SA`, `KAISA`.
pub fn champion_tokens(name: &str, alias: &str) -> Vec<String> {
    fn snake(s: &str) -> String {
        let mut out = String::new();
        for c in s.chars() {
            if c.is_ascii_alphanumeric() {
                out.push(c.to_ascii_uppercase());
            } else if !out.is_empty() && !out.ends_with('_') {
                out.push('_');
            }
        }
        out.trim_end_matches('_').to_string()
    }
    // "MonkeyKing" → "MONKEY_KING"
    let mut camel = String::new();
    for (i, c) in alias.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            camel.push('_');
        }
        camel.push(c);
    }
    let mut out = Vec::new();
    for t in [
        snake(name),
        snake(&camel),
        alias.to_ascii_uppercase(),
        snake(&name.replace('\'', "")),
    ] {
        if !t.is_empty() && !out.contains(&t) {
            out.push(t);
        }
    }
    out
}

/// Parses OP.GG's text format into JSON. `Name(a, b)` becomes an object using the
/// fields from `class Name: x,y`; values without a class header become arrays.
pub fn parse_dsl(text: &str) -> Option<Value> {
    let mut schemas: HashMap<&str, Vec<&str>> = HashMap::new();
    let mut body_start = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("class ") {
            let (name, fields) = rest.split_once(':')?;
            schemas.insert(
                name.trim(),
                fields
                    .split(',')
                    .map(str::trim)
                    .filter(|f| !f.is_empty())
                    .collect(),
            );
        } else if !trimmed.is_empty() {
            break;
        }
        body_start += line.len();
    }
    let mut p = DslParser {
        src: &text[body_start..],
        pos: 0,
        schemas: &schemas,
    };
    let value = p.value()?;
    p.skip_ws();
    (p.pos == p.src.len()).then_some(value)
}

struct DslParser<'a> {
    src: &'a str,
    pos: usize,
    schemas: &'a HashMap<&'a str, Vec<&'a str>>,
}

impl DslParser<'_> {
    fn peek(&self) -> Option<u8> {
        self.src.as_bytes().get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(|b| b.is_ascii_whitespace()) {
            self.pos += 1;
        }
    }

    fn value(&mut self) -> Option<Value> {
        self.skip_ws();
        match self.peek()? {
            b'"' | b'\'' => self.string().map(Value::String),
            b'[' => {
                self.pos += 1;
                Some(Value::Array(self.list(b']')?))
            }
            b'-' | b'0'..=b'9' => self.number(),
            b if b.is_ascii_alphabetic() || b == b'_' => {
                let start = self.pos;
                while self
                    .peek()
                    .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    self.pos += 1;
                }
                let ident = &self.src[start..self.pos];
                if self.peek() == Some(b'(') {
                    self.pos += 1;
                    let args = self.list(b')')?;
                    return Some(match self.schemas.get(ident) {
                        Some(fields) => Value::Object(
                            fields
                                .iter()
                                .map(|f| f.to_string())
                                .zip(args.into_iter().chain(std::iter::repeat(Value::Null)))
                                .collect::<Map<_, _>>(),
                        ),
                        None => Value::Array(args),
                    });
                }
                match ident {
                    "true" | "True" => Some(Value::Bool(true)),
                    "false" | "False" => Some(Value::Bool(false)),
                    "null" | "None" => Some(Value::Null),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn list(&mut self, close: u8) -> Option<Vec<Value>> {
        let mut items = Vec::new();
        loop {
            self.skip_ws();
            if self.peek()? == close {
                self.pos += 1;
                return Some(items);
            }
            items.push(self.value()?);
            self.skip_ws();
            match self.peek()? {
                b',' => self.pos += 1,
                b if b == close => {}
                _ => return None,
            }
        }
    }

    fn number(&mut self) -> Option<Value> {
        let start = self.pos;
        while self
            .peek()
            .is_some_and(|b| b.is_ascii_digit() || matches!(b, b'-' | b'+' | b'.' | b'e' | b'E'))
        {
            self.pos += 1;
        }
        serde_json::from_str(&self.src[start..self.pos]).ok()
    }

    fn string(&mut self) -> Option<String> {
        let quote = self.peek()?;
        let start = self.pos;
        self.pos += 1;
        let mut escaped = false;
        while let Some(b) = self.peek() {
            self.pos += 1;
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == quote {
                let inner = &self.src[start + 1..self.pos - 1];
                if quote == b'"' {
                    return serde_json::from_str(&self.src[start..self.pos]).ok();
                }
                let fixed = inner.replace("\\'", "'").replace('"', "\\\"");
                return serde_json::from_str(&format!("\"{fixed}\"")).ok();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Trimmed from a real `lol_get_champion_analysis` reply for Ahri mid.
    const AHRI: &str = r#"class LolGetChampionAnalysis: champion,position,data
class Data: summary,core_items,boots,starter_items,last_items,fourth_items,skill_masteries
class Summary: id,average_stats
class AverageStats: play,win_rate
class CoreItems: ids,ids_names,play,win
class SkillMasteries: ids

LolGetChampionAnalysis("AHRI","MID",Data(Summary(103,AverageStats(5492859,0.52)),CoreItems([3118,4645,3157],["Malignance","Shadowflame","Zhonya's Hourglass"],18844,10080),CoreItems([3020],["Sorcerer's Shoes"],124562,64662),CoreItems([1056,2003,2003],["Doran's Ring","Health Potion","Health Potion"],231867,119544),[CoreItems([3089],["Rabadon's Deathcap"],19494,11472),CoreItems([3157],["Zhonya's Hourglass"],9000,5000)],[CoreItems([3157],["Zhonya's Hourglass"],75227,41642)],SkillMasteries(["Q","W","E"])))"#;

    #[test]
    fn parses_dsl_into_json() {
        let v = parse_dsl(AHRI).unwrap();
        assert_eq!(v["champion"], "AHRI");
        assert_eq!(v["data"]["summary"]["id"], 103);
        assert_eq!(
            v["data"]["core_items"]["ids_names"][2],
            "Zhonya's Hourglass"
        );
        assert_eq!(v["data"]["summary"]["average_stats"]["win_rate"], 0.52);
    }

    #[test]
    fn builds_item_build() {
        let b = build_from_analysis(&parse_dsl(AHRI).unwrap(), 103).unwrap();
        assert_eq!(b.core.as_ref().unwrap().ids, vec![3118, 4645, 3157]);
        assert_eq!(b.boots.as_ref().unwrap().names, vec!["Sorcerer's Shoes"]);
        assert_eq!(b.starter.as_ref().unwrap().ids, vec![1056, 2003, 2003]);
        // Zhonya's is already core, so only Rabadon's is left.
        let situational: Vec<i64> = b.situational.iter().map(|s| s.ids[0]).collect();
        assert_eq!(situational, vec![3089]);
        assert_eq!(b.skill_priority, vec!["Q", "W", "E"]);
        assert_eq!(b.games, Some(5492859));
    }

    #[test]
    fn rejects_other_champion() {
        assert!(build_from_analysis(&parse_dsl(AHRI).unwrap(), 1).is_none());
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_dsl("Foo(1,").is_none());
        assert!(parse_dsl("Foo(1) trailing").is_none());
    }

    #[test]
    fn reads_sse_and_json_replies() {
        let inner = serde_json::to_string(AHRI).unwrap();
        let json = format!(
            r#"{{"jsonrpc":"2.0","id":2,"result":{{"content":[{{"type":"text","text":{inner}}}]}}}}"#
        );
        assert_eq!(tool_result(&json).unwrap()["champion"], "AHRI");
        let sse = format!("event: message\ndata: {json}\n\n");
        assert_eq!(tool_result(&sse).unwrap()["champion"], "AHRI");
        let err = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-1,"message":"bad champion"}}"#;
        assert!(tool_result(err).unwrap_err().contains("bad champion"));
    }

    #[test]
    fn hides_raw_validation_errors() {
        let err = r#"{"jsonrpc":"2.0","id":2,"error":{"code":-32600,"message":"{\"position\":[\"The selected position is invalid.\"]}"}}"#;
        let msg = tool_result(err).unwrap_err();
        assert!(!msg.contains('{'), "{msg}");
        assert!(msg.contains("OP.GG"));
    }

    #[test]
    fn picks_main_role() {
        let v = json!({"data": {"summary": {"positions": [
            {"name": "SUPPORT", "stats": {"play": 100, "role_rate": 0.1}},
            {"name": "ADC", "stats": {"play": 7126, "role_rate": 0.88}}
        ]}}});
        assert_eq!(main_position_from(&v), Some("adc".into()));
        assert_eq!(main_position_from(&json!({})), None);
    }

    #[test]
    fn reads_a_tool_argument_list() {
        let env: Value = serde_json::from_str(
            r#"{"result":{"tools":[
                {"name":"other","inputSchema":{"properties":{"champion_id":{"enum":["X"]}}}},
                {"name":"tft_get_champion_item_build","inputSchema":{"properties":{"champion_id":{"enum":["A","B"]}}}}
            ]}}"#,
        )
        .unwrap();
        assert_eq!(
            tool_arg_enum(&env, "tft_get_champion_item_build", "champion_id").unwrap(),
            ["A", "B"]
        );
        assert!(tool_arg_enum(&env, "missing", "champion_id").is_none());
        assert!(tool_arg_enum(&env, "other", "lang").is_none());
    }

    #[test]
    fn champion_name_spellings() {
        assert_eq!(champion_tokens("Ahri", "Ahri"), vec!["AHRI"]);
        assert_eq!(
            champion_tokens("Wukong", "MonkeyKing"),
            vec!["WUKONG", "MONKEY_KING", "MONKEYKING"]
        );
        assert_eq!(champion_tokens("Kai'Sa", "Kaisa"), vec!["KAI_SA", "KAISA"]);
        assert_eq!(
            champion_tokens("Nunu & Willump", "Nunu"),
            vec!["NUNU_WILLUMP", "NUNU"]
        );
    }
}
