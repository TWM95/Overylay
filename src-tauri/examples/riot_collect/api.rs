//! Talking to Riot's API: where the key comes from, which hosts to use, and
//! staying under the rate limit.
//!
//! The key is read at run time from the `RIOT_API_KEY` environment variable or
//! from a `.env` file at the repo root (git ignores it). It's never compiled
//! into anything, and this collector is not part of the Overylay app.

use serde_json::Value;
use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};

pub struct Config {
    pub key: String,
    /// Platform host for league endpoints, like `na1`.
    pub platform: String,
    /// Regional host for match and account endpoints, like `americas`.
    pub region: String,
    /// `(calls, seconds)` pairs. Personal and dev keys: 20 a second, 100 every 2 minutes.
    pub limits: Vec<(usize, u64)>,
    /// League account, `Name#TAG`: `LEAGUE_RIOT_ID` (or `RIOT_ID`). Mayhem starts here.
    pub riot_id: Option<String>,
    /// TFT account, `Name#TAG`: `TFT_RIOT_ID`. `check` reads its matches.
    pub tft_riot_id: Option<String>,
}

/// Reads `KEY=value` lines; `#` starts a comment. Values may be quoted.
pub fn parse_env_file(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once('=')?;
            let v = v.trim().trim_matches('"').trim_matches('\'');
            Some((k.trim().to_string(), v.to_string()))
        })
        .collect()
}

/// "20:1,100:120" → [(20, 1), (100, 120)].
pub fn parse_limits(text: &str) -> Option<Vec<(usize, u64)>> {
    text.split(',')
        .map(|part| {
            let (n, secs) = part.trim().split_once(':')?;
            Some((n.parse().ok()?, secs.parse().ok()?))
        })
        .collect()
}

impl Config {
    /// Environment variables win over the `.env` file.
    pub fn load(repo_root: &Path) -> Result<Self, String> {
        let file: Vec<(String, String)> = std::fs::read_to_string(repo_root.join(".env"))
            .map(|t| parse_env_file(&t))
            .unwrap_or_default();
        let get = |name: &str| {
            std::env::var(name)
                .ok()
                .or_else(|| file.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone()))
                .filter(|v| !v.is_empty())
        };
        let key = get("RIOT_API_KEY").ok_or(
            "No Riot key. Put RIOT_API_KEY=RGAPI-... in a file named .env at the top of the repo \
             (copy .env.example), or set it as an environment variable.",
        )?;
        if !key.starts_with("RGAPI-") {
            return Err("RIOT_API_KEY should start with RGAPI-".into());
        }
        let limits = match get("RIOT_RATE_LIMITS") {
            Some(t) => parse_limits(&t).ok_or("RIOT_RATE_LIMITS should look like 20:1,100:120")?,
            None => vec![(20, 1), (100, 120)],
        };
        Ok(Config {
            key,
            platform: get("RIOT_PLATFORM").unwrap_or_else(|| "na1".into()),
            region: get("RIOT_REGION").unwrap_or_else(|| "americas".into()),
            limits,
            riot_id: get("LEAGUE_RIOT_ID").or_else(|| get("RIOT_ID")),
            tft_riot_id: get("TFT_RIOT_ID"),
        })
    }
}

/// Keeps calls under every `(calls, seconds)` window, with a little room spare.
pub struct Limiter {
    windows: Vec<(usize, Duration)>,
    sent: VecDeque<Instant>,
}

impl Limiter {
    pub fn new(limits: &[(usize, u64)]) -> Self {
        Limiter {
            // One short of each limit, so clock drift against Riot's count can't tip us over.
            windows: limits
                .iter()
                .map(|&(n, s)| (n.saturating_sub(1).max(1), Duration::from_secs(s)))
                .collect(),
            sent: VecDeque::new(),
        }
    }

    /// How long to wait before the next call is allowed at `now`.
    pub fn wait(&self, now: Instant) -> Duration {
        self.windows
            .iter()
            .filter_map(|&(n, span)| {
                let in_window: Vec<&Instant> = self
                    .sent
                    .iter()
                    .filter(|t| now.duration_since(**t) < span)
                    .collect();
                (in_window.len() >= n).then(|| {
                    // Wait until the oldest call that still counts drops out.
                    let oldest = *in_window[in_window.len() - n];
                    span.saturating_sub(now.duration_since(oldest))
                })
            })
            .max()
            .unwrap_or_default()
    }

    pub fn record(&mut self, at: Instant) {
        self.sent.push_back(at);
        let longest = self.windows.iter().map(|w| w.1).max().unwrap_or_default();
        while self
            .sent
            .front()
            .is_some_and(|t| at.duration_since(*t) >= longest)
        {
            self.sent.pop_front();
        }
    }
}

pub enum Host {
    Platform,
    Region,
}

#[derive(Debug)]
pub enum ApiError {
    /// 403: key expired, wrong, or this data isn't served to us.
    Forbidden,
    NotFound,
    Other(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Forbidden => write!(f, "403 Forbidden"),
            ApiError::NotFound => write!(f, "404 Not Found"),
            ApiError::Other(e) => write!(f, "{e}"),
        }
    }
}

pub struct Riot {
    cfg: Config,
    http: reqwest::Client,
    limiter: Limiter,
    pub calls: u64,
}

impl Riot {
    pub fn new(cfg: Config) -> Self {
        let http = reqwest::Client::builder()
            .use_rustls_tls()
            .timeout(Duration::from_secs(20))
            .user_agent("overylay-collector")
            .build()
            .expect("http client");
        let limiter = Limiter::new(&cfg.limits);
        Riot {
            cfg,
            http,
            limiter,
            calls: 0,
        }
    }

    pub async fn get(&mut self, host: Host, path: &str) -> Result<Value, ApiError> {
        let base = match host {
            Host::Platform => &self.cfg.platform,
            Host::Region => &self.cfg.region,
        };
        let url = format!("https://{base}.api.riotgames.com{path}");
        for attempt in 0..5 {
            let wait = self.limiter.wait(Instant::now());
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
            }
            self.limiter.record(Instant::now());
            self.calls += 1;
            let res = match self
                .http
                .get(&url)
                .header("X-Riot-Token", &self.cfg.key)
                .send()
                .await
            {
                Ok(r) => r,
                Err(e) if attempt < 4 => {
                    eprintln!("network error ({e}), retrying");
                    tokio::time::sleep(Duration::from_secs(2 << attempt)).await;
                    continue;
                }
                Err(e) => return Err(ApiError::Other(e.to_string())),
            };
            match res.status().as_u16() {
                200 => return res.json().await.map_err(|e| ApiError::Other(e.to_string())),
                403 => return Err(ApiError::Forbidden),
                404 => return Err(ApiError::NotFound),
                429 => {
                    let secs = res
                        .headers()
                        .get("Retry-After")
                        .and_then(|v| v.to_str().ok())
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(10);
                    eprintln!("rate limited, waiting {secs}s");
                    tokio::time::sleep(Duration::from_secs(secs)).await;
                }
                500..=599 if attempt < 4 => {
                    tokio::time::sleep(Duration::from_secs(2 << attempt)).await;
                }
                code => return Err(ApiError::Other(format!("HTTP {code} for {path}"))),
            }
        }
        Err(ApiError::Other(format!("gave up on {path}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_file() {
        let got = parse_env_file("# comment\nRIOT_API_KEY=\"RGAPI-abc\"\n\nRIOT_PLATFORM = euw1\n");
        assert_eq!(
            got,
            vec![
                ("RIOT_API_KEY".to_string(), "RGAPI-abc".to_string()),
                ("RIOT_PLATFORM".to_string(), "euw1".to_string())
            ]
        );
    }

    #[test]
    fn limits() {
        assert_eq!(
            parse_limits("20:1,100:120"),
            Some(vec![(20, 1), (100, 120)])
        );
        assert_eq!(parse_limits("20"), None);
    }

    #[test]
    fn limiter_waits_for_the_tightest_window() {
        // 3 a second (2 after the safety margin), 5 per 10 seconds (4).
        let mut l = Limiter::new(&[(3, 1), (5, 10)]);
        let t0 = Instant::now();
        assert!(l.wait(t0).is_zero());
        l.record(t0);
        l.record(t0);
        // Two in the last second: wait out the rest of that second.
        assert_eq!(l.wait(t0), Duration::from_secs(1));
        let t1 = t0 + Duration::from_millis(1500);
        assert!(l.wait(t1).is_zero());
        l.record(t1);
        l.record(t1);
        // Four in ten seconds: wait until the first two are ten seconds old.
        let t2 = t1 + Duration::from_secs(1);
        assert_eq!(l.wait(t2), Duration::from_millis(7500));
    }
}
