# Overylay

A personal, ad-free overlay for **Teamfight Tactics** and **League of Legends** on Windows, built with [Tauri 2](https://tauri.app). Path of Exile support is planned for later.

## What works now

The full list, grouped by game and with every hotkey, is in **[FEATURES.md](FEATURES.md)**.

- **Client detection:** finds the running League client and shows the current phase (lobby, queue, champ select, in game) and mode (TFT, League, ARAM: Mayhem, Arena and so on).
- **TFT comps:** write your own comp guides (units, items, traits, game plan) in the main window. They're saved locally on your PC. **Share** copies a comp as a short code a friend pastes in with **Paste a friend's comp**; no server involved.
- **TFT meta comps:** the **Meta comps** page lists the current top comps from OP.GG (units, carry items, traits, difficulty, average place, top 4 rate). **Pin to overlay** copies one into your comps and pins it for in-game use.
- **League champ select helper:** when you lock in a champion, the **Champ select** page shows Riot's recommended runes and summoner spells, a popular item build and skill order (Summoner's Rift, ARAM and ARAM: Mayhem), an **Import runes** button that saves the page into your client, and an **Import items** button that puts the item build in the in-game shop as an item set (both happen automatically when you lock in, unless you turn that off).
- **In-game League build:** once a League game starts, **Ctrl+Shift+O** shows your item build (starting items, core, boots, later items, skill order) instead of TFT comps. It uses the champion you locked in champ select, or asks the client if you started Overylay mid-game. Items you've already bought are dimmed with a tick.
- **TFT in-game boxes:** **Ctrl+Shift+O** shows a **Comps** box and an **Items** box, each its own window you drag by the title bar, resize from the corner and shrink to a tab. The Comps box shows the pinned comp as champion pictures with star goals and item pictures, Early/Mid/Late boards, carousel component priority, and 🔒 marks you set for champions that need unlocking; **☰** lets you pick another comp in game. The Items box is a recipe grid. Hover anything for details. A box only takes the mouse over its own area. Run the game in **borderless** or **windowed** mode; exclusive fullscreen hides other windows.
- **TFT item recipes:** the **Items & augments** page shows the current set's item combinations (component + component = item) as a grid and a list. It follows new sets on its own.
- **TFT item tier list and augments:** the **Items & augments** page also has **Item tiers** (S, A, B and C for craftable items, artifacts, emblems and support items, ranked by average placement in OP.GG's ranked games) and **Augments** (every augment in the set by Silver, Gold and Prismatic, with search, where you can give each one your own S to D letter).
- **Augment tier letters you set yourself:** for TFT (**Items & augments → Augments**) and ARAM: Mayhem (**Mayhem augments**). In TFT and in Mayhem games, **Ctrl+Shift+O** also shows an **Augments** box (starts as a tab) listing your letters, A–Z or by tier. It's only your letters, never stats, and it never reacts to the augments you're offered.
- **Move the overlay:** TFT boxes move any time. For the click-through League build card, press **Ctrl+Shift+M** (or **Move overlay** in the main window) to drag it anywhere and resize it from the bottom-right corner. Press **Done**, Enter or Esc to finish. Overylay remembers each spot, pulls windows back on screen if a monitor is unplugged, and **Reset** puts them back where they started.
- **Match history and post-game review:** the **Match history** page lists your last 20 League games (champion, result, KDA, CS, items) and TFT games (placement, final comp, traits, items). When a game ends, the tab opens with a summary of it compared with your usual numbers. It reads the League client's own history, so no Riot API key is needed.

## Staying within Riot's rules

The app only uses what Riot officially exposes on your own PC, and never reads game memory (Vanguard blocks that, and it's against policy).

| Data | Source |
| --- | --- |
| Client phase and mode | League Client API on `127.0.0.1` |
| Champ select pick, recommended runes and spells, rune and item set import, item/rune/champion names and icons | League Client API on `127.0.0.1` (Riot's own recommendations) |
| TFT item recipes and icons | [Community Dragon](https://www.communitydragon.org/) (`raw.communitydragon.org`), which republishes the game's own TFT data files each patch |
| TFT item tiers (average placement) and the augment list | [OP.GG's public MCP server](https://github.com/opgginc/opgg-mcp) (`mcp-api.op.gg`). No augment stats, and no win rates for Legends or Legend augments ([Riot's TFT policy](https://support-developer.riotgames.com/hc/en-us/articles/22698732381587-Teamfight-Tactics)) |
| Item build and skill order | [OP.GG's public MCP server](https://github.com/opgginc/opgg-mcp) (`mcp-api.op.gg`), optional |
| TFT meta comps and their item and trait names | OP.GG's public MCP server (`tft_list_meta_decks`, `tft_list_item_combinations`) |
| TFT item details and recipes in the Items and Comps boxes | OP.GG's public MCP server (`tft_list_item_combinations`) |
| TFT champion and item pictures, champion traits | League Client API on `127.0.0.1` (`tftchampions.json`, `tftitems.json`); Community Dragon's copy of the same files when the client isn't running |
| ARAM: Mayhem augment names and pictures | League Client API on `127.0.0.1` (`augment-lists.json`, `cherry-augments.json`); Community Dragon's copy when the client isn't running |
| Augment tier letters | You. Saved on your PC; no win rates (Riot doesn't allow League augment win rates, or TFT Legend ones) |
| Your champion in a game you joined before opening Overylay | League Client API on `127.0.0.1` |
| Which items you've bought (your own inventory only) | Live Client Data API on `127.0.0.1:2999` |
| Your match history and post-game summary (your own row only, no MMR or rank estimates) | League Client API on `127.0.0.1` (the client's own match history, no Riot API key) |

In League games the overlay shows the same pre-game build you saw in champ select, plus which of those items you already own. It never shows anything about other players.

In game, TFT overlays may only show static guides you picked before the game. No board-based advice, no scouting, no Legend win rates. See the [TFT policy](https://support-developer.riotgames.com/hc/en-us/articles/22698732381587-Teamfight-Tactics).

## Security

- No ads, analytics, or telemetry.
- Installed copies check `github.com/TWM95/Overylay/releases` once at startup for a newer version. Nothing about you is sent. An update is only installed if its signature matches the public key built into the app, and the signature must name the same version the release claims (so an old release can't be passed off as new). Builds you run with `npm run tauri dev` never check.
- Another internet request is the optional item build lookup from OP.GG during champ select. It sends just the champion, role and mode (never your Riot ID or account), uses HTTPS with standard certificates, follows no redirects, and is cached for an hour. Untick **Get items from OP.GG** on the **Champ select** page to turn it off.
- TFT meta comps are fetched from the same OP.GG server only when you open the **Meta comps** page or the comp list in the in-game **Comps** box, and kept in memory for an hour. Nothing about you is sent (only the app's name and version, which OP.GG asks apps to include).
- TFT item recipes are downloaded from `raw.communitydragon.org` only when you open the **Items & augments** page or turn the recipes on in the overlay, then saved (`tft-recipes.json` in the app's config folder) and rechecked at most every 12 hours. Nothing about you is sent. HTTPS only, redirects only within Community Dragon, and the download is size-capped. If it can't be reached, the last saved copy is used.
- Talks only to `127.0.0.1` over HTTPS, trusting **only** Riot's local root certificate (`src-tauri/certs/riotgames.pem`). System CAs are disabled for these calls.
- Client credentials are read from the running client each time and never stored.
- Strict content security policy: the UI can load only its own bundled files.
- The UI can call only the backend commands listed in `src-tauri/build.rs`, and only from the main window. Client images can only be read from the client's `/lol-game-data/assets/` folder.
- Importing runes never overwrites one of your own pages without asking. It reuses the page named `Overylay: …` if there is one, otherwise uses a free slot, otherwise asks before replacing your current page. Importing items only ever adds or replaces the app's own item set for that champion (tagged by its id, named `Overylay: …`); every other item set is saved back unchanged, and nothing is saved if the client's list can't be read. The overlay window can only listen for events, read the client status, and read the in-game build card and your items, and read the TFT item recipes. See `src-tauri/capabilities/`.
- Tauri is pinned to 2.11.1 or newer (fixes CVE-2026-42184). Dependabot opens weekly update PRs and CI fails on high-severity `npm audit` findings.

## Sharing with friends

Friends don't need to build anything. GitHub builds a Windows installer, and installed copies update themselves. See **[RELEASING.md](RELEASING.md)** for how to make a release and what to send your friends.

## Setup (Windows)

You only do steps 1 to 4 once. After that, step 5 is all you need to start the app.

None of the commands below need admin rights. The installers in step 1 may show a Windows "Do you want to allow this app to make changes" prompt, so click **Yes** there.

### 1. Install the tools

Install these in order, using the default options unless noted:

| Tool | Download | Notes |
| --- | --- | --- |
| Git | [git-scm.com/download/win](https://git-scm.com/download/win) | Used to download this repo. |
| Microsoft C++ Build Tools | [visualstudio.microsoft.com/visual-cpp-build-tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) | In the installer, tick **Desktop development with C++**, then Install. It's a large download. |
| Rust | [rustup.rs](https://rustup.rs) | Download `rustup-init.exe`, run it, and press **Enter** to accept the defaults. |
| Node.js (LTS) | [nodejs.org](https://nodejs.org) | Pick the **LTS** version. |

WebView2 is already part of Windows 10 and 11, so you don't need to install it.

**Restart your PC** after installing everything so Windows picks up the new tools.

### 2. Open a terminal

Press the **Windows key**, type **Terminal**, and open it. On older Windows 10 you can open **PowerShell** instead. Everything below is typed into this window, pressing **Enter** after each line.

Check that the tools are installed:

```powershell
git --version
node -v
cargo -V
```

**Success:** each line prints a version number. If one says "not recognized", reinstall that tool and restart your PC.

### 3. Download the code

This puts the project in a folder called `Overylay` inside your Documents folder:

```powershell
cd $HOME\Documents
git clone https://github.com/TWM95/Overylay.git
cd Overylay
```

The repo is private, so the first time Git opens a browser window asking you to sign in to GitHub. Sign in and approve it.

**Success:** run `dir`. You should see files such as `package.json` and `README.md`, plus folders `src` and `src-tauri`.

### 4. Install the app's packages and Riot's certificate

Run these from the `Overylay` folder in the same terminal:

```powershell
npm install
npm run fetch-cert
```

- `npm install` downloads the app's JavaScript packages. **Success:** it ends with a line like `added 26 packages`.
- `npm run fetch-cert` downloads Riot's local security certificate, which lets the app confirm it's really talking to the League client. **Success:** it prints `Saved src-tauri/certs/riotgames.pem`.

If PowerShell says **"running scripts is disabled on this system"**, run this once, answer `Y` if it asks, and then try again:

```powershell
Set-ExecutionPolicy -Scope CurrentUser RemoteSigned
```

### 5. Start the app

Whenever you want to use the app, open Terminal and run:

```powershell
cd $HOME\Documents\Overylay
npm run tauri dev
```

The first start compiles the app and takes **5 to 10 minutes**. Later starts take a few seconds.

**Success:** the Overylay window opens. The top bar says "League client not running" until you open League. After that it shows your status, such as "In lobby · TFT". Leave the terminal open while you use the app, because closing it closes the app.

Before you play, open the game's settings and set **Window Mode** to **Borderless**. If you don't, the overlay can't show on top of the game.

### Optional: build a normal installer

To install Overylay like a regular program with a Start menu entry, so you don't need the terminal, run:

```powershell
npm run tauri build
```

When it finishes, the installer is at `src-tauri\target\release\bundle\nsis\`. Double-click the `.exe` there to install it.

### Updating later

```powershell
cd $HOME\Documents\Overylay
git pull
npm install
```

## Project layout

| Path | What it is |
| --- | --- |
| `src/` | React UI. `MainApp.tsx` is the main window, `Overlay.tsx` the overlay, `ui.tsx` the shared icons and empty and loading states. |
| `src-tauri/src/league.rs` | Finds the client and reads its phase. |
| `src-tauri/src/champ.rs` | Champ select pick, Riot's recommended runes, rune import. |
| `src-tauri/src/item_sets.rs` | Saves the item build as an item set in the client. |
| `src-tauri/src/opgg.rs` | Item builds from OP.GG. |
| `src-tauri/src/ingame.rs` | The League build card in the overlay, and your bought items. |
| `src/BuildCard.tsx` | The League build card in the overlay. |
| `src/ChampSelect.tsx` | The League **Champ select** page. |
| `src-tauri/src/tft_items.rs` | TFT item recipes from Community Dragon. |
| `src/TftItems.tsx`, `src/RecipeCard.tsx` | The **Items & augments** page and the recipe grid. |
| `src-tauri/src/lib.rs` | App setup, overlay toggle, hotkey, background polling. |
| `src-tauri/capabilities/` | What each window is allowed to call. |
| `src-tauri/tauri.conf.json` | Windows, CSP, bundle settings. |

## Roadmap

1. ~~Champ select: runes, summoners, skill order, and one-click rune import.~~ Done.
2. ~~In-game League build panel from the Live Client Data API.~~ Done.
3. Personal match history from the Riot API (personal key, kept out of the app).
4. Path of Exile price-check hotkey.

---

Overylay isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties are trademarks or registered trademarks of Riot Games, Inc.
