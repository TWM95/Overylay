# Overylay features

Everything Overylay can do today, grouped by game. Overylay runs on Windows and works with **League of Legends** and **Teamfight Tactics (TFT)**.

> This list is kept up to date: every change that adds, changes or removes a feature also updates this file.

## Hotkeys

| Keys | What it does |
| --- | --- |
| **Ctrl+Shift+O** | Show or hide the overlay on top of your game (in TFT, the **Comps**, **Items** and **Augments** boxes; in ARAM: Mayhem, the build card and the **Augments** box). |
| **Ctrl+Shift+M** | Move mode. For the League build card: drag it anywhere and resize it from the bottom-right corner, then press it again, or **Enter** or **Esc**, to finish. TFT boxes can be dragged any time; move mode just outlines them and offers **Reset**. |
| **Right-click** a champion in the TFT **Comps** box | Mark it as "needs unlocking" (🔒), or clear the mark. |

The hotkeys work even while the game is focused. Set the game's **Window Mode** to **Borderless** (or windowed), because full screen hides the overlay.

## Teamfight Tactics

- **Your own comp guides.** In the **My comps** page, press **New comp** to write a comp: name, difficulty (easy, medium or hard), game plan, traits, units with their items, and notes. You can **Edit** or **Delete** a comp later. Comps are saved on your PC only.
- **Meta comps browser.** The **Meta comps** page lists today's top comps from OP.GG, best tier first (OP, S, A…). Each one shows its units (carries first, with their items), active traits, difficulty, when to level or roll, and how it does: average place, top 4 rate and how often it's played. Use the tier buttons to filter, open **Earlier boards** to see what to play at levels 5 and 7, and press **Check for new data** to refresh (it also refreshes by itself every hour).
- **Pin a meta comp.** Press **Pin to overlay** on any meta comp to copy it into your **My comps** list and pin it, so **Ctrl+Shift+O** shows it in game. **Copy to My comps** saves it without pinning. Copies are yours to edit. The overlay shows only the guide, never the stats.
- **Share comps with friends.** Select a comp on the **My comps** page and press **Share** to copy a short code (it starts with **OVY1-**) to send to a friend, for example on Discord. Meta comps on the **Meta comps** page have a **Share** button too. Your friend presses **Paste a friend's comp** under their list on the **My comps** page, pastes the code (or the whole message with it), checks the preview and presses **Add and pin to overlay** or **Add to My comps**. The whole comp is inside the code, so nothing is uploaded and it works without internet. Their copy is theirs to edit.
- **Pin a comp to the overlay.** Pick a comp and press **Pin to overlay**. Press **Ctrl+Shift+O** in a TFT game and it shows on top of the game. A 📌 marks the pinned comp in the list.
- **In-game boxes.** In TFT, **Ctrl+Shift+O** shows two boxes on top of the game: **Comps** and **Items**. Each one is separate: drag it by its title bar, resize it from its bottom-right corner, and press **—** to shrink it to a small tab (press **▢** on the tab to open it again). Overylay remembers where each box is, how big it is and whether it's shrunk. A box only takes your mouse when the pointer is over it; everywhere else, clicks go to the game.
- **Pictures with details on hover.** Champions and items in the boxes show as pictures. Hover one to see its name and details: for a champion, its star goal, traits and items; for an item, its recipe and what it does. Pictures come from your League client, so they work on patch day. If a picture can't be found, you'll see short letters instead.
- **Pick a comp in game.** In the **Comps** box, press **☰** to scroll through your own comps and today's meta comps, and click one to pin it (press **‹** to go back). It's also saved to your **My comps** list. The list shows only the guides, never tiers or stats.
- **Pinned comp as pictures.** The **Comps** box shows the pinned comp's champions as pictures, with a star goal on each (★★ or gold ★★★) and its recommended items as small pictures underneath. Carries have a gold border.
- **Early, mid and late boards.** For meta comps, press **Early**, **Mid** or **Late** in the **Comps** box to see which champions to play at level 5, level 7 and at the end.
- **Carousel priority.** The bottom of the **Comps** box shows which components to grab on carousels, most needed first, with how many of each the comp's items use. It comes only from the guide, never from your board.
- **Champions that need unlocking.** Right-click a champion in the **Comps** box to mark it with a 🔒 (right-click again to clear it). The mark shows everywhere that champion appears and is saved on your PC. You set these yourself, because the data sources don't say which champions need unlocking.
- **Items box.** A component × component grid of what each pair makes, with pictures. Hover any item for its recipe and what it does. It starts shrunk to a tab, since it's mostly a quick reference.
- **Item recipes.** The **Items & augments** page shows every item combination for the current set (component + component = item), as a grid and as a list. It updates by itself when a new set comes out, and **Check for new data** checks right away. In game, use the **Items** box instead.
- **Item tier list.** In the **Items & augments** page, press **Item tiers** to see items sorted into S, A, B and C, with separate lists for **Craftable** items, **Artifacts**, **Emblems** and **Support** items. Tiers come from how well the champions holding each item placed in recent ranked games (from OP.GG), and the small number under each item is its average placement (lower is better). Hover an item to see its recipe and top-4 rate. It's only in the main window, not on the overlay.
- **Augment list with your own tier letters.** Press **Augments** in the **Items & augments** page to see every augment in the current set, grouped into Prismatic, Gold and Silver, with what each one does. Type in the search box to find one by name or effect. Press **S**, **A**, **B**, **C** or **D** next to an augment to give it your own letter (press it again to clear it), and **By my tiers** to sort the list by your letters. **Clear all** removes every letter. The letters are saved on your PC. There are no augment stats or win rates: the letters are only yours.
- **Augments box in game.** In TFT, **Ctrl+Shift+O** also shows an **Augments** box, which starts as a small tab: press **▢** to open it. It lists the augments you gave a letter, A to Z (or **By tier**), with the letter next to each; **All** shows every augment. Hover one to see what it does. It never pops up or changes by itself when augments are offered: it's a list you open and read yourself.
- **TFT match history.** In the **Match history** page, press **TFT** to see your last 20 TFT games: your placement, game mode, level, active traits, and your final board with each unit's stars and items.
- **TFT post-game summary.** When a TFT game is over, the **Match history** page opens with your placement, final comp and traits, and how it compares with your usual placement. It can take a few minutes, because the client only saves the game once the whole lobby has finished.
- **Follows Riot's TFT rules.** In game, the boxes only show guides, item info and augment letters you pick yourself. They never give advice based on your board or shop, never scout other players, and never show win rates or placements.

## League of Legends

- **Champ select helper.** When a League champ select starts, the app switches to the **Champ select** page on its own. Once you lock in your champion it shows:
  - Riot's recommended **runes** and **summoner spells** for your champion and role (some champions have more than one page to choose from).
  - A popular **item build** (starting items, core items, boots and later items) and **skill order**, from OP.GG. It works in Summoner's Rift games and in ARAM and ARAM: Mayhem (which use OP.GG's ARAM builds). If you don't have a role, like in Normal Blind, it uses your champion's most played role. Modes OP.GG has no builds for, like Arena and URF, show a short note instead.
- **One-click rune import.** Press **Import runes** to save the page into your League client. It never overwrites one of your own rune pages without asking first. Summoner spells aren't changed; set those in the client yourself.
- **One-click item set import.** Press **Import items** under the item build to save it into your League client as an item set named after your champion, like **Overylay: Ahri**. In game, open the shop (**P**) and pick it under **Item Sets** to see your starting items, core items (with the skill order), boots and later items. Importing again for the same champion updates that set instead of adding another one. Your own item sets are never changed or deleted.
- **Automatic rune and item import.** As soon as you lock in a champion, the app imports Riot's first recommended rune page and the OP.GG item set for you, so you don't have to press anything. Both are on to start with. To turn either one off, untick **Import automatically when I lock in** next to the **Import runes** or **Import items** button. Automatic rune import still never overwrites one of your own rune pages: if all your pages are in use, it asks first. If you pick a different rune page from the tabs, press **Import runes** to use that one instead.
- **OP.GG switch.** Untick **Get items from OP.GG (online)** on the **Champ select** page if you'd rather the app stayed offline. Runes and spells still work, because they come from your League client. Item import needs this switch on, because the items come from OP.GG.
- **In-game build card.** Once your League game starts, press **Ctrl+Shift+O** to see the same item build and skill order on top of the game. Items you've already bought are dimmed with a tick. It works even if you opened Overylay after the game had started.
- **ARAM: Mayhem augment letters.** The **Mayhem augments** page (under League of Legends) lists every Mayhem augment with its picture, grouped into Prismatic, Gold and Silver. Search by name, and press **S**, **A**, **B**, **C** or **D** to give one your own letter (press it again to clear it). **By my tiers** sorts by your letters. They're saved on your PC.
- **Augments box in Mayhem games.** In an ARAM: Mayhem game, **Ctrl+Shift+O** shows the **Augments** box next to the build card. It starts as a small tab: press **▢** to open it, drag it by its title bar and resize it from the corner. It lists your letters A to Z (or **By tier**; **All** shows every augment). It's only your own letters, never win rates, and it doesn't react to the augments you're offered.
- **League match history.** In the **Match history** page, press **League** to see your last 20 games: champion, win or loss (remakes are marked), game mode, KDA, CS and CS a minute, and your final items. **Refresh** loads the list again.
- **Post-game review.** About a minute after a League game ends, the **Match history** page opens with a summary: KDA, deaths, CS a minute, damage to champions, gold, vision and items, each compared with your usual from your other recent games (green is better, red is worse). Press **Dismiss** to hide it.
- **Only about you.** The overlay never shows anything about other players. Match history shows only your own games and stats, never other players' names or ranks, and never estimates MMR.

## Every game

- **Main window menu.** The menu on the left groups everything by game: **My comps**, **Meta comps** and **Items & augments** under Teamfight Tactics, **Champ select** and **Mayhem augments** under League of Legends, and **Match history** for both. A gold dot next to **Match history** means a new game summary is waiting. If you make the window narrow, the menu shrinks to just its icons (hover one to see its name).
- **Overlay buttons in the menu.** The bottom of the menu has **Show overlay** and **Move overlay**, with their shortcuts next to them.
- **Shows what the client is doing.** The bottom of the menu shows whether the League client is running, what you're doing (lobby, queue, champ select or in game) and the mode (TFT, League, or names like ARAM: Mayhem and Arena).
- **Right overlay for the game.** The overlay shows the TFT boxes in TFT, your build card in League games, and the build card plus the **Augments** box in ARAM: Mayhem, and hides itself when you switch between them. In League lobbies and champ select it stays off.
- **Move and resize the overlay.** TFT boxes move and resize any time (see above). For the League build card, press **Ctrl+Shift+M** (or **Move overlay** in the main window), then drag and resize. Overylay remembers where everything is, pulls it back on screen if you unplug a monitor, and **Reset** puts everything back where it started. The build card scales with its size.
- **Easy install and automatic updates.** Friends can install Overylay with a normal Windows installer. When a new version is out, a banner offers **Update and restart** (or **Later**). Updates are checked for their signature before they install.
- **No ads, no tracking.** No ads, no analytics, and no account details are ever sent anywhere. Match history comes from your own League client, so you don't need a Riot API key. The only things the app downloads from the internet are updates, the OP.GG item build (which you can turn off), TFT item recipes, the TFT item tier list, item list and augment list (from OP.GG), the TFT meta comps (only when you open the **Meta comps** page or the comp list in the **Comps** box), and champion, item and Mayhem augment pictures and names from Community Dragon when your League client isn't running.

## Planned

These aren't available yet.

- **Path of Exile:** a price-check hotkey. Not started yet.
