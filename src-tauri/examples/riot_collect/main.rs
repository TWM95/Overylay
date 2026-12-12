//! Collects TFT and ARAM: Mayhem augment picks from Riot's API and turns them
//! into tier files. Runs on your PC (or any server) with your Riot key; it is
//! not part of the Overylay app, and the key never goes into the app.
//!
//! From `src-tauri`:
//!
//!     cargo run --example riot_collect -- check [--riot-id Name#TAG] [--tft-riot-id Name#TAG]
//!     cargo run --release --example riot_collect -- tft    [--hours 8] [--days 3] [--max-matches N]
//!     cargo run --release --example riot_collect -- mayhem --riot-id Name#TAG [--hours 8] [--days 3]
//!     cargo run --example riot_collect -- tiers tft|mayhem [--patch 16.24] [--min-games N]
//!
//! Setup: copy `.env.example` to `.env` at the repo root and paste your key.
//! Collected data goes to `collector-data/` at the repo root (git ignores it):
//! augments and placements only, never player ids or names.

mod api;
mod store;

use api::{ApiError, Config, Host, Riot};
use overylay_lib::augment_stats::{Options, Sample, build_tiers};
use serde_json::{Value, json};
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use store::{Game, MatchRow, Store, compact, read_rows};

const TFT_RANKED: i64 = 1100;
const MAYHEM: i64 = 2400;

fn repo_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_path_buf()
}

struct Args(Vec<String>);

impl Args {
    fn flag(&self, name: &str) -> Option<&str> {
        let i = self.0.iter().position(|a| a == name)?;
        self.0.get(i + 1).map(String::as_str)
    }
    fn all(&self, name: &str) -> Vec<&str> {
        self.0
            .windows(2)
            .filter(|w| w[0] == name)
            .map(|w| w[1].as_str())
            .collect()
    }
    fn num(&self, name: &str, default: u64) -> u64 {
        self.flag(name)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }
    fn has(&self, word: &str) -> bool {
        self.0.iter().any(|a| a == word)
    }
}

fn usage() -> ! {
    eprintln!(
        "usage:\n  riot_collect check [--riot-id Name#TAG]\n  riot_collect tft [--hours 8] [--days 3] [--max-matches N]\n  \
         riot_collect mayhem --riot-id Name#TAG [--hours 8] [--days 3] [--max-matches N]\n  \
         riot_collect tiers tft|mayhem [--patch 16.24] [--min-games N]"
    );
    std::process::exit(2)
}

#[tokio::main]
async fn main() {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = raw.first().cloned() else {
        usage()
    };
    let args = Args(raw);
    let data = repo_root().join("collector-data");

    if cmd == "tiers" {
        let game = if args.has("mayhem") {
            Game::Mayhem
        } else {
            Game::Tft
        };
        if let Err(e) = tiers(&data, game, &args) {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }

    let cfg = match Config::load(&repo_root()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };
    let mut riot_ids: Vec<String> = args
        .all("--riot-id")
        .into_iter()
        .map(String::from)
        .collect();
    if riot_ids.is_empty() {
        riot_ids.extend(cfg.riot_id.clone());
    }
    let tft_riot_id = args
        .flag("--tft-riot-id")
        .map(String::from)
        .or(cfg.tft_riot_id.clone());
    let mut riot = Riot::new(cfg);
    let deadline = Instant::now() + Duration::from_secs(args.num("--hours", 8) * 3600);
    let since = now_secs().saturating_sub(args.num("--days", 3) * 86_400);
    let max = args.num("--max-matches", u64::MAX);

    let result = match cmd.as_str() {
        "check" => {
            check(
                &mut riot,
                riot_ids.first().map(String::as_str),
                tft_riot_id.as_deref(),
            )
            .await
        }
        "tft" => collect_tft(&mut riot, &data, since, deadline, max).await,
        "mayhem" => collect_mayhem(&mut riot, &data, &riot_ids, since, deadline, max).await,
        _ => usage(),
    };
    println!("\n{} API calls.", riot.calls);
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(String::from)
        .collect()
}

async fn puuid_for(riot: &mut Riot, riot_id: &str) -> Result<String, String> {
    let (name, tag) = riot_id
        .rsplit_once('#')
        .ok_or("Riot ID should look like Name#TAG")?;
    let path = format!(
        "/riot/account/v1/accounts/by-riot-id/{}/{}",
        urlencode(name),
        urlencode(tag)
    );
    let acct = riot
        .get(Host::Region, &path)
        .await
        .map_err(|e| format!("Couldn't look up {riot_id}: {e}"))?;
    acct.get("puuid")
        .and_then(Value::as_str)
        .map(String::from)
        .ok_or_else(|| format!("No account for {riot_id}"))
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn key_problem(e: &ApiError) -> Option<&'static str> {
    matches!(e, ApiError::Forbidden).then_some(
        "403 from Riot. If this is the first call, the key is wrong or expired (dev keys last 24 hours: \
         regenerate it on developer.riotgames.com and update .env).",
    )
}

/// One small test of each question we can't answer without a key.
async fn check(
    riot: &mut Riot,
    riot_id: Option<&str>,
    tft_riot_id: Option<&str>,
) -> Result<(), String> {
    println!("== TFT: does match-v1 include augments? ==");
    let ladder = riot
        .get(Host::Platform, "/tft/league/v1/challenger?queue=RANKED_TFT")
        .await
        .map_err(|e| key_problem(&e).map_or(e.to_string(), String::from))?;
    let entries = ladder
        .get("entries")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let puuids: Vec<String> = entries
        .iter()
        .filter_map(|e| e.get("puuid")?.as_str().map(String::from))
        .collect();
    println!(
        "Challenger ladder: {} players, {} with a puuid.",
        entries.len(),
        puuids.len()
    );
    if puuids.is_empty() {
        println!(
            "Ladder entries have no puuid, so the collector needs another way to find players."
        );
    }
    // Your own TFT account if given, else the top ladder player.
    let p = match tft_riot_id {
        Some(id) => {
            println!("Reading TFT matches of your TFT account.");
            puuid_for(riot, id).await?
        }
        None => puuids
            .first()
            .cloned()
            .ok_or("No TFT account to read matches from. Set TFT_RIOT_ID.")?,
    };
    let ids = strings(
        &riot
            .get(
                Host::Region,
                &format!("/tft/match/v1/matches/by-puuid/{p}/ids?count=3"),
            )
            .await
            .map_err(|e| e.to_string())?,
    );
    for id in ids.iter().take(3) {
        let m = riot
            .get(Host::Region, &format!("/tft/match/v1/matches/{id}"))
            .await
            .map_err(|e| e.to_string())?;
        let info = &m["info"];
        let parts = info["participants"].as_array().cloned().unwrap_or_default();
        let with = parts
            .iter()
            .filter(|p| {
                p.get("augments")
                    .and_then(Value::as_array)
                    .is_some_and(|a| !a.is_empty())
            })
            .count();
        let mut keys: Vec<&str> = parts
            .first()
            .and_then(Value::as_object)
            .map(|o| o.keys().map(String::as_str).collect())
            .unwrap_or_default();
        keys.sort();
        println!(
            "{id}: queue {}, patch {}, players with augments {with} of {}",
            info["queue_id"],
            store::patch_of(info["game_version"].as_str().unwrap_or("")),
            parts.len()
        );
        println!("  participant fields: {}", keys.join(", "));
        let mut info_keys: Vec<&str> = info
            .as_object()
            .map(|o| o.keys().map(String::as_str).collect())
            .unwrap_or_default();
        info_keys.sort();
        println!("  match fields: {}", info_keys.join(", "));
        if let Some(a) = parts.first().and_then(|p| p.get("augments")) {
            println!("  first player's augments: {a}");
        }
    }

    println!("\n== Mayhem: does match-v5 serve queue 2400? ==");
    let Some(riot_id) = riot_id else {
        println!("Skipped: set LEAGUE_RIOT_ID (or pass --riot-id Name#TAG) to test Mayhem.");
        return Ok(());
    };
    let puuid = puuid_for(riot, riot_id).await?;
    let ids = riot
        .get(
            Host::Region,
            &format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?queue={MAYHEM}&count=5"),
        )
        .await;
    let ids = match ids {
        Ok(v) => strings(&v),
        Err(e) => {
            println!("Listing Mayhem match ids failed: {e}");
            return Ok(());
        }
    };
    println!("Mayhem match ids for your League account: {}", ids.len());
    if ids.is_empty() {
        // Is it the filter, the account, or Riot hiding Mayhem? Look at recent games of any kind.
        let any = riot
            .get(
                Host::Region,
                &format!("/lol/match/v5/matches/by-puuid/{puuid}/ids?count=20"),
            )
            .await
            .map(|v| strings(&v))
            .unwrap_or_default();
        println!("Recent match ids of any queue: {}", any.len());
        for id in any.iter().take(3) {
            match riot
                .get(Host::Region, &format!("/lol/match/v5/matches/{id}"))
                .await
            {
                Ok(m) => println!(
                    "  {id}: queue {}, mode {}, played {}",
                    m["info"]["queueId"],
                    m["info"]["gameMode"],
                    m["info"]["gameCreation"]
                        .as_i64()
                        .map_or("?".into(), |t| format!(
                            "{} days ago",
                            (now_secs() as i64 - t / 1000) / 86_400
                        ))
                ),
                Err(e) => println!("  {id}: {e}"),
            }
        }
        if any.is_empty() {
            println!(
                "No games of any kind listed. Either LEAGUE_RIOT_ID isn't the account you play \
                 Mayhem on, or Riot leaves Mayhem games out of the list entirely."
            );
        }
    }
    let Some(id) = ids.first() else {
        return Ok(());
    };
    match riot
        .get(Host::Region, &format!("/lol/match/v5/matches/{id}"))
        .await
    {
        Ok(m) => {
            let parts = m["info"]["participants"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let with = parts
                .iter()
                .filter(|p| {
                    (1..=6).any(|i| p[format!("playerAugment{i}")].as_i64().unwrap_or(0) > 0)
                })
                .count();
            println!(
                "{id}: served. queue {}, patch {}, players with augments {with} of {}",
                m["info"]["queueId"],
                store::patch_of(m["info"]["gameVersion"].as_str().unwrap_or("")),
                parts.len()
            );
        }
        Err(e) => println!("{id}: {e}. Riot won't hand out Mayhem matches to this key."),
    }
    Ok(())
}

fn progress(store: &Store, added: u64, riot: &Riot) {
    println!(
        "{added} new matches this run, {} stored, {} calls",
        store.len(),
        riot.calls
    );
}

/// Ladder players (Challenger, Grandmaster, Master) → their recent ranked
/// matches → augments and placement.
async fn collect_tft(
    riot: &mut Riot,
    data: &Path,
    since: u64,
    deadline: Instant,
    max: u64,
) -> Result<(), String> {
    let mut store = Store::open(data, Game::Tft).map_err(|e| e.to_string())?;
    let mut puuids = Vec::new();
    for tier in ["challenger", "grandmaster", "master"] {
        match riot
            .get(
                Host::Platform,
                &format!("/tft/league/v1/{tier}?queue=RANKED_TFT"),
            )
            .await
        {
            Ok(l) => puuids.extend(
                l["entries"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|e| e.get("puuid")?.as_str().map(String::from)),
            ),
            Err(e) => {
                return Err(key_problem(&e).map_or(format!("{tier} ladder: {e}"), String::from));
            }
        }
    }
    println!(
        "{} ladder players. Stored so far: {} matches.",
        puuids.len(),
        store.len()
    );

    let mut added = 0;
    let mut no_augments = 0;
    for p in puuids {
        let path = format!("/tft/match/v1/matches/by-puuid/{p}/ids?count=20&startTime={since}");
        let Ok(ids) = riot.get(Host::Region, &path).await else {
            continue;
        };
        for id in strings(&ids) {
            if Instant::now() >= deadline || added >= max {
                progress(&store, added, riot);
                return Ok(());
            }
            if store.has(&id) {
                continue;
            }
            let Ok(m) = riot
                .get(Host::Region, &format!("/tft/match/v1/matches/{id}"))
                .await
            else {
                continue;
            };
            let row = compact(Game::Tft, &id, &m);
            if row.players.is_empty() {
                no_augments += 1;
                if no_augments == 20 && added == 0 {
                    return Err("20 matches in a row with no augments: Riot isn't including them. Stopping.".into());
                }
            }
            store.add(&row).map_err(|e| e.to_string())?;
            added += 1;
            if added % 100 == 0 {
                progress(&store, added, riot);
            }
        }
    }
    progress(&store, added, riot);
    Ok(())
}

/// There's no Mayhem ladder, so it starts from the Riot IDs you give it and
/// spreads to the other players in each game. Player ids stay in memory only.
async fn collect_mayhem(
    riot: &mut Riot,
    data: &Path,
    riot_ids: &[String],
    since: u64,
    deadline: Instant,
    max: u64,
) -> Result<(), String> {
    if riot_ids.is_empty() {
        return Err("Pass at least one --riot-id Name#TAG to start from.".into());
    }
    let mut store = Store::open(data, Game::Mayhem).map_err(|e| e.to_string())?;
    let mut queue = VecDeque::new();
    for id in riot_ids {
        queue.push_back(puuid_for(riot, id).await?);
    }
    let mut visited: HashSet<String> = queue.iter().cloned().collect();
    let mut added = 0;
    let mut first = true;
    while let Some(p) = queue.pop_front() {
        let path = format!(
            "/lol/match/v5/matches/by-puuid/{p}/ids?queue={MAYHEM}&count=20&startTime={since}"
        );
        let Ok(ids) = riot.get(Host::Region, &path).await else {
            continue;
        };
        for id in strings(&ids) {
            if Instant::now() >= deadline || added >= max {
                progress(&store, added, riot);
                return Ok(());
            }
            if store.has(&id) {
                continue;
            }
            let m = match riot
                .get(Host::Region, &format!("/lol/match/v5/matches/{id}"))
                .await
            {
                Ok(m) => m,
                Err(ApiError::Forbidden) if first => {
                    return Err("Riot answers 403 for Mayhem matches, so they can't be collected with this key.".into());
                }
                Err(_) => continue,
            };
            first = false;
            for other in strings(&m["metadata"]["participants"]) {
                if visited.insert(other.clone()) {
                    queue.push_back(other);
                }
            }
            store
                .add(&compact(Game::Mayhem, &id, &m))
                .map_err(|e| e.to_string())?;
            added += 1;
            if added % 100 == 0 {
                progress(&store, added, riot);
            }
        }
    }
    progress(&store, added, riot);
    Ok(())
}

fn patch_key(p: &str) -> (u32, u32) {
    let mut it = p.split('.').map(|n| n.parse().unwrap_or(0));
    (it.next().unwrap_or(0), it.next().unwrap_or(0))
}

/// Grades one patch and writes `collector-data/tiers/<game>-<patch>.json`.
/// The file has letters only: it's what the app would download.
fn tiers(data: &Path, game: Game, args: &Args) -> Result<(), String> {
    let rows: Vec<MatchRow> =
        read_rows(&data.join(game.dir()).join("matches.jsonl")).map_err(|e| e.to_string())?;
    let queue = match game {
        Game::Tft => TFT_RANKED,
        Game::Mayhem => MAYHEM,
    };
    let rows: Vec<&MatchRow> = rows.iter().filter(|r| r.queue == queue).collect();
    let patch = match args.flag("--patch") {
        Some(p) => p.to_string(),
        None => rows
            .iter()
            .map(|r| r.patch.as_str())
            .max_by_key(|p| patch_key(p))
            .ok_or("No collected matches yet.")?
            .to_string(),
    };
    let rows: Vec<&MatchRow> = rows.into_iter().filter(|r| r.patch == patch).collect();
    let samples: Vec<Sample> = rows
        .iter()
        .flat_map(|r| r.players.iter().map(Sample::from))
        .collect();
    let mut opts = match game {
        Game::Tft => Options::tft(),
        Game::Mayhem => Options::mayhem(),
    };
    if let Some(n) = args.flag("--min-games").and_then(|n| n.parse().ok()) {
        opts.min_games = n;
    }
    let tiers = build_tiers(&samples, &opts);

    println!(
        "{} patch {patch}: {} matches, {} player rows, {} augments, {} with a letter (min {} games)\n",
        game.dir(),
        rows.len(),
        samples.len(),
        tiers.len(),
        tiers.iter().filter(|t| t.tier.is_some()).count(),
        opts.min_games
    );
    for t in tiers.iter().take(60) {
        println!(
            "{}  {:>6} games  avg {:.2}  win {:>5.1}%  {}",
            t.tier.unwrap_or('-'),
            t.games,
            t.avg_placement,
            t.win_rate * 100.0,
            t.augment
        );
    }

    let out = data.join("tiers");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let file = out.join(format!("{}-{patch}.json", game.dir()));
    let body = json!({
        "game": game.dir(),
        "patch": patch,
        "matches": rows.len(),
        "generatedAt": now_secs(),
        // Letters only. TFT allows more, but League doesn't allow augment win
        // rates, and the in-game box shows letters anyway.
        "tiers": tiers.iter().filter_map(|t| Some(json!({"augment": t.augment, "tier": t.tier?.to_string()}))).collect::<Vec<_>>(),
    });
    std::fs::write(&file, serde_json::to_string_pretty(&body).unwrap())
        .map_err(|e| e.to_string())?;
    println!("\nWrote {}", file.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_riot_ids() {
        assert_eq!(urlencode("Hide on bush"), "Hide%20on%20bush");
        assert_eq!(urlencode("Ëxample"), "%C3%8Bxample");
    }

    #[test]
    fn newest_patch_wins() {
        let mut p = vec!["16.9", "16.24", "15.30"];
        p.sort_by_key(|p| patch_key(p));
        assert_eq!(p, vec!["15.30", "16.9", "16.24"]);
    }
}
