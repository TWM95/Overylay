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
  const mode = s.gameMode === "TFT" ? "TFT" : s.gameMode === "CLASSIC" ? "League" : s.gameMode;
  return mode ? `${phase} · ${mode}` : phase;
}
