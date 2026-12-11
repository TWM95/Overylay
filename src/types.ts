/** Mirrors `LeagueStatus` in src-tauri/src/league.rs. */
export interface LeagueStatus {
  clientRunning: boolean;
  phase: string | null;
  gameMode: string | null;
  queueId: number | null;
  /** 11 is Summoner's Rift, 12 is Howling Abyss (ARAM). */
  mapId: number | null;
  /** Your pick, only while in champ select. */
  champSelect: ChampSelectPick | null;
  error: string | null;
  /** What the overlay shows right now, or null when it's off. */
  overlay: "comps" | "build" | null;
}

export interface ChampSelectPick {
  championId: number;
  locked: boolean;
  /** "top", "jungle", "middle", "bottom", "utility", or "" in blind pick and ARAM. */
  position: string;
}

/** Mirrors the structs in src-tauri/src/champ.rs and opgg.rs. */
export interface Champion {
  id: number;
  name: string;
  alias: string;
  squarePortraitPath: string;
}

export interface Perk {
  id: number;
  name: string;
  iconPath: string;
}

export interface SummonerSpell {
  id: number;
  name: string;
  iconPath: string;
}

export interface RunePage {
  position: string;
  isDefault: boolean;
  primaryStyleId: number;
  subStyleId: number;
  perks: Perk[];
  summonerSpells: SummonerSpell[];
}

export interface ChampRunes {
  champion: Champion;
  pages: RunePage[];
}

export interface ItemSet {
  ids: number[];
  names: string[];
  icons: string[];
  games: number;
  winRate: number | null;
}

export interface ItemBuild {
  starter: ItemSet | null;
  boots: ItemSet | null;
  core: ItemSet | null;
  situational: ItemSet[];
  skillPriority: string[];
  winRate: number | null;
  games: number | null;
}

/** Mirrors `BuildCard` in src-tauri/src/ingame.rs. Icons are data: URLs. */
export interface CardItem {
  id: number;
  name: string;
  icon: string;
}

export interface BuildCard {
  champion: string;
  portrait: string;
  position: string;
  gameMode: string;
  starter: CardItem[];
  core: CardItem[];
  boots: CardItem[];
  later: CardItem[];
  skillPriority: string[];
  games: number | null;
  winRate: number | null;
  note: string | null;
  /** True when OP.GG couldn't be reached, so it's worth asking again soon. */
  retry: boolean;
}

export type ImportResult =
  | { kind: "created"; pageName: string }
  | { kind: "updated"; pageName: string }
  | { kind: "needsReplace"; replaceName: string };

export interface CompUnit {
  name: string;
  /** Recommended items for this unit, if it's a carry or tank. */
  items: string[];
}

/** A static TFT comp guide. Static guides are allowed in game by Riot's TFT policy. */
export interface Comp {
  id: string;
  name: string;
  difficulty: "Easy" | "Medium" | "Hard";
  /** e.g. "Fast 8", "Reroll at 6". */
  plan: string;
  traits: string[];
  units: CompUnit[];
  notes: string;
}

/** Mirrors `TftItem` in src-tauri/src/tft_items.rs. */
export interface TftItem {
  apiName: string;
  name: string;
  iconPath: string;
  /** `data:` URL, or "" if the icon couldn't be downloaded. */
  icon: string;
}

export interface TftRecipe {
  /** apiNames of the two components. */
  from: [string, string];
  item: TftItem;
}

/** The current TFT set's item recipes, from Community Dragon. */
export interface TftRecipes {
  setNumber: number;
  setName: string;
  components: TftItem[];
  recipes: TftRecipe[];
  /** Unix seconds when the data was last checked. */
  checkedAt: number;
  /** True when this is an older saved copy because the refresh failed. */
  stale: boolean;
}

/** Mirrors `ItemTier` in src-tauri/src/opgg_tft.rs. */
export interface TftItemTier {
  apiName: string;
  name: string;
  /** `core` (craftable), `artifact`, `emblem` or `support`. */
  category: string;
  /** Component names, for craftable items. */
  components: string[];
  tier: "S" | "A" | "B" | "C";
  avgPlacement: number;
  /** 0 to 1. */
  top4Rate: number;
  games: number;
}

export interface TftAugment {
  apiName: string;
  name: string;
  desc: string;
  rarity: "silver" | "gold" | "prismatic";
}

/** TFT item tiers and the augment list, from OP.GG. */
export interface TftTiers {
  patch: string;
  /** Best first within each category. */
  items: TftItemTier[];
  augments: TftAugment[];
  games: number;
  checkedAt: number;
  stale: boolean;
}
