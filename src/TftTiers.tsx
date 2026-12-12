import { useEffect, useMemo, useState } from "react";
import AugmentTierEditor from "./AugmentTierEditor";
import { ItemIcon } from "./RecipeCard";
import { fetchTiers } from "./recipes";
import type { TftItem, TftItemTier, TftRecipes, TftTiers as Tiers } from "./types";
import { Glyph, Loading } from "./ui";

const CATEGORIES: { key: string; label: string }[] = [
  { key: "core", label: "Craftable" },
  { key: "artifact", label: "Artifacts" },
  { key: "emblem", label: "Emblems" },
  { key: "support", label: "Support" },
];
const TIERS: TftItemTier["tier"][] = ["S", "A", "B", "C"];

/** "Hand Of Justice" and "Hand of Justice" are the same item. */
function nameKey(name: string): string {
  return name.toLowerCase().replace(/[^a-z0-9]/g, "");
}

function checkedText(secs: number): string {
  if (!secs) return "";
  return new Date(secs * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

/** Item tier list and augment list. Icons are borrowed from the recipe data when the names match. */
export default function TftTiers({ view, recipes }: { view: "items" | "augments"; recipes: TftRecipes | null }) {
  const [data, setData] = useState<Tiers | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [category, setCategory] = useState("core");

  function load(refresh: boolean) {
    setLoading(true);
    setError(null);
    fetchTiers(refresh)
      .then(setData)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  useEffect(() => load(false), []);

  const icons = useMemo(() => {
    const map = new Map<string, TftItem>();
    for (const c of recipes?.components ?? []) map.set(nameKey(c.name), c);
    for (const r of recipes?.recipes ?? []) map.set(nameKey(r.item.name), r.item);
    return map;
  }, [recipes]);

  const items = (data?.items ?? []).filter((i) => i.category === category);
  const categories = CATEGORIES.filter((c) => data?.items.some((i) => i.category === c.key));

  return (
    <>
      <div className="panel">
        <div className="panel-head">
          <strong>{view === "items" ? "TFT item tier list" : "TFT augments"}</strong>
          <button onClick={() => load(true)} disabled={loading}>
            <Glyph name="refresh" size={15} /> {loading ? "Loading…" : "Check for new data"}
          </button>
        </div>
        <p className="muted small" style={{ margin: 0 }}>
          {view === "items"
            ? "From OP.GG's ranked games. Items are ranked by the average placement of the champions holding them: S is the best 15% of each kind, then A, B and C. Staples that go on almost every carry can land lower because they're in so many games."
            : "Every augment in the current set, from OP.GG. Give the ones you like your own S to D letter: they show in the Augments box in game (Ctrl+Shift+O). The letters are yours alone, not stats."}
          {data?.patch ? ` Patch ${data.patch}.` : ""}
          {data?.checkedAt ? ` Last checked ${checkedText(data.checkedAt)}.` : ""}
        </p>
        {data?.stale && <p className="error small">Couldn't reach OP.GG, so this is the last saved copy.</p>}
        {error && <p className="error">{error}</p>}
      </div>

      {!data ? (
        !error && <Loading>Loading from OP.GG… the first time takes about 10 seconds.</Loading>
      ) : view === "items" ? (
        <div className="recipe-card tier-card">
          <nav className="tabs sub-tabs">
            {categories.map((c) => (
              <button key={c.key} className={category === c.key ? "active" : ""} onClick={() => setCategory(c.key)}>
                {c.label}
              </button>
            ))}
          </nav>
          {TIERS.map((tier) => {
            const row = items.filter((i) => i.tier === tier);
            if (!row.length) return null;
            return (
              <div key={tier} className="tier-row">
                <span className={`tier-badge tier-${tier}`}>{tier}</span>
                <div className="tier-items">
                  {row.map((i) => {
                    const known = icons.get(nameKey(i.name));
                    const item: TftItem = known ?? { apiName: i.apiName, name: i.name, iconPath: "", icon: "" };
                    const tip = [
                      i.name,
                      i.components.length === 2 ? `${i.components[0]} + ${i.components[1]}` : "",
                      `Average place ${i.avgPlacement.toFixed(2)} · top 4 ${Math.round(i.top4Rate * 100)}%`,
                    ]
                      .filter(Boolean)
                      .join("\n");
                    return (
                      <span key={i.apiName} className="tier-item" title={tip}>
                        <ItemIcon item={item} size={36} />
                        <span className="tier-name">{i.name}</span>
                        <span className="muted tier-stat">{i.avgPlacement.toFixed(2)}</span>
                      </span>
                    );
                  })}
                </div>
              </div>
            );
          })}
          <p className="muted small" style={{ margin: "8px 0 0" }}>
            The number under each item is its average placement (lower is better). Hover an item for more.
          </p>
        </div>
      ) : data.augments.length === 0 ? (
        <p className="muted">OP.GG didn't send the augment list this time.</p>
      ) : (
        <AugmentTierEditor
          game="tft"
          augments={data.augments.map((a) => ({ id: a.apiName, name: a.name, rarity: a.rarity, desc: a.desc }))}
        />
      )}
    </>
  );
}
