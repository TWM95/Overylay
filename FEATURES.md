# Overylay features

Everything Overylay can do today, grouped by game. Overylay runs on Windows and works with **League of Legends** and **Teamfight Tactics (TFT)**.

> This list is kept up to date: every change that adds, changes or removes a feature also updates this file.

## Hotkeys

| Keys | What it does |
| --- | --- |
| **Ctrl+Shift+O** | Show or hide the overlay on top of your game. |
| **Ctrl+Shift+M** | Move the overlay: drag it anywhere and resize it from the bottom-right corner. Press it again, or **Enter** or **Esc**, to finish. |

The hotkeys work even while the game is focused. Set the game's **Window Mode** to **Borderless** (or windowed), because full screen hides the overlay.

## Teamfight Tactics

- **Your own comp guides.** In the **TFT comps** tab, press **+ New** to write a comp: name, difficulty (easy, medium or hard), game plan, traits, units with their items, and notes. You can **Edit** or **Delete** a comp later. Comps are saved on your PC only.
- **Meta comps browser.** The **TFT meta** tab lists today's top comps from OP.GG, best tier first (OP, S, A…). Each one shows its units (carries first, with their items), active traits, difficulty, when to level or roll, and how it does: average place, top 4 rate and how often it's played. Use the tier buttons to filter, open **Earlier boards** to see what to play at levels 5 and 7, and press **Check for new data** to refresh (it also refreshes by itself every hour).
- **Pin a meta comp.** Press **Pin to overlay** on any meta comp to copy it into your **TFT comps** list and pin it, so **Ctrl+Shift+O** shows it in game. **Copy to My comps** saves it without pinning. Copies are yours to edit. The overlay shows only the guide, never the stats.
- **Pin a comp to the overlay.** Pick a comp and press **Pin to overlay**. Press **Ctrl+Shift+O** in a TFT game and it shows on top of the game. A 📌 marks the pinned comp in the list.
- **Click-through overlay.** The overlay never takes your mouse, so you can keep playing while it's up.
- **Item recipes.** The **TFT items** tab shows every item combination for the current set (component + component = item), as a grid and as a list. It updates by itself when a new set comes out, and **Check for new data** checks right away.
- **Item tier list.** In the **TFT items** tab, press **Item tiers** to see items sorted into S, A, B and C, with separate lists for **Craftable** items, **Artifacts**, **Emblems** and **Support** items. Tiers come from how well the champions holding each item placed in recent ranked games (from OP.GG), and the small number under each item is its average placement (lower is better). Hover an item to see its recipe and top-4 rate. It's only in the main window, not on the overlay.
- **Augment list.** Press **Augments** in the **TFT items** tab to see every augment in the current set, grouped into Prismatic, Gold and Silver, with what each one does. Type in the search box to find one by name or effect. There are no augment stats or win rates.
- **Recipe grid on the overlay.** Tick **Show the recipe grid on the overlay** in the **TFT items** tab to keep the recipe grid on the overlay during TFT games, under your pinned comp.
- **TFT match history.** In the **Match history** tab, press **TFT** to see your last 20 TFT games: your placement, game mode, level, active traits, and your final board with each unit's stars and items.
- **TFT post-game summary.** When a TFT game is over, the **Match history** tab opens with your placement, final comp and traits, and how it compares with your usual placement. It can take a few minutes, because the client only saves the game once the whole lobby has finished.
- **Follows Riot's TFT rules.** In game, the overlay only shows guides you picked before the game. It never gives advice based on your board and never scouts other players.

## League of Legends

- **Champ select helper.** When a League champ select starts, the app switches to the **League champ select** tab on its own. Once you lock in your champion it shows:
  - Riot's recommended **runes** and **summoner spells** for your champion and role (some champions have more than one page to choose from).
  - A popular **item build** (starting items, core items, boots and later items) and **skill order**, from OP.GG.
- **One-click rune import.** Press **Import runes** to save the page into your League client. It never overwrites one of your own rune pages without asking first. Summoner spells aren't changed; set those in the client yourself.
- **One-click item set import.** Press **Import items** under the item build to save it into your League client as an item set named after your champion, like **Overylay: Ahri**. In game, open the shop (**P**) and pick it under **Item Sets** to see your starting items, core items (with the skill order), boots and later items. Importing again for the same champion updates that set instead of adding another one. Your own item sets are never changed or deleted.
- **Automatic item import (optional).** Tick **Import automatically when I lock in** next to the **Import items** button and the item set is saved by itself every time you lock in a champion. It's off until you turn it on.
- **OP.GG switch.** Untick **Get items from OP.GG (online)** in the champ select tab if you'd rather the app stayed offline. Runes and spells still work, because they come from your League client. Item import needs this switch on, because the items come from OP.GG.
- **In-game build card.** Once your League game starts, press **Ctrl+Shift+O** to see the same item build and skill order on top of the game. Items you've already bought are dimmed with a tick. It works even if you opened Overylay after the game had started.
- **League match history.** In the **Match history** tab, press **League** to see your last 20 games: champion, win or loss (remakes are marked), game mode, KDA, CS and CS a minute, and your final items. **Refresh** loads the list again.
- **Post-game review.** About a minute after a League game ends, the **Match history** tab opens with a summary: KDA, deaths, CS a minute, damage to champions, gold, vision and items, each compared with your usual from your other recent games (green is better, red is worse). Press **Dismiss** to hide it.
- **Only about you.** The overlay never shows anything about other players. Match history shows only your own games and stats, never other players' names or ranks, and never estimates MMR.

## Every game

- **Shows what the client is doing.** The top bar shows whether the League client is running, what you're doing (lobby, queue, champ select or in game) and the mode (TFT or League).
- **Right overlay for the game.** The overlay shows your pinned comp in TFT and your build in League games, and hides itself when you switch between them. In League lobbies and champ select it stays off.
- **Move and resize the overlay.** Press **Ctrl+Shift+M** (or **Move overlay** in the main window), then drag and resize. Overylay remembers where you put it, pulls it back on screen if you unplug a monitor, and **Reset** puts it back where it started. The card scales with the overlay's size.
- **Easy install and automatic updates.** Friends can install Overylay with a normal Windows installer. When a new version is out, a banner offers **Update and restart** (or **Later**). Updates are checked for their signature before they install.
- **No ads, no tracking.** No ads, no analytics, and no account details are ever sent anywhere. Match history comes from your own League client, so you don't need a Riot API key. The only things the app downloads from the internet are updates, the OP.GG item build (which you can turn off), TFT item recipes, the TFT item tier list and augment list (from OP.GG), and the TFT meta comps (only when you open the **TFT meta** tab).

## Planned

These aren't available yet.

- **Path of Exile:** a price-check hotkey. Not started yet.
