//! Talks to the League client running on this PC, using only Riot's local APIs.
//!
//! - Credentials come from the running `LeagueClientUx` process (its command line,
//!   or the `lockfile` next to it). Nothing is hard-coded or stored.
//! - Every request goes to 127.0.0.1 over HTTPS, and the only trusted certificate
//!   authority is Riot's local root (`certs/riotgames.pem`), so the app cannot be
//!   tricked into talking to anything else.
//! - Game memory is never read. That is blocked by Vanguard and against Riot policy.

use serde::{Deserialize, Serialize};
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
    pub error: Option<String>,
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
pub fn find_client(sys: &mut System) -> Option<Credentials> {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .with_cmd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );
    let process = sys.processes().values().find(|p| {
        CLIENT_PROCESS_NAMES
            .iter()
            .any(|name| p.name().eq_ignore_ascii_case(name))
    })?;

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
                status.game_mode = queue.and_then(|q| q.game_mode).filter(|m| !m.is_empty());
            }
            Err(e) => status.error = Some(format!("Unexpected client response: {e}")),
        },
        Ok(r) => status.error = Some(format!("Client returned HTTP {}", r.status())),
        Err(e) => status.error = Some(format!("Could not reach client: {e}")),
    }
    status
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
