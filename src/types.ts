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

/** Mirrors `BuildCard` in src-tauri/src/ingame.rs. Icons are picture links from the app. */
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

/** Mirrors `ItemSetResult` in src-tauri/src/item_sets.rs. */
export interface ItemSetResult {
  setName: string;
  /** True when the app's earlier set for this champion was updated. */
  replaced: boolean;
}

export interface CompUnit {
  name: string;
  /** Recommended items for this unit, if it's a carry or tank. */
  items: string[];
  /** The game's id (`DA_Jhin19`), when known. Used to find its picture. */
  apiName?: string;
  /** Item ids, in the same order as `items`, when known. */
  itemIds?: string[];
  /** Star level to aim for (2 or 3). */
  stars?: number | null;
  /** A unit the comp is built around. */
  carry?: boolean;
}

/** What the board looks like earlier in the game. */
export interface CompStage {
  /** "Early" or "Mid". */
  label: string;
  level: number | null;
  units: { name: string; apiName?: string }[];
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
  /** Earlier boards, for comps copied from the meta list. */
  stages?: CompStage[];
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

/** Mirrors `MetaComps` in src-tauri/src/tft_meta.rs. From OP.GG. */
export interface MetaComps {
  setNumber: number | null;
  patch: string | null;
  /** ISO time OP.GG last updated its stats. */
  statsUpdated: string | null;
  /** Games the stats are based on. */
  games: number | null;
  comps: MetaComp[];
  /** Unix seconds when Overylay fetched this. */
  fetchedAt: number;
}

export interface MetaComp {
  id: string;
  name: string;
  /** "OP", "S", "A", "B", "C" or "". */
  tier: string;
  difficulty: "Easy" | "Medium" | "Hard" | null;
  /** Level to slow-roll at (reroll comps). Null for a normal leveling comp. */
  rollLevel: number | null;
  avgPlacement: number | null;
  /** 0 to 1. */
  top4Rate: number | null;
  /** 0 to 1. */
  pickRate: number | null;
  games: number | null;
  /** Carries first. */
  units: MetaUnit[];
  /** Active traits, strongest first. */
  traits: MetaTrait[];
  stages: MetaStage[];
}

export interface MetaUnit {
  apiName: string;
  name: string;
  items: string[];
  itemIds: string[];
  carry: boolean;
  stars: number | null;
}

export interface MetaTrait {
  name: string;
  count: number;
  /** 1 bronze, 2 silver, 3 gold, 4 gold (one-unit traits), 5 prismatic. */
  style: number;
}

export interface MetaStage {
  label: string;
  level: number | null;
  units: string[];
  unitIds: string[];
}

/** Mirrors src-tauri/src/tft_assets.rs. Icons are picture links from the app, or "" when there's no picture. */
export interface TftUnitInfo {
  apiName: string;
  name: string;
  traits: string[];
  icon: string;
}

export interface TftItemInfo {
  apiName: string;
  name: string;
  desc: string;
  /** apiNames of the two components, for craftable items. */
  components: string[];
  category: string;
  icon: string;
}

/** Keyed by the exact id or name that was asked for. */
export interface TftAssets {
  units: Record<string, TftUnitInfo>;
  items: Record<string, TftItemInfo>;
}

export interface TftItemReference {
  setNumber: number | null;
  components: TftItemInfo[];
  recipes: { from: [string, string]; item: TftItemInfo }[];
}

/** Mirrors src-tauri/src/history.rs. Icons are picture links from the app, or "" if missing. */
export interface Named {
  name: string;
  icon: string;
}

export interface LeagueGame {
  gameId: string;
  queue: string;
  /** Unix milliseconds. */
  playedAt: number;
  durationSecs: number;
  result: "win" | "loss" | "remake";
  championId: number;
  champion: Named;
  level: number;
  kills: number;
  deaths: number;
  assists: number;
  cs: number;
  gold: number;
  damage: number;
  vision: number;
  itemIds: number[];
  items: Named[];
}

export interface TftUnit {
  apiName: string;
  name: string;
  icon: string;
  stars: number;
  rarity: number;
  items: Named[];
}

export interface TftTrait {
  apiName: string;
  name: string;
  icon: string;
  units: number;
  /** 1 bronze, 2 silver, 3 gold, 4 prismatic. */
  style: number;
}

export interface TftGame {
  gameId: string;
  queue: string;
  playedAt: number;
  durationSecs: number;
  placement: number;
  level: number;
  setNumber: number;
  units: TftUnit[];
  traits: TftTrait[];
}

export interface MatchHistory {
  league: LeagueGame[];
  tft: TftGame[];
  leagueError: string | null;
  tftError: string | null;
}

export type PostGame = ({ kind: "league" } & LeagueGame) | ({ kind: "tft" } & TftGame);

/** An ARAM: Mayhem augment, from the game's own data. */
export interface MayhemAugment {
  /** The game's id, as match history uses it. */
  id: number;
  name: string;
  rarity: "silver" | "gold" | "prismatic";
  /** Picture link, or empty. */
  icon: string;
}
