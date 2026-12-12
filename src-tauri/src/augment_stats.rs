//! Prototype: turn match data into augment tiers.
//!
//! Not wired into the app yet. This is the counting and grading half of
//! "build our own augment tier list": hand it games, get back a tier letter per
//! augment. It reads the shapes we expect from:
//!
//! - **TFT**: Riot's `tft/match/v1` match JSON, and the League client's own TFT
//!   history (`/lol-match-history/v1/products/tft/...`), which wraps the same JSON
//!   as `{json: {...}}`. Each participant has `placement` (1 to 8) and, when Riot
//!   fills it, `augments: ["TFT9_Augment_...", ...]`.
//! - **ARAM: Mayhem**: Riot's `lol/match/v5` match JSON (`info.participants[]`
//!   with `playerAugment1..6` and `win`), and the League client's game detail
//!   (`/lol-match-history/v1/games/{id}`, `participants[].stats.playerAugment1..6`
//!   and `stats.win`).
//!
//! What it does with them:
//! - Each player in each game is one sample for every augment they took.
//! - TFT is graded on average placement, Mayhem on win rate, each compared with
//!   the average of everyone in the data, so a patch where every augment is a
//!   bit better or worse doesn't shift all the letters.
//! - Small samples are pulled toward the average (a "shrinkage" prior worth
//!   `prior_games` games), and anything under `min_games` gets no letter.
//!
//! Riot policy, which decides what we may show (checked December 2026):
//! - TFT: augment stats are allowed, except for Legend augments, which may never
//!   show win rates. [`is_legend_augment`] drops those.
//! - League: "Products cannot display win rates for Augments or Arena Mode
//!   items." So for Mayhem the numbers here are for working out a letter at most,
//!   and whether even letters built from win rates are allowed is an open question.

use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;

/// One player's result in one game, with the augments they took.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Augment ids as the match data gives them: TFT api names, or Mayhem's
    /// numeric ids as text.
    pub augments: Vec<String>,
    /// TFT: 1 to 8. Mayhem: 1 for a win, 2 for a loss.
    pub placement: u8,
    /// TFT: placed first. Mayhem: the team won.
    pub won: bool,
}

/// TFT Legend augments may never show win rates. Riot doesn't mark them in the
/// match data, so this goes by the api name. Hero augments (`_HeroAugment_`)
/// are kept: they're tied to a champion, not a Legend.
pub fn is_legend_augment(api_name: &str) -> bool {
    let lower = api_name.to_ascii_lowercase();
    lower.contains("_legend_") || lower.contains("legendaugment")
}

/// Reads every participant of a TFT game. Takes either Riot's match JSON
/// (`{metadata, info: {participants}}`) or the client's (`{json: {participants}}`).
/// Players with no augments listed are skipped, so a game where Riot left
/// augments out adds nothing instead of skewing the averages.
pub fn tft_samples(game: &Value) -> Vec<Sample> {
    let body = game
        .get("info")
        .or_else(|| game.get("json"))
        .unwrap_or(game);
    participants(body)
        .filter_map(|p| {
            let placement = p.get("placement")?.as_u64()?;
            if !(1..=8).contains(&placement) {
                return None;
            }
            let augments: Vec<String> = p
                .get("augments")?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .filter(|a| !a.is_empty() && !is_legend_augment(a))
                .map(String::from)
                .collect();
            (!augments.is_empty()).then_some(Sample {
                augments,
                placement: placement as u8,
                won: placement == 1,
            })
        })
        .collect()
}

/// Reads every participant of an ARAM: Mayhem game. Takes Riot's match-v5 JSON
/// (`info.participants[]` with the fields on the participant) or the client's
/// game detail (`participants[].stats`). Augment id 0 means an empty slot.
pub fn mayhem_samples(game: &Value) -> Vec<Sample> {
    let body = game.get("info").unwrap_or(game);
    participants(body)
        .filter_map(|p| {
            let fields = p.get("stats").unwrap_or(p);
            let won = fields.get("win")?.as_bool()?;
            let augments: Vec<String> = (1..=6)
                .filter_map(|i| fields.get(format!("playerAugment{i}"))?.as_i64())
                .filter(|id| *id > 0)
                .map(|id| id.to_string())
                .collect();
            (!augments.is_empty()).then_some(Sample {
                augments,
                placement: if won { 1 } else { 2 },
                won,
            })
        })
        .collect()
}

fn participants(body: &Value) -> impl Iterator<Item = &Value> {
    body.get("participants")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// Which number decides the letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Measure {
    /// TFT: lower average placement is better.
    AvgPlacement,
    /// Mayhem: higher win rate is better.
    WinRate,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub measure: Measure,
    /// Below this many games an augment gets no letter.
    pub min_games: u32,
    /// How many "average" games each augment starts with, so a lucky 30 games
    /// can't make S. 0 turns this off.
    pub prior_games: f64,
    /// Cut-offs for S, A, B, C (D is everything else), as how much better than
    /// average the shrunk number is. Placement places for TFT, win rate points
    /// (0.03 = 3 points) for Mayhem.
    pub cutoffs: [f64; 4],
}

impl Options {
    pub fn tft() -> Self {
        Options {
            measure: Measure::AvgPlacement,
            min_games: 200,
            prior_games: 100.0,
            // Better than average by at least 0.30, 0.12, -0.12, -0.30 places.
            cutoffs: [0.30, 0.12, -0.12, -0.30],
        }
    }

    pub fn mayhem() -> Self {
        Options {
            measure: Measure::WinRate,
            min_games: 300,
            prior_games: 150.0,
            // At least 3, 1.2, -1.2, -3 win rate points above average.
            cutoffs: [0.03, 0.012, -0.012, -0.03],
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AugmentTier {
    pub augment: String,
    pub games: u32,
    pub avg_placement: f64,
    pub top4_rate: f64,
    pub win_rate: f64,
    /// S, A, B, C or D, or `None` when there aren't enough games.
    pub tier: Option<char>,
    /// How much better than average, after shrinkage (positive is better).
    pub score: f64,
}

#[derive(Default)]
struct Tally {
    games: u32,
    placement_sum: u64,
    top4: u32,
    wins: u32,
}

/// Counts every sample and grades each augment. Sorted best first; augments
/// without a letter come last, most played first.
pub fn build_tiers(samples: &[Sample], opts: &Options) -> Vec<AugmentTier> {
    let mut tallies: HashMap<&str, Tally> = HashMap::new();
    let mut all = Tally::default();
    for s in samples {
        for a in dedup(&s.augments) {
            let t = tallies.entry(a).or_default();
            t.games += 1;
            t.placement_sum += s.placement as u64;
            t.top4 += (s.placement <= 4) as u32;
            t.wins += s.won as u32;
        }
        all.games += 1;
        all.placement_sum += s.placement as u64;
        all.wins += s.won as u32;
    }
    if all.games == 0 {
        return Vec::new();
    }
    let base_placement = all.placement_sum as f64 / all.games as f64;
    let base_win = all.wins as f64 / all.games as f64;

    let mut out: Vec<AugmentTier> = tallies
        .into_iter()
        .map(|(augment, t)| {
            let n = t.games as f64;
            let avg_placement = t.placement_sum as f64 / n;
            let win_rate = t.wins as f64 / n;
            let k = opts.prior_games.max(0.0);
            let score = match opts.measure {
                Measure::AvgPlacement => {
                    let shrunk = (t.placement_sum as f64 + k * base_placement) / (n + k);
                    base_placement - shrunk
                }
                Measure::WinRate => {
                    let shrunk = (t.wins as f64 + k * base_win) / (n + k);
                    shrunk - base_win
                }
            };
            let tier = (t.games >= opts.min_games).then(|| letter(score, &opts.cutoffs));
            AugmentTier {
                augment: augment.to_string(),
                games: t.games,
                avg_placement: round(avg_placement, 2),
                top4_rate: round(t.top4 as f64 / n, 3),
                win_rate: round(win_rate, 3),
                tier,
                score: round(score, 4),
            }
        })
        .collect();
    out.sort_by(|a, b| {
        b.tier
            .is_some()
            .cmp(&a.tier.is_some())
            .then(if a.tier.is_some() {
                b.score.total_cmp(&a.score)
            } else {
                b.games.cmp(&a.games)
            })
            .then(a.augment.cmp(&b.augment))
    });
    out
}

fn dedup(augments: &[String]) -> Vec<&str> {
    let mut seen: Vec<&str> = Vec::with_capacity(augments.len());
    for a in augments {
        if !seen.contains(&a.as_str()) {
            seen.push(a);
        }
    }
    seen
}

fn letter(score: f64, cutoffs: &[f64; 4]) -> char {
    ['S', 'A', 'B', 'C']
        .into_iter()
        .zip(cutoffs)
        .find(|(_, cut)| score >= **cut)
        .map_or('D', |(l, _)| l)
}

fn round(x: f64, places: i32) -> f64 {
    let f = 10f64.powi(places);
    (x * f).round() / f
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample(augments: &[&str], placement: u8) -> Sample {
        Sample {
            augments: augments.iter().map(|s| s.to_string()).collect(),
            placement,
            won: placement == 1,
        }
    }

    #[test]
    fn reads_tft_from_riot_and_client_shapes() {
        let riot = json!({
            "metadata": {"match_id": "NA1_1"},
            "info": {"participants": [
                {"placement": 1, "augments": ["TFT9_Augment_A", "TFT9_Augment_B", "TFT9_Augment_C"]},
                {"placement": 8, "augments": []},
                {"placement": 4}
            ]}
        });
        let s = tft_samples(&riot);
        assert_eq!(s.len(), 1, "players with no augments are skipped");
        assert_eq!(s[0].placement, 1);
        assert!(s[0].won);
        assert_eq!(s[0].augments.len(), 3);

        let client = json!({"json": {"participants": [
            {"placement": 5, "augments": ["TFT9_Augment_A"]}
        ]}});
        assert_eq!(tft_samples(&client), vec![sample(&["TFT9_Augment_A"], 5)]);
    }

    #[test]
    fn drops_tft_legend_augments() {
        assert!(is_legend_augment("TFT13_Legend_Augment_Teemo"));
        assert!(is_legend_augment("TFT_LegendAugment_Foo"));
        assert!(!is_legend_augment("TFT9_HeroAugment_Ahri"));
        assert!(!is_legend_augment("TFT9_Augment_LegendaryHero"));
        let game = json!({"info": {"participants": [
            {"placement": 2, "augments": ["TFT13_Legend_Augment_Teemo", "TFT9_Augment_A"]}
        ]}});
        assert_eq!(tft_samples(&game), vec![sample(&["TFT9_Augment_A"], 2)]);
    }

    #[test]
    fn reads_mayhem_from_riot_and_client_shapes() {
        let riot = json!({"info": {"queueId": 2400, "participants": [
            {"win": true, "playerAugment1": 1373, "playerAugment2": 2132, "playerAugment3": 0},
            {"win": false, "playerAugment1": 0}
        ]}});
        let s = mayhem_samples(&riot);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].augments, vec!["1373", "2132"]);
        assert!(s[0].won);

        let client = json!({"queueId": 2400, "participants": [
            {"stats": {"win": false, "playerAugment1": 1077, "playerAugment4": 1416}}
        ]});
        let s = mayhem_samples(&client);
        assert_eq!(s[0].augments, vec!["1077", "1416"]);
        assert_eq!(s[0].placement, 2);
        assert!(!s[0].won);
    }

    #[test]
    fn grades_by_placement_against_the_average() {
        let mut samples = Vec::new();
        for _ in 0..300 {
            // "Good" always top 2, "Bad" always bottom 2, "Mid" in between.
            samples.push(sample(&["Good"], 1));
            samples.push(sample(&["Good"], 2));
            samples.push(sample(&["Bad"], 7));
            samples.push(sample(&["Bad"], 8));
            samples.push(sample(&["Mid"], 4));
            samples.push(sample(&["Mid"], 5));
        }
        samples.push(sample(&["Rare"], 1));
        let tiers = build_tiers(&samples, &Options::tft());
        let names: Vec<_> = tiers.iter().map(|t| (t.augment.as_str(), t.tier)).collect();
        assert_eq!(
            names,
            vec![
                ("Good", Some('S')),
                ("Mid", Some('B')),
                ("Bad", Some('D')),
                ("Rare", None)
            ]
        );
        let good = &tiers[0];
        assert_eq!(good.games, 600);
        assert_eq!(good.avg_placement, 1.5);
        assert_eq!(good.top4_rate, 1.0);
        assert_eq!(good.win_rate, 0.5);
    }

    #[test]
    fn small_samples_are_pulled_to_the_average() {
        // 210 games all in first: past the cut-off, but the prior keeps the score
        // under what 210 raw firsts would give.
        let mut samples: Vec<Sample> = (0..210).map(|_| sample(&["Lucky"], 1)).collect();
        samples.extend((0..2000).map(|i| sample(&["Filler"], (i % 8 + 1) as u8)));
        let tiers = build_tiers(&samples, &Options::tft());
        let lucky = tiers.iter().find(|t| t.augment == "Lucky").unwrap();
        let base = (210.0 + 2000.0 * 4.5) / 2210.0;
        let raw_gap = base - 1.0;
        assert!(
            lucky.score < raw_gap * 0.7,
            "score {} raw {}",
            lucky.score,
            raw_gap
        );
        assert_eq!(lucky.tier, Some('S'));
    }

    #[test]
    fn grades_mayhem_on_win_rate() {
        let mut samples = Vec::new();
        for i in 0..1000 {
            let strong_win = i % 100 < 56; // 56%
            let weak_win = i % 100 < 44; // 44%
            let even_win = i % 2 == 0; // 50%
            for (aug, won) in [("1", strong_win), ("2", weak_win), ("3", even_win)] {
                samples.push(Sample {
                    augments: vec![aug.into()],
                    placement: if won { 1 } else { 2 },
                    won,
                });
            }
        }
        let tiers = build_tiers(&samples, &Options::mayhem());
        let got: Vec<_> = tiers.iter().map(|t| (t.augment.as_str(), t.tier)).collect();
        assert_eq!(
            got,
            vec![("1", Some('S')), ("3", Some('B')), ("2", Some('D'))]
        );
    }

    #[test]
    fn counts_an_augment_once_per_player() {
        let tiers = build_tiers(&[sample(&["X", "X"], 3)], &Options::tft());
        assert_eq!(tiers[0].games, 1);
    }

    #[test]
    fn nothing_in_nothing_out() {
        assert!(build_tiers(&[], &Options::tft()).is_empty());
    }
}
