//! Talks to the League client running on this PC, using only Riot's local APIs.
//!
//! - Credentials come from the running `LeagueClientUx` process (its command line,
//!   or the `lockfile` next to it). Nothing is hard-coded or stored.
//! - Every request goes to 127.0.0.1 over HTTPS, and the only trusted certificate
//!   authority is Riot's local root (`certs/riotgames.pem`), so the app cannot be
//!   tricked into talking to anything else.
//! - Game memory is never read. That is blocked by Vanguard and against Riot policy.

use crate::champ::ChampSelectPick;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::Path, time::Duration};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

const RIOT_ROOT_PEM: &[u8] = include_bytes!("../certs/riotgames.pem");
const CLIENT_PROCESS_NAMES: [&str; 2] = ["LeagueClientUx.exe", "LeagueClientUx"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Credentials {
    pub port: u16,
    pub password: String,
}

/// What the UI needs to know about the League client right now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueStatus {
    pub client_running: bool,
    /// Riot's gameflow phase, e.g. `None`, `Lobby`, `ChampSelect`, `InProgress`.
    pub phase: Option<String>,
    /// `CLASSIC`, `ARAM`, `TFT`, ... when a lobby or game exists.
    pub game_mode: Option<String>,
    pub queue_id: Option<i64>,
    /// 11 is Summoner's Rift, 12 is Howling Abyss (ARAM).
    pub map_id: Option<i64>,
    /// Your pick, only while in champ select.
    pub champ_select: Option<ChampSelectPick>,
    pub error: Option<String>,
    /// What the overlay shows right now, or `None` when it's off. Set by the watcher.
    pub overlay: Option<OverlayContent>,
}

/// What the overlay window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OverlayContent {
    /// Your pinned TFT comp: in TFT, or with no lobby or game as a preview.
    Comps,
    /// Your League item build, once a League game has started.
    Build,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameflowSession {
    phase: Option<String>,
    game_data: Option<GameData>,
}

#[derive(Deserialize)]
struct GameData {
    queue: Option<Queue>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Queue {
    id: Option<i64>,
    game_mode: Option<String>,
    map_id: Option<i64>,
}

/// Parses the client's `lockfile`: `name:pid:port:password:protocol`.
pub fn parse_lockfile(contents: &str) -> Option<Credentials> {
    let parts: Vec<&str> = contents.trim().split(':').collect();
    if parts.len() != 5 || parts[4] != "https" {
        return None;
    }
    Some(Credentials {
        port: parts[2].parse().ok()?,
        password: parts[3].to_string(),
    })
}

/// Pulls `--app-port=` and `--remoting-auth-token=` from the client's arguments.
pub fn parse_args<S: AsRef<str>>(args: &[S]) -> Option<Credentials> {
    let mut port = None;
    let mut password = None;
    for arg in args {
        let arg = arg.as_ref();
        if let Some(v) = arg.strip_prefix("--app-port=") {
            port = v.parse().ok();
        } else if let Some(v) = arg.strip_prefix("--remoting-auth-token=") {
            password = Some(v.to_string());
        }
    }
    Some(Credentials {
        port: port?,
        password: password?,
    })
}

/// Finds the running client and its credentials, or `None` if it isn't running.
///
/// Runs every couple of seconds, so it only reads process names for the whole
/// list (cheap), and reads the command line and path of the client alone.
pub fn find_client(sys: &mut System) -> Option<Credentials> {
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    let pid = sys
        .processes()
        .values()
        .find(|p| {
            CLIENT_PROCESS_NAMES
                .iter()
                .any(|name| p.name().eq_ignore_ascii_case(name))
        })?
        .pid();
    sys.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        false,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );
    let process = sys.process(pid)?;

    let args: Vec<String> = process
        .cmd()
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    if let Some(creds) = parse_args(&args) {
        return Some(creds);
    }
    let lockfile = process.exe()?.parent()?.join("lockfile");
    read_lockfile(&lockfile)
}

fn read_lockfile(path: &Path) -> Option<Credentials> {
    parse_lockfile(&std::fs::read_to_string(path).ok()?)
}

/// HTTPS client that trusts only Riot's local root certificate.
pub fn http_client() -> reqwest::Result<reqwest::Client> {
    reqwest::Client::builder()
        .tls_built_in_root_certs(false)
        .add_root_certificate(reqwest::Certificate::from_pem(RIOT_ROOT_PEM)?)
        .https_only(true)
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
}

/// Asks the client for the current gameflow session.
pub async fn fetch_status(http: &reqwest::Client, creds: &Credentials) -> LeagueStatus {
    let url = format!("https://127.0.0.1:{}/lol-gameflow/v1/session", creds.port);
    let res = http
        .get(url)
        .basic_auth("riot", Some(&creds.password))
        .send()
        .await;

    let mut status = LeagueStatus {
        client_running: true,
        ..Default::default()
    };
    match res {
        Ok(r) if r.status() == reqwest::StatusCode::NOT_FOUND => {
            status.phase = Some("None".into());
        }
        Ok(r) if r.status().is_success() => match r.json::<GameflowSession>().await {
            Ok(session) => {
                status.phase = session.phase;
                let queue = session.game_data.and_then(|g| g.queue);
                status.queue_id = queue.as_ref().and_then(|q| q.id);
                status.map_id = queue.as_ref().and_then(|q| q.map_id).filter(|m| *m > 0);
                status.game_mode = queue.and_then(|q| q.game_mode).filter(|m| !m.is_empty());
            }
            Err(e) => status.error = Some(format!("Unexpected client response: {e}")),
        },
        Ok(r) => status.error = Some(format!("Client returned HTTP {}", r.status())),
        Err(e) => status.error = Some(format!("Could not reach client: {e}")),
    }
    if status.phase.as_deref() == Some("ChampSelect") {
        status.champ_select = crate::champ::fetch_pick(&Lcu { http, creds }).await;
    }
    status
}

/// A logged-in connection to the League client for one round of requests.
pub struct Lcu<'a> {
    pub http: &'a reqwest::Client,
    pub creds: &'a Credentials,
}

impl Lcu<'_> {
    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        debug_assert!(path.starts_with('/'));
        self.http
            .request(
                method,
                format!("https://127.0.0.1:{}{path}", self.creds.port),
            )
            .basic_auth("riot", Some(&self.creds.password))
    }

    async fn check(res: reqwest::Result<reqwest::Response>) -> Result<reqwest::Response, String> {
        let res = res.map_err(|e| format!("Could not reach the League client: {e}"))?;
        if res.status().is_success() {
            return Ok(res);
        }
        let status = res.status();
        let body = res.text().await.unwrap_or_default();
        let message = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v.get("message").and_then(Value::as_str).map(String::from))
            .unwrap_or_default();
        Err(format!("League client returned HTTP {status} {message}")
            .trim()
            .to_string())
    }

    pub async fn get(&self, path: &str) -> Result<Value, String> {
        Self::check(self.request(reqwest::Method::GET, path).send().await)
            .await?
            .json()
            .await
            .map_err(|e| format!("Unexpected client response: {e}"))
    }

    pub async fn get_bytes(&self, path: &str) -> Result<Vec<u8>, String> {
        let bytes = Self::check(self.request(reqwest::Method::GET, path).send().await)
            .await?
            .bytes()
            .await
            .map_err(|e| e.to_string())?;
        Ok(bytes.to_vec())
    }

    /// Sends JSON with `POST` or `PUT`. Returns the reply, or `null` if it's empty.
    pub async fn send(&self, method: &str, path: &str, body: &Value) -> Result<Value, String> {
        let method = match method {
            "POST" => reqwest::Method::POST,
            "PUT" => reqwest::Method::PUT,
            _ => return Err("Unsupported method".into()),
        };
        let res = Self::check(self.request(method, path).json(body).send().await).await?;
        let text = res.text().await.unwrap_or_default();
        Ok(serde_json::from_str(&text).unwrap_or(Value::Null))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lockfile() {
        let c = parse_lockfile("LeagueClient:1234:54321:s3cr3t:https\n").unwrap();
        assert_eq!(
            c,
            Credentials {
                port: 54321,
                password: "s3cr3t".into()
            }
        );
    }

    #[test]
    fn rejects_bad_lockfile() {
        assert!(parse_lockfile("LeagueClient:1234:54321:s3cr3t:http").is_none());
        assert!(parse_lockfile("garbage").is_none());
        assert!(parse_lockfile("a:b:notaport:pw:https").is_none());
    }

    #[test]
    fn parses_client_args() {
        let args = [
            "LeagueClientUx.exe",
            "--app-port=60000",
            "--remoting-auth-token=abc",
            "--x=y",
        ];
        let c = parse_args(&args).unwrap();
        assert_eq!(
            c,
            Credentials {
                port: 60000,
                password: "abc".into()
            }
        );
    }

    #[test]
    fn args_need_port_and_token() {
        assert!(parse_args(&["--app-port=60000"]).is_none());
        assert!(parse_args(&["--remoting-auth-token=abc"]).is_none());
    }

    #[test]
    fn pinned_cert_loads() {
        http_client().expect("riotgames.pem should parse");
    }
}
