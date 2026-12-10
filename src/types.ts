/** Mirrors `LeagueStatus` in src-tauri/src/league.rs. */
export interface LeagueStatus {
  clientRunning: boolean;
  phase: string | null;
  gameMode: string | null;
  queueId: number | null;
  error: string | null;
}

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
