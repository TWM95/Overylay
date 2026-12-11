import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { loadOnline } from "./settings";
import type { BuildCard as Card, CardItem } from "./types";

const POSITIONS: Record<string, string> = {
  top: "Top",
  jungle: "Jungle",
  middle: "Mid",
  bottom: "Bot",
  utility: "Support",
};

/** How often to check which items you've bought, while the card is showing. */
const OWNED_EVERY_MS = 3000;
/** How often to try again if the build couldn't load (e.g. the game is still loading). */
const RETRY_EVERY_MS = 10000;

/**
 * Your League item build during a game, in the overlay.
 * Items you already own are dimmed with a tick, read from Riot's Live Client Data API.
 */
export default function BuildCard({ visible }: { visible: boolean }) {
  const [card, setCard] = useState<Card | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [owned, setOwned] = useState<Set<number>>(new Set());
  const [attempt, setAttempt] = useState(0);

  // Load the card when shown. The app keeps it, so showing it again is instant.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    invoke<Card>("get_game_build", { online: loadOnline() })
      .then((c) => {
        if (cancelled) return;
        setCard(c);
        setError(null);
      })
      .catch((e) => !cancelled && setError(String(e)));
    return () => {
      cancelled = true;
    };
  }, [visible, attempt]);

  // Try again while it's failing (e.g. the game is still loading), or OP.GG couldn't be reached.
  const failing = error !== null || card?.retry === true;
  useEffect(() => {
    if (!visible || !failing) return;
    const t = window.setTimeout(() => setAttempt((n) => n + 1), RETRY_EVERY_MS);
    return () => window.clearTimeout(t);
  }, [visible, failing, attempt]);

  // Which items you have, while the card is on screen.
  useEffect(() => {
    if (!visible) return;
    let cancelled = false;
    const check = () =>
      invoke<number[]>("get_owned_items")
        .then((ids) => !cancelled && setOwned(new Set(ids)))
        .catch(() => {});
    check();
    const t = window.setInterval(check, OWNED_EVERY_MS);
    return () => {
      cancelled = true;
      window.clearInterval(t);
    };
  }, [visible]);

  if (!card) {
    return (
      <div className="build-card">
        <p className="muted small">{error ?? "Loading your build…"}</p>
      </div>
    );
  }

  const role = POSITIONS[card.position] ?? (card.gameMode === "ARAM" ? "ARAM" : "");
  const hasItems = card.starter.length + card.core.length + card.boots.length + card.later.length > 0;

  return (
    <div className="build-card">
      <div className="build-head">
        <ItemIcon src={card.portrait} alt={card.champion} size={32} />
        <div>
          <strong>{card.champion}</strong>
          {role && <span className="muted small"> · {role}</span>}
        </div>
      </div>
      {card.note && <p className="muted small">{card.note}</p>}
      {hasItems && (
        <>
          <Row label="Start" items={card.starter} owned={owned} />
          <Row label="Core" items={card.core} owned={owned} arrows />
          <Row label="Boots" items={card.boots} owned={owned} />
          <Row label="Later" items={card.later} owned={owned} />
        </>
      )}
      {card.skillPriority.length > 0 && (
        <div className="build-row">
          <span className="build-label">Skills</span>
          <span className="skills">{card.skillPriority.join(" > ")}</span>
        </div>
      )}
      {hasItems && (
        <p className="build-source">
          OP.GG{card.games ? ` · ${card.games.toLocaleString()} games` : ""}
          {card.winRate != null ? ` · ${(card.winRate * 100).toFixed(1)}% win` : ""}
        </p>
      )}
    </div>
  );
}

function Row({
  label,
  items,
  owned,
  arrows = false,
}: {
  label: string;
  items: CardItem[];
  owned: Set<number>;
  arrows?: boolean;
}) {
  if (items.length === 0) return null;
  return (
    <div className="build-row">
      <span className="build-label">{label}</span>
      <div className="build-items">
        {items.map((item, i) => (
          <span key={`${item.id}-${i}`} className="item">
            {arrows && i > 0 && <span className="muted">›</span>}
            <span className={owned.has(item.id) ? "build-item owned" : "build-item"}>
              <ItemIcon src={item.icon} alt={owned.has(item.id) ? `${item.name} (bought)` : item.name} size={26} />
              {owned.has(item.id) && <span className="tick">✓</span>}
            </span>
          </span>
        ))}
      </div>
    </div>
  );
}

function ItemIcon({ src, alt, size }: { src: string; alt: string; size: number }) {
  return src ? (
    <img className="icon" src={src} alt={alt} title={alt} width={size} height={size} />
  ) : (
    <span className="icon icon-missing" style={{ width: size, height: size }} title={alt} />
  );
}
