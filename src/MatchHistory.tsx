import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { LeagueGame, LeagueStatus, MatchHistory as History, Named, PostGame, TftGame } from "./types";
import { EmptyState, Glyph, Loading } from "./ui";

function Icon({ item, size = 28 }: { item: Named; size?: number }) {
  return item.icon ? (
    <img className="icon" src={item.icon} alt={item.name} title={item.name} width={size} height={size} />
  ) : (
    <span className="icon icon-missing" style={{ width: size, height: size }} title={item.name} />
  );
}

function duration(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = Math.floor(secs % 60);
  return `${m}:${s.toString().padStart(2, "0")}`;
}

function when(ms: number): string {
  if (!ms) return "";
  const mins = Math.round((Date.now() - ms) / 60000);
  if (mins < 60) return `${Math.max(mins, 1)} min ago`;
  const hours = Math.round(mins / 60);
  if (hours < 24) return `${hours} h ago`;
  return new Date(ms).toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

function kda(g: LeagueGame): string {
  return g.deaths === 0 ? "Perfect" : ((g.kills + g.assists) / g.deaths).toFixed(2);
}

function csPerMin(g: LeagueGame): number {
  return g.durationSecs > 0 ? g.cs / (g.durationSecs / 60) : 0;
}

function ordinal(n: number): string {
  return n === 1 ? "1st" : n === 2 ? "2nd" : n === 3 ? "3rd" : `${n}th`;
}

const RESULT: Record<LeagueGame["result"], string> = { win: "Victory", loss: "Defeat", remake: "Remake" };

function average(values: number[]): number | null {
  return values.length ? values.reduce((a, b) => a + b, 0) / values.length : null;
}

/** "+1.2 vs your usual" with a colour, or nothing if there's nothing to compare with. */
function Versus({ value, usual, digits = 1, lowerIsBetter = false }: {
  value: number;
  usual: number | null;
  digits?: number;
  lowerIsBetter?: boolean;
}) {
  if (usual == null) return null;
  const diff = value - usual;
  const better = lowerIsBetter ? diff < 0 : diff > 0;
  const shown = Math.abs(diff) < 10 ** -digits / 2 ? "same as" : `${diff > 0 ? "+" : "−"}${Math.abs(diff).toFixed(digits)} vs`;
  return (
    <span className={`versus ${diff === 0 ? "" : better ? "good" : "bad"}`}>
      {shown} your usual ({usual.toFixed(digits)})
    </span>
  );
}

function TftComp({ game, size = 36 }: { game: TftGame; size?: number }) {
  const units = [...game.units].sort((a, b) => b.rarity - a.rarity || b.stars - a.stars);
  return (
    <div className="tft-units">
      {units.map((u, i) => (
        <div className="tft-unit" key={`${u.apiName}-${i}`} title={u.name}>
          <span className="stars">{"★".repeat(u.stars)}</span>
          <Icon item={u} size={size} />
          <span className="unit-name">{u.name}</span>
          <span className="unit-items">
            {u.items.map((it, j) => (
              <Icon key={j} item={it} size={Math.round(size / 2.2)} />
            ))}
          </span>
        </div>
      ))}
    </div>
  );
}

function Traits({ game }: { game: TftGame }) {
  const styles = ["", "bronze", "silver", "gold", "prismatic"];
  return (
    <div className="tft-traits">
      {game.traits.map((t) => (
        <span key={t.apiName} className={`trait ${styles[t.style] ?? "gold"}`} title={t.name}>
          {t.icon && <img src={t.icon} alt="" width={16} height={16} />}
          {t.units} {t.name}
        </span>
      ))}
    </div>
  );
}

/** The summary shown right after a game. */
function PostGameCard({ game, history, onClose }: { game: PostGame; history: History | null; onClose: () => void }) {
  if (game.kind === "league") {
    const others = (history?.league ?? []).filter((g) => g.gameId !== game.gameId && g.result !== "remake");
    const usualKda = average(others.map((g) => (g.kills + g.assists) / Math.max(g.deaths, 1)));
    const usualCs = average(others.map(csPerMin));
    const usualDmg = average(others.map((g) => (g.durationSecs > 0 ? g.damage / (g.durationSecs / 60) : 0)));
    const usualDeaths = average(others.map((g) => g.deaths));
    const mins = Math.max(game.durationSecs / 60, 1);
    return (
      <section className={`panel post-game ${game.result}`}>
        <div className="panel-head">
          <h2>Last game: {RESULT[game.result]}</h2>
          <button onClick={onClose}>Dismiss</button>
        </div>
        <div className="champ-head">
          <Icon item={game.champion} size={56} />
          <div>
            <strong>{game.champion.name}</strong>
            <div className="muted small">
              {game.queue} · {duration(game.durationSecs)} · level {game.level}
            </div>
          </div>
        </div>
        <ul className="review">
          <li>
            <strong>
              {game.kills} / {game.deaths} / {game.assists}
            </strong>{" "}
            ({kda(game)} KDA) <Versus value={(game.kills + game.assists) / Math.max(game.deaths, 1)} usual={usualKda} />
          </li>
          <li>
            <strong>{game.deaths}</strong> deaths <Versus value={game.deaths} usual={usualDeaths} lowerIsBetter />
          </li>
          <li>
            <strong>{game.cs}</strong> CS ({csPerMin(game).toFixed(1)} a minute){" "}
            <Versus value={csPerMin(game)} usual={usualCs} />
          </li>
          <li>
            <strong>{game.damage.toLocaleString()}</strong> damage to champions ({Math.round(game.damage / mins)} a
            minute) <Versus value={game.damage / mins} usual={usualDmg} digits={0} />
          </li>
          <li>
            <strong>{game.gold.toLocaleString()}</strong> gold · vision score <strong>{game.vision}</strong>
          </li>
        </ul>
        <div className="item-icons">
          {game.items.map((it, i) => (
            <Icon key={i} item={it} size={32} />
          ))}
        </div>
        {others.length > 0 && (
          <p className="muted small">"Your usual" is your average over your other recent League games here.</p>
        )}
      </section>
    );
  }
  const others = (history?.tft ?? []).filter((g) => g.gameId !== game.gameId);
  const usualPlace = average(others.map((g) => g.placement));
  const top4 = game.placement <= 4;
  return (
    <section className={`panel post-game ${top4 ? "win" : "loss"}`}>
      <div className="panel-head">
        <h2>
          Last game: {ordinal(game.placement)} place{game.placement === 1 ? " 🏆" : top4 ? " (top 4)" : ""}
        </h2>
        <button onClick={onClose}>Dismiss</button>
      </div>
      <div className="muted small">
        {game.queue} · {duration(game.durationSecs)} · level {game.level}{" "}
        {usualPlace != null && (
          <Versus value={game.placement} usual={usualPlace} lowerIsBetter />
        )}
      </div>
      <Traits game={game} />
      <TftComp game={game} size={44} />
    </section>
  );
}

function LeagueRow({ g }: { g: LeagueGame }) {
  return (
    <li className={`game-row ${g.result}`}>
      <Icon item={g.champion} size={40} />
      <div className="game-main">
        <strong>{RESULT[g.result]}</strong>
        <span className="muted small">
          {g.queue} · {duration(g.durationSecs)} · {when(g.playedAt)}
        </span>
      </div>
      <div className="game-stat">
        <strong>
          {g.kills} / {g.deaths} / {g.assists}
        </strong>
        <span className="muted small">{kda(g)} KDA</span>
      </div>
      <div className="game-stat">
        <strong>{g.cs} CS</strong>
        <span className="muted small">{csPerMin(g).toFixed(1)}/min</span>
      </div>
      <div className="item-icons">
        {g.items.map((it, i) => (
          <Icon key={i} item={it} size={24} />
        ))}
      </div>
    </li>
  );
}

function TftRow({ g }: { g: TftGame }) {
  return (
    <li className={`game-row tft ${g.placement <= 4 ? "win" : "loss"}`}>
      <div className="placement">{ordinal(g.placement)}</div>
      <div className="game-main">
        <span className="muted small">
          {g.queue} · {duration(g.durationSecs)} · {when(g.playedAt)} · level {g.level}
        </span>
        <Traits game={g} />
        <TftComp game={g} size={30} />
      </div>
    </li>
  );
}

/** Main window tab: your recent games, and the summary of the game that just ended. */
export default function MatchHistory({
  status,
  postGame,
  onDismiss,
}: {
  status: LeagueStatus | null;
  postGame: PostGame | null;
  onDismiss: () => void;
}) {
  const [history, setHistory] = useState<History | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [game, setGame] = useState<"league" | "tft">(() => (status?.gameMode === "TFT" ? "tft" : "league"));
  const running = status?.clientRunning ?? false;

  function load() {
    setLoading(true);
    setError(null);
    invoke<History>("get_match_history")
      .then(setHistory)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  // Load when the client is up, and again when a new summary arrives.
  useEffect(() => {
    if (running) load();
  }, [running, postGame?.gameId]);

  useEffect(() => {
    if (postGame) setGame(postGame.kind);
  }, [postGame?.gameId]);

  const list = game === "league" ? history?.league : history?.tft;
  const listError = game === "league" ? history?.leagueError : history?.tftError;

  return (
    <div className="history">
      {postGame && <PostGameCard game={postGame} history={history} onClose={onDismiss} />}

      <div className="panel-head">
        <div className="tabs">
          <button className={game === "league" ? "active" : ""} onClick={() => setGame("league")}>
            League
          </button>
          <button className={game === "tft" ? "active" : ""} onClick={() => setGame("tft")}>
            TFT
          </button>
        </div>
        <button onClick={load} disabled={!running || loading}>
          <Glyph name="refresh" size={15} /> {loading ? "Loading…" : "Refresh"}
        </button>
      </div>

      {!running ? (
        <EmptyState icon="plug" title="Open the League client">
          Your recent games come straight from your League client, so it needs to be running.
        </EmptyState>
      ) : error ? (
        <p className="error">{error}</p>
      ) : listError ? (
        <p className="error">Couldn't load your {game === "league" ? "League" : "TFT"} games: {listError}</p>
      ) : !history ? (
        <Loading>Loading your games…</Loading>
      ) : list && list.length === 0 ? (
        <EmptyState icon="history" title={`No recent ${game === "league" ? "League" : "TFT"} games`}>
          Play a game on this account and it shows up here, with a summary right after it ends.
        </EmptyState>
      ) : (
        <ul className="game-list">
          {game === "league"
            ? history.league.map((g) => <LeagueRow key={g.gameId} g={g} />)
            : history.tft.map((g) => <TftRow key={g.gameId} g={g} />)}
        </ul>
      )}
      <p className="muted small">
        Only your own games and stats, straight from your League client. Nothing is sent anywhere, and no Riot key is
        needed.
      </p>
    </div>
  );
}
