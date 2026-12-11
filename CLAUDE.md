# Working on Overylay

## Keep FEATURES.md up to date

[FEATURES.md](FEATURES.md) lists every feature people can use, grouped by game, plus the hotkeys and what's planned.

Any pull request that adds, changes or removes a user-facing feature (anything a player can see, click, press or turn on or off) must update FEATURES.md in the same PR:

- Put the feature under its game (**Teamfight Tactics**, **League of Legends**, or **Every game** if it isn't tied to one). Add a new `## <Game>` section when a new game gets its first feature, and take it out of **Planned**.
- Add or change a row in the **Hotkeys** table for any new or changed shortcut.
- Remove features that are removed.
- Write for friends and family who aren't technical: say what it does and which button or key to use, not how it's built.

Changes with nothing a player would notice (refactors, tests, CI, dependency bumps) don't need a FEATURES.md change.

The README's "What works now" section is a shorter summary; keep it consistent when you touch it.
