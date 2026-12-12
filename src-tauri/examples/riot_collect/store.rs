//! What the collector keeps: one compact line per match (augments and result
//! for each player, nothing that names a player), plus the list of match ids
//! already fetched so a restart picks up where it left off.

use overylay_lib::augment_stats::{Sample, mayhem_samples, tft_samples};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Game {
    Tft,
    Mayhem,
}

impl Game {
    pub fn dir(self) -> &'static str {
        match self {
            Game::Tft => "tft",
            Game::Mayhem => "mayhem",
        }
    }
}

/// One collected match, without puuids or names.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MatchRow {
    pub id: String,
    /// "16.24", from the match's game version.
    pub patch: String,
    pub queue: i64,
    pub players: Vec<PlayerRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PlayerRow {
    pub augments: Vec<String>,
    pub placement: u8,
    pub won: bool,
}

impl From<Sample> for PlayerRow {
    fn from(s: Sample) -> Self {
        PlayerRow {
            augments: s.augments,
            placement: s.placement,
            won: s.won,
        }
    }
}

impl From<&PlayerRow> for Sample {
    fn from(p: &PlayerRow) -> Self {
        Sample {
            augments: p.augments.clone(),
            placement: p.placement,
            won: p.won,
        }
    }
}

/// "Version 16.24.735.1234 (Dec 01 2026/...) [PUBLIC]" or "16.24.735.1234" → "16.24".
pub fn patch_of(version: &str) -> String {
    let start = version
        .find(|c: char| c.is_ascii_digit())
        .unwrap_or(version.len());
    version[start..]
        .split('.')
        .take(2)
        .collect::<Vec<_>>()
        .join(".")
}

/// Turns a Riot API match into a compact row. Players without augments are
/// left out by the parsers, so a match with none gives an empty `players`.
pub fn compact(game: Game, id: &str, m: &Value) -> MatchRow {
    let info = m.get("info").unwrap_or(m);
    let (version_key, queue_key) = match game {
        Game::Tft => ("game_version", "queue_id"),
        Game::Mayhem => ("gameVersion", "queueId"),
    };
    let samples = match game {
        Game::Tft => tft_samples(m),
        Game::Mayhem => mayhem_samples(m),
    };
    MatchRow {
        id: id.to_string(),
        patch: patch_of(info.get(version_key).and_then(Value::as_str).unwrap_or("")),
        queue: info.get(queue_key).and_then(Value::as_i64).unwrap_or(0),
        players: samples.into_iter().map(PlayerRow::from).collect(),
    }
}

/// Appends to `<data>/<game>/matches.jsonl` and remembers which ids it has.
pub struct Store {
    path: PathBuf,
    seen: HashSet<String>,
}

impl Store {
    pub fn open(data: &Path, game: Game) -> std::io::Result<Self> {
        let dir = data.join(game.dir());
        fs::create_dir_all(&dir)?;
        let path = dir.join("matches.jsonl");
        let seen = read_rows(&path)?.into_iter().map(|r| r.id).collect();
        Ok(Store { path, seen })
    }

    pub fn has(&self, id: &str) -> bool {
        self.seen.contains(id)
    }

    pub fn len(&self) -> usize {
        self.seen.len()
    }

    pub fn add(&mut self, row: &MatchRow) -> std::io::Result<()> {
        if !self.seen.insert(row.id.clone()) {
            return Ok(());
        }
        let mut f = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        writeln!(f, "{}", serde_json::to_string(row)?)
    }
}

/// Reads every row; a half-written last line (from a crash) is skipped.
pub fn read_rows(path: &Path) -> std::io::Result<Vec<MatchRow>> {
    let Ok(f) = File::open(path) else {
        return Ok(Vec::new());
    };
    Ok(BufReader::new(f)
        .lines()
        .map_while(Result::ok)
        .filter_map(|l| serde_json::from_str(&l).ok())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn patches() {
        assert_eq!(
            patch_of("Version 16.24.735.1234 (Dec 01 2026/12:00:00) [PUBLIC] <Releases/16.24>"),
            "16.24"
        );
        assert_eq!(patch_of("16.23.712.5000"), "16.23");
        assert_eq!(patch_of(""), "");
    }

    #[test]
    fn compacts_without_player_ids() {
        let m = json!({
            "metadata": {"match_id": "NA1_9", "participants": ["p1", "p2"]},
            "info": {"game_version": "Version 16.24.1.2", "queue_id": 1100, "participants": [
                {"puuid": "p1", "riotIdGameName": "Someone", "placement": 3, "augments": ["TFT_Augment_A"]},
                {"puuid": "p2", "placement": 6}
            ]}
        });
        let row = compact(Game::Tft, "NA1_9", &m);
        assert_eq!(row.patch, "16.24");
        assert_eq!(row.queue, 1100);
        assert_eq!(row.players.len(), 1);
        let text = serde_json::to_string(&row).unwrap();
        assert!(!text.contains("p1") && !text.contains("Someone"));
    }

    #[test]
    fn store_skips_duplicates_and_reloads() {
        let dir = std::env::temp_dir().join(format!("ovy-store-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let row = MatchRow {
            id: "NA1_1".into(),
            patch: "16.24".into(),
            queue: 2400,
            players: vec![PlayerRow {
                augments: vec!["7".into()],
                placement: 1,
                won: true,
            }],
        };
        let mut s = Store::open(&dir, Game::Mayhem).unwrap();
        s.add(&row).unwrap();
        s.add(&row).unwrap();
        let s = Store::open(&dir, Game::Mayhem).unwrap();
        assert!(s.has("NA1_1"));
        assert_eq!(s.len(), 1);
        assert_eq!(
            read_rows(&dir.join("mayhem/matches.jsonl")).unwrap(),
            vec![row]
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
