# Our own augment tier lists: feasibility notes

Status: prototype, not in the app. Checked December 2026, without a Riot API key.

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

## Remaining steps

1. Run the probe on your PC (no key). This settles both "unknown" data questions
   for the client.
2. Get a personal dev key and pull a few hundred TFT matches from `tft/match/v1`
   to confirm `augments` is there in the API and how often it's filled.
3. Check one known Mayhem match id against `lol/match/v5` with the dev key, to
   confirm whether queue 2400 is refused.
4. If TFT works: a small collector (ladder players from `tft/league/v1`, their
   recent match ids, then the matches), storing only augment, placement, patch.
   Re-run `build_tiers` per patch.
5. Apply for a production key to share the tiers (aggregate stats with no player
   identified is an approved use).
6. Ship: a tier list in the main window and an in-game box you open yourself,
   showing letters only. Update FEATURES.md then.
7. Mayhem: only if match-v5 serves the games and Riot says letters are OK.
