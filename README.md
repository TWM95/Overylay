# Overylay

A personal, ad-free overlay for **Teamfight Tactics** and **League of Legends** on Windows, built with [Tauri 2](https://tauri.app). Path of Exile support is planned for later.

## What works now

- **Client detection:** finds the running League client and shows the current phase (lobby, queue, champ select, in game) and mode (TFT or League).
- **TFT comps:** write your own comp guides (units, items, traits, game plan) in the main window. They're saved locally on your PC.
- **Overlay:** pin one comp and press **Ctrl+Shift+O** to show it on top of the game. The overlay is click-through, so it never steals your mouse. Run the game in **borderless** or **windowed** mode; exclusive fullscreen hides other windows.

## Staying within Riot's rules

The app only uses what Riot officially exposes on your own PC, and never reads game memory (Vanguard blocks that, and it's against policy).

| Data | Source |
| --- | --- |
| Client phase and mode | League Client API on `127.0.0.1` |
| In-game data (later) | Live Client Data API on `127.0.0.1:2999` |

In game, TFT overlays may only show static guides you picked before the game. No board-based advice, no scouting, no Legend win rates. See the [TFT policy](https://support-developer.riotgames.com/hc/en-us/articles/22698732381587-Teamfight-Tactics).

## Security

- No ads, analytics, or telemetry. The app makes no internet requests at runtime.
- Talks only to `127.0.0.1` over HTTPS, trusting **only** Riot's local root certificate (`src-tauri/certs/riotgames.pem`). System CAs are disabled for these calls.
- Client credentials are read from the running client each time and never stored.
- Strict content security policy: the UI can load only its own bundled files.
- The UI can call only two backend commands (`get_league_status`, `toggle_overlay`), and only from the main window. The overlay window can only listen for events. See `src-tauri/capabilities/`.
- Tauri is pinned to 2.11.1 or newer (fixes CVE-2026-42184). Dependabot opens weekly update PRs and CI fails on high-severity `npm audit` findings.

## Setup (Windows)

1. Install [Node.js 22+](https://nodejs.org), [Rust](https://rustup.rs), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) (Microsoft C++ Build Tools; WebView2 is already on Windows 10/11).
2. Install and fetch Riot's local root certificate once:

   ```sh
   npm install
   npm run fetch-cert
   ```

3. Run in development:

   ```sh
   npm run tauri dev
   ```

4. Build an installer (written to `src-tauri/target/release/bundle/nsis/`):

   ```sh
   npm run tauri build
   ```

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | React UI. `MainApp.tsx` is the main window, `Overlay.tsx` the overlay. |
| `src-tauri/src/league.rs` | Finds the client and reads its phase. |
| `src-tauri/src/lib.rs` | App setup, overlay toggle, hotkey, background polling. |
| `src-tauri/capabilities/` | What each window is allowed to call. |
| `src-tauri/tauri.conf.json` | Windows, CSP, bundle settings. |

## Roadmap

1. Champ select: runes, summoners, skill order, and one-click rune import.
2. In-game League build panel from the Live Client Data API.
3. Personal match history from the Riot API (personal key, kept out of the app).
4. Path of Exile price-check hotkey.

---

Overylay isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
