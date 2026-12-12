import { useEffect, useState } from "react";
import { fetchMetaComps, metaCompId, metaToComp, percent, rollPlan } from "./meta";
import { ShareButton } from "./ShareComp";
import type { Comp, MetaComp, MetaComps as MetaData } from "./types";
import { Glyph, Loading } from "./ui";

const TRAIT_STYLE = ["", "bronze", "silver", "gold", "gold", "prismatic"];

function whenText(iso: string | null, secs: number): string {
  const d = iso ? new Date(iso) : secs ? new Date(secs * 1000) : null;
  if (!d || Number.isNaN(d.getTime())) return "";
  return d.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

function MetaCompCard({
  meta,
  pinned,
  saved,
  fetchedAt,
  onPin,
  onSave,
}: {
  meta: MetaComp;
  pinned: boolean;
  saved: boolean;
  fetchedAt: number;
  onPin: () => void;
  onSave: () => void;
}) {
  return (
    <div className="comp-card meta-card">
      <div className="comp-head">
        <h3>
          {meta.tier && <span className={`tier tier-${meta.tier.toLowerCase()}`}>{meta.tier}</span>}
          {meta.name}
        </h3>
        {meta.difficulty && <span className={`badge ${meta.difficulty.toLowerCase()}`}>{meta.difficulty}</span>}
      </div>
      <div className="meta-stats">
        <span title="Average finishing place (1 is best)">
          Avg place <strong>{meta.avgPlacement?.toFixed(2) ?? "–"}</strong>
        </span>
        <span title="How often this comp finishes in the top 4">
          Top 4 <strong>{percent(meta.top4Rate)}</strong>
        </span>
        <span title="Share of all boards that ended as this comp">
          Played <strong>{percent(meta.pickRate)}</strong>
        </span>
      </div>
      <p className="plan">{rollPlan(meta)}</p>
      {meta.traits.length > 0 && (
        <div className="traits">
          {meta.traits.map((t) => (
            <span key={t.name} className={`trait ${TRAIT_STYLE[t.style] ?? ""}`}>
              {t.name} {t.count}
            </span>
          ))}
        </div>
      )}
      <ul className="units">
        {meta.units.map((u, i) => (
          <li key={`${u.name}-${i}`}>
            <span className="unit">
              {u.name}
              {u.stars === 3 && <span className="stars"> ★★★</span>}
              {u.carry && <span className="carry-tag">carry</span>}
            </span>
            {u.items.length > 0 && <span className="items">{u.items.join(" · ")}</span>}
          </li>
        ))}
      </ul>
      {meta.stages.length > 0 && (
        <details className="stages">
          <summary>Earlier boards</summary>
          {meta.stages.map((s) => (
            <p key={s.label} className="small">
              <strong>
                {s.label}
                {s.level ? ` (level ${s.level})` : ""}:
              </strong>{" "}
              {s.units.join(", ")}
            </p>
          ))}
        </details>
      )}
      <div className="row">
        <button className="primary" onClick={onPin} disabled={pinned}>
          {pinned ? "📌 Pinned" : "Pin to overlay"}
        </button>
        <button onClick={onSave} disabled={saved}>
          {saved ? "In My comps" : "Copy to My comps"}
        </button>
        <ShareButton comp={metaToComp(meta, fetchedAt)} />
      </div>
    </div>
  );
}

/** Main window tab: today's top TFT comps from OP.GG, to read and copy or pin. */
export default function MetaComps({
  savedIds,
  pinnedId,
  onSave,
  onPin,
}: {
  savedIds: Set<string>;
  pinnedId: string | null;
  onSave: (comp: Comp) => void;
  onPin: (comp: Comp) => void;
}) {
  const [data, setData] = useState<MetaData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [tier, setTier] = useState("All");

  function load(refresh: boolean) {
    setLoading(true);
    setError(null);
    fetchMetaComps(refresh)
      .then(setData)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  useEffect(() => load(false), []);

  const tiers = data ? Array.from(new Set(data.comps.map((c) => c.tier).filter(Boolean))) : [];
  const shown = data?.comps.filter((c) => tier === "All" || c.tier === tier) ?? [];
  const updated = data ? whenText(data.statsUpdated, data.fetchedAt) : "";

  return (
    <div className="meta-page">
      <div className="panel">
        <div className="panel-head">
          <strong>
            {data?.setNumber ? `Set ${data.setNumber}` : "Current set"}
            {data?.patch ? ` · patch ${data.patch}` : ""}
          </strong>
          <div className="row">
            {tiers.length > 1 &&
              ["All", ...tiers].map((t) => (
                <button key={t} className={t === tier ? "active-filter" : ""} onClick={() => setTier(t)}>
                  {t}
                </button>
              ))}
            <button onClick={() => load(true)} disabled={loading}>
              <Glyph name="refresh" size={15} /> {loading ? "Loading…" : "Check for new data"}
            </button>
          </div>
        </div>
        <p className="muted small" style={{ margin: 0 }}>
          The current top comps from OP.GG, best tier first. Avg place and Top 4 come from
          {data?.games ? ` ${data.games.toLocaleString()} games` : " recent games"}
          {updated ? `, updated ${updated}` : ""}. <strong>Pin to overlay</strong> copies a comp into My comps and pins
          it, so you can see it in game with Ctrl+Shift+O. The overlay shows only the guide, not the stats.
        </p>
        {error && <p className="error">{error}</p>}
      </div>
      {data
        ? shown.map((c) => {
            const id = metaCompId(c);
            return (
              <MetaCompCard
                key={c.id}
                meta={c}
                pinned={pinnedId === id}
                saved={savedIds.has(id)}
                fetchedAt={data.fetchedAt}
                onPin={() => onPin(metaToComp(c, data.fetchedAt))}
                onSave={() => onSave(metaToComp(c, data.fetchedAt))}
              />
            );
          })
        : !error && <Loading>Loading the meta comps from OP.GG…</Loading>}
    </div>
  );
}
