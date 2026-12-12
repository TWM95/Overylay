import type { LeagueStatus } from "./types";

const PHASES: Record<string, string> = {
  None: "In client",
  Lobby: "In lobby",
  Matchmaking: "In queue",
  ReadyCheck: "Match found",
  ChampSelect: "Champ select",
  GameStart: "Loading game",
  InProgress: "In game",
  WaitingForStats: "Game ended",
  PreEndOfGame: "Game ended",
  EndOfGame: "Post-game",
  Reconnect: "Reconnect needed",
};

export function describeStatus(s: LeagueStatus | null): string {
  if (!s) return "Starting…";
  if (!s.clientRunning) return "League client not running";
  if (s.error) return s.error;
  const phase = s.phase ? (PHASES[s.phase] ?? s.phase) : "Connected";
  const names: Record<string, string> = { TFT: "TFT", CLASSIC: "League", KIWI: "ARAM: Mayhem", CHERRY: "Arena" };
  const mode = s.gameMode ? (names[s.gameMode] ?? s.gameMode) : s.gameMode;
  return mode ? `${phase} · ${mode}` : phase;
}
