//! Builds augment tiers from saved match JSON files.
//!
//!     cargo run --example augment_tiers -- <folder> [tft|mayhem] [--min-games N]
//!
//! `<folder>` holds one JSON file per game: what `scripts/probe-augments.mjs`
//! saves from the League client, or Riot API match JSON once we have a key.
//! TFT is the default. A personal sample is far too small for real tiers, so
//! pass a low `--min-games` (like 3) just to see the pipeline work.

use overylay_lib::augment_stats::{Options, Sample, build_tiers, mayhem_samples, tft_samples};
use serde_json::Value;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(folder) = args.first().map(PathBuf::from) else {
        eprintln!("usage: augment_tiers <folder> [tft|mayhem] [--min-games N]");
        std::process::exit(2);
    };
    let mayhem = args.iter().any(|a| a == "mayhem");
    let mut opts = if mayhem {
        Options::mayhem()
    } else {
        Options::tft()
    };
    if let Some(i) = args.iter().position(|a| a == "--min-games") {
        opts.min_games = args
            .get(i + 1)
            .and_then(|n| n.parse().ok())
            .unwrap_or(opts.min_games);
        // A tiny sample with the full prior would grade everything B.
        opts.prior_games = opts.prior_games.min(opts.min_games as f64);
    }

    let mut files = 0;
    let mut samples: Vec<Sample> = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("can't read the folder") {
        let path = entry.expect("bad folder entry").path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("can't read a file");
        let Ok(game) = serde_json::from_str::<Value>(&text) else {
            eprintln!("skipping {} (not JSON)", path.display());
            continue;
        };
        files += 1;
        samples.extend(if mayhem {
            mayhem_samples(&game)
        } else {
            tft_samples(&game)
        });
    }

    let tiers = build_tiers(&samples, &opts);
    println!(
        "{files} games, {} player rows with augments, {} augments seen (min {} games for a letter)\n",
        samples.len(),
        tiers.len(),
        opts.min_games
    );
    if mayhem {
        println!("tier  games   win    augment");
    } else {
        println!("tier  games  avg place  top4   win    augment");
    }
    for t in &tiers {
        let tier = t.tier.map_or("-".into(), |c| c.to_string());
        if mayhem {
            // Mayhem is win or loss only, so placement means nothing here.
            println!(
                "{tier:<4}  {:>5}  {:>5.1}%  {}",
                t.games,
                t.win_rate * 100.0,
                t.augment
            );
        } else {
            println!(
                "{tier:<4}  {:>5}  {:>9.2}  {:>5.1}% {:>5.1}%  {}",
                t.games,
                t.avg_placement,
                t.top4_rate * 100.0,
                t.win_rate * 100.0,
                t.augment
            );
        }
    }
}
