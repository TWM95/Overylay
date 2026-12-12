import { useEffect, useState } from "react";
import { useAppEvent } from "../appEvents";
import AugmentPic from "../AugmentPic";
import { fetchAugments, letterRank, useAugmentTiers, type AugmentEntry, type AugmentGame } from "../augmentTiers";
import Box, { useTip } from "./Box";

const WHERE: Record<AugmentGame, string> = {
  tft: "Items & augments → Augments",
  mayhem: "Mayhem augments",
};

function Row({ a, letter }: { a: AugmentEntry; letter?: string }) {
  const tip = useTip();
  return (
    <li
      {...tip(
        <div className="tip-item">
          <strong>{a.name}</strong>
          {a.desc && <p className="tip-desc">{a.desc}</p>}
        </div>,
      )}
    >
      <span className={letter ? `mini-badge tier-${letter}` : "mini-badge none"}>{letter ?? "–"}</span>
      <AugmentPic src={a.icon} size={20} />
      <span className={`rarity-${a.rarity}`}>{a.name}</span>
    </li>
  );
}

/**
 * In-game augment box: the tier letters you set in the main window, nothing
 * else. It's a list you open and read yourself; it never reacts to the game
 * or the augments you're offered. No typing, so it never takes keys from the game.
 */
export default function AugmentsBox({ game }: { game: AugmentGame }) {
  const { tiers, reload } = useAugmentTiers(game);
  const [augments, setAugments] = useState<AugmentEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showAll, setShowAll] = useState(false);
  const [byTier, setByTier] = useState(false);

  function load() {
    fetchAugments(game)
      .then((a) => {
        setAugments(a);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  }

  useEffect(load, [game]);
  useAppEvent<boolean>("overlay-visibility", (shown) => {
    if (shown) {
      reload();
      if (!augments) load();
    }
  });

  const lettered = (augments ?? []).filter((a) => tiers[a.id]);
  const all = showAll || lettered.length === 0;
  const list = [...(all ? (augments ?? []) : lettered)].sort(
    (a, b) => (byTier ? letterRank(tiers[a.id]) - letterRank(tiers[b.id]) : 0) || a.name.localeCompare(b.name),
  );

  return (
    <Box title="Augments">
      {error && !augments && <p className="error small">{error}</p>}
      {!augments && !error && <p className="muted small">Loading…</p>}
      {augments && (
        <>
          <div className="aug-box-tools">
            <span className="seg">
              <button className={all ? "" : "active"} disabled={lettered.length === 0} onClick={() => setShowAll(false)}>
                Mine ({lettered.length})
              </button>
              <button className={all ? "active" : ""} onClick={() => setShowAll(true)}>
                All
              </button>
            </span>
            <span className="seg">
              <button className={byTier ? "" : "active"} onClick={() => setByTier(false)}>
                A–Z
              </button>
              <button className={byTier ? "active" : ""} onClick={() => setByTier(true)}>
                By tier
              </button>
            </span>
          </div>
          {lettered.length === 0 && (
            <p className="muted small">No letters yet. Set your own in the main window: {WHERE[game]}.</p>
          )}
          <ul className="aug-box-list">
            {list.map((a) => (
              <Row key={a.id} a={a} letter={tiers[a.id]} />
            ))}
          </ul>
          <p className="muted small box-foot">Your own letters, not stats.</p>
        </>
      )}
    </Box>
  );
}
