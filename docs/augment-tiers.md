# Our own augment tier lists: feasibility notes

Status: collector ready, waiting on a Riot key. Nothing in the app yet. Checked December 2026.

The idea: count augments in lots of games, grade each one by how players who took
it did, and show a tier letter. This page says what's confirmed, what's still
unknown until we use a key, and what's left to build.

## What's in the repo

- `src-tauri/src/augment_stats.rs`: reads TFT and ARAM: Mayhem match JSON (Riot
  API shape and League client shape), counts augments, and grades them S to D.
  Unit tested on made-up games. Not used by the app yet.
- `src-tauri/examples/augment_tiers.rs`: runs that on a folder of saved games.
- `scripts/probe-augments.mjs` (`npm run probe-augments`): asks your own League
  client and the standalone TFT client, whichever is open (no key), for your
  recent TFT and Mayhem games, reports which augment fields are there and
  filled, and saves the games for the example above.

To try it on your PC with the League client open:

```
npm run fetch-cert          # once
npm run probe-augments      # writes augment-probe/report.txt and the games
cd src-tauri
cargo run --example augment_tiers -- ../augment-probe/tft-LeagueClientUxexe tft --min-games 3
cargo run --example augment_tiers -- ../augment-probe/mayhem mayhem --min-games 3
```

A personal sample (20 TFT games is 160 player rows, 20 Mayhem games is 200) only
proves the pipeline works. Real tiers need tens of thousands of games.

## How it grades

- Every player in every game counts once for each augment they took.
- TFT: average placement. Mayhem: win rate (it's a team win or loss).
- Each augment is compared with the average of everyone in the data, then pulled
  toward that average as if it had `prior_games` extra average games, so a lucky
  small sample can't reach S.
- No letter below `min_games` (200 for TFT, 300 for Mayhem to start with).
- Cut-offs, in "better than average" after the pull: TFT 0.30 / 0.12 / -0.12 /
  -0.30 places for S / A / B / C, else D. Mayhem 3 / 1.2 / -1.2 / -3 win rate
  points. These are starting guesses to tune on real data.
- TFT Legend augments are dropped (names containing `_Legend_`), because Riot
  doesn't allow their win rates anywhere.

## Confirmed

- **Riot's TFT policy allows augment stats**, except Legend augments, which may
  never show win rates. Nothing during a game that reacts to what you're offered.
  ([TFT developer policy](https://support-developer.riotgames.com/hc/en-us/articles/22698732381587-Teamfight-Tactics))
- **Riot's League policy forbids showing augment win rates**: "Products cannot
  display win rates for Augments or Arena Mode items", on any site, app or overlay.
  It doesn't name Mayhem, but Mayhem augments are augments.
  ([League developer policy](https://support-developer.riotgames.com/hc/en-us/articles/22698698001939-League-of-Legends))
- **match-v5 documents `playerAugment1..` fields** on each participant, plus
  `playerSubteamId` and `subteamPlacement` (for Arena).
  ([match-v5](https://developer.riotgames.com/api-details/match-v5))
- **Mayhem is queue 2400** in match data (classic ARAM is 450), per two separate
  community projects. The probe script prints your queue ids to double-check.
- **The League client's TFT history lists the whole lobby** (8 players), not just
  you. Our match history code already reads it that way.

## Probe results (Trevin's PC, December 2026)

- **TFT: no augments.** 20 games, 160 player rows (whole lobby). Not one row has
  an augment field at all. Rows have `placement`, `traits`, `units`, `level` and
  so on, but Riot strips augments from the client's TFT history.
- **Mayhem: augments for everyone.** 50 games, queue 2400, game mode `KIWI`,
  500 player rows (all 10 players per game). Every row has `playerAugment1..6`
  filled, plus `playerSubteamId` and `subteamPlacement`.
- **Standalone TFT client: no local API.** With it open, the only Riot program
  with a local API besides the League client is `Riot Client.exe` (the
  launcher), which has no match history. The League client still lists TFT games
  from both clients (sets 18 and 19, newest from the same day), still without
  augments.

## Unknown until tested

- **Do TFT games include augments right now?** Riot removed augments from match
  data in mid-2023, then said it would put them back at the Set 9.5 mid-set
  ([Dot Esports](https://dotesports.com/tft/news/mortdog-admits-tfts-ban-on-augment-stats-sites-was-naive-as-riot-changes-course)).
  Riot's current TFT docs don't list an `augments` field, one 2025 forum post
  says augments are gone from the API, and the probe found none in the client's
  copy. Very likely gone from the API too; one dev-key call would settle it.
- **Does match-v5 return Mayhem games at all?** Two community projects report
  that it doesn't (one says Riot answers 403 for queue 2400). If true, Mayhem
  tiers can't be built from the Riot API, key or not.
- **Are tier letters built from win rates allowed for League?** The policy bans
  displaying win rates. Whether a letter worked out from them counts is for Riot
  to say; we'd need to ask before shipping Mayhem tiers.

## Collecting with a Riot key

The collector is `src-tauri/examples/riot_collect`. It runs on your PC (or any
machine with Rust), reads the key from `.env` at the repo root, and is never
built into the app, so the key can't leak through an installer.

What it does:

- `check`: about 8 calls. Answers the two open questions: does TFT match-v1
  include augments, and does match-v5 serve Mayhem (queue 2400) or answer 403.
- `tft`: Challenger, Grandmaster and Master players → their ranked games from
  the last few days → augments and placement per player. Stops by itself after
  20 matches in a row with no augments.
- `mayhem`: there's no Mayhem ladder, so it starts from your Riot ID and spreads
  to the other players in each game. Stops on the first 403.
- `tiers`: grades the newest patch (or `--patch`) and writes
  `collector-data/tiers/<game>-<patch>.json`, letters only.

It stores only match id, patch, queue, and each player's augments and result.
Player ids stay in memory and are never written. Restarting skips matches it
already has.

Speed: a personal or dev key allows 100 calls every 2 minutes, which is about
2,500 to 2,900 matches an hour. Each TFT match gives about 24 augment picks, so
a few hours gets the common augments past 200 games; a day (about 60,000
matches) covers almost everything for a patch. TFT patches last two weeks, so
a run of a few hours a day is enough.

Where to run it: on GitHub, with the **Augment collector** workflow
(`.github/workflows/augments.yml`), started by hand from the Actions tab. The
key and Riot IDs are repository secrets (hidden in logs, never in artifacts).
Collected data carries over between runs as an artifact, and each collecting run
also uploads the tier files. A daily schedule is in the file, commented out,
for once collecting works. It also runs on a PC with `.env` (below), but Smart
App Control on Windows can block Rust builds.

## Step by step for you

1. **Sign in** at developer.riotgames.com with your Riot account and accept the
   terms. Your dashboard shows a **development key** (`RGAPI-...`). It expires
   every 24 hours; press **Regenerate** to get a new one.
2. **Add secrets on GitHub**: repo **Settings** → **Secrets and variables** →
   **Actions** → **New repository secret**. Add `RIOT_API_KEY` (the key),
   `TFT_RIOT_ID` and `LEAGUE_RIOT_ID` (each `Name#TAG`). When the dev key
   expires, edit `RIOT_API_KEY` and paste the new one.
   (On a PC instead: copy `.env.example` to `.env` and fill in the same values.)
3. **Run the check**: **Actions** → **Augment collector** → **Run workflow**,
   leave **check** selected, press **Run workflow**. Open the run, then the
   **collect** job, then the **Run check** step, and paste its output to Claude.
   This decides whether TFT, Mayhem, both or neither can go ahead.
   (On a PC: `cargo run --example riot_collect -- check` from `src-tauri`.)
4. **Register a personal key** (only if the check says yes): on the dashboard,
   **Register Product** → **Personal API Key**. Suggested wording:
   - Name: Overylay augment tiers
   - Description: "Overylay is a free, ad-free desktop overlay for League of
     Legends and TFT that I share with a few friends. This key runs a small
     collector on my own PC that reads recent ranked TFT matches (and ARAM:
     Mayhem matches if available) and counts which augments were picked and how
     those players placed. It stores no player names or ids. The result is a
     tier letter (S to D) per augment, shown in a list in the app and in an
     in-game box the player opens themselves. It never pops up when augments are
     offered, never reads the live game, shows no win rates for League augments,
     and leaves out TFT Legend augments. The key is used only by the collector
     and is never shipped in the app."
   - Product URL: the GitHub repo.
   Personal keys don't expire, have the same limits as a dev key, and are for
   "the developer or a small private community", which fits friends only.
   Sharing with the public would need a production key later.
5. **Collect**: run the workflow with **tft** (or **mayhem** if the check
   allowed it). Each run collects for up to 5 hours, adds to what earlier runs
   saved, and prints the tier list at the end of the run step. The tier file is
   under **Artifacts** on the run page. When you replace the dev key with the
   personal key, you can turn on the daily schedule.
6. **Build tiers on a PC** (optional): `cargo run --example riot_collect --
   tiers tft` prints the list and writes the tier file.
7. **Next code step (Claude)**: the app downloads the tier file and shows it in
   the main window and an in-game box, with names and pictures, and FEATURES.md
   moves it out of Planned.
8. **Mayhem letters**: ask Riot (developer support) whether tier letters worked
   out from augment results are OK before showing them, since win rates aren't.
