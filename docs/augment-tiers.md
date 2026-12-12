# Why augment tiers are letters you set yourself

Checked December 2026. Overylay's augment tiers (TFT and ARAM: Mayhem) are
letters the player sets, not numbers from match data. This page records why, so
the question doesn't need re-testing unless Riot changes something.

## What we tried

1. **The League client's own match history** (no key). A probe read 20 TFT
   games (whole lobbies) and 50 Mayhem games (all 10 players each).
   - TFT: no augments field on any player.
   - Mayhem: `playerAugment1..6` filled for every player, plus
     `playerSubteamId` and `subteamPlacement`. Only your own games, though.
   - The standalone TFT client (November 2026) has no local API of its own;
     only `Riot Client.exe` (the launcher) runs one, with no match history.
     The League client still lists TFT games from both clients.
2. **Riot's API with a development key**, from a GitHub Actions job.
   - `tft/match/v1`: no `augments` field on any participant, in your own games.
   - `lol/match/v5`: no Mayhem (queue 2400) games at all. The newest game
     listed was a regular ARAM from 20 days earlier, even though the client had 50
     recent Mayhem games. Other projects report the same (one says Riot answers
     403 for queue 2400).

The collector, the probe and the grading code were removed once these results
were in. They're in the git history (PRs 25 and 26) if Riot ever adds the data.

## Riot's rules

- TFT: augment stats are allowed except for Legend augments, which may never
  show win rates. Nothing may react to the augments you're offered.
  ([TFT developer policy](https://support-developer.riotgames.com/hc/en-us/articles/22698732381587-Teamfight-Tactics))
- League: "Products cannot display win rates for Augments or Arena Mode items."
  ([League developer policy](https://support-developer.riotgames.com/hc/en-us/articles/22698698001939-League-of-Legends))
- Overwolf tells its developers not to use TFT augment data from its game events
  at all, because of Riot's terms
  ([Overwolf TFT events](https://dev.overwolf.com/ow-native/live-game-data-gep/supported-games/teamfight-tactics)).

## What would change the answer

- Riot adds augments back to `tft/match/v1`, or serves Mayhem through
  `lol/match/v5`. Even then, League augment tiers could show letters only, and
  Riot would need to confirm that letters worked out from results are allowed.
- Crowdsourcing Mayhem games from many installs' own client history (which does
  have augments) would need a server, lots of users, and the same check with
  Riot.
