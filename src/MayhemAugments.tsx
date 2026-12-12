import { useEffect, useState } from "react";
import AugmentTierEditor from "./AugmentTierEditor";
import { fetchAugments, type AugmentEntry } from "./augmentTiers";
import { Glyph, Loading } from "./ui";

/** Main window page: every ARAM: Mayhem augment, with your own tier letters. */
export default function MayhemAugments() {
  const [augments, setAugments] = useState<AugmentEntry[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  function load() {
    setLoading(true);
    setError(null);
    fetchAugments("mayhem")
      .then(setAugments)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  useEffect(load, []);

  return (
    <div className="recipes-page">
      <div className="panel">
        <div className="panel-head">
          <strong>ARAM: Mayhem augments</strong>
          <button onClick={load} disabled={loading}>
            <Glyph name="refresh" size={15} /> {loading ? "Loading…" : "Load again"}
          </button>
        </div>
        <p className="muted small" style={{ margin: 0 }}>
          Every augment in Mayhem, from the game's own data. Give the ones you like your own S to D letter: in a Mayhem
          game, press Ctrl+Shift+O and open the Augments box to see them. The letters are yours alone, not stats.
        </p>
        {error && <p className="error">{error}</p>}
      </div>
      {augments ? (
        <AugmentTierEditor game="mayhem" augments={augments} />
      ) : (
        !error && <Loading>Loading the Mayhem augments…</Loading>
      )}
    </div>
  );
}
