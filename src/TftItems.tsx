import { useEffect, useState } from "react";
import RecipeCard from "./RecipeCard";
import TftTiers from "./TftTiers";
import { fetchRecipes } from "./recipes";
import type { TftRecipes } from "./types";
import { Glyph, Loading } from "./ui";

function checkedText(secs: number): string {
  if (!secs) return "";
  return new Date(secs * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

type View = "recipes" | "items" | "augments";

/**
 * Main window tab: the current set's item recipes, the item tier list, and the augment list.
 */
export default function TftItems() {
  const [view, setView] = useState<View>("recipes");
  const [data, setData] = useState<TftRecipes | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);

  function load(refresh: boolean) {
    setLoading(true);
    setError(null);
    fetchRecipes(refresh)
      .then(setData)
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  useEffect(() => load(false), []);

  return (
    <div className="recipes-page">
      <nav className="tabs sub-tabs">
        <button className={view === "recipes" ? "active" : ""} onClick={() => setView("recipes")}>
          Recipes
        </button>
        <button className={view === "items" ? "active" : ""} onClick={() => setView("items")}>
          Item tiers
        </button>
        <button className={view === "augments" ? "active" : ""} onClick={() => setView("augments")}>
          Augments
        </button>
      </nav>
      {view === "recipes" ? recipesView() : <TftTiers key={view} view={view} recipes={data} />}
    </div>
  );

  function recipesView() {
    return (
      <>
        <div className="panel">
          <div className="panel-head">
            <strong>TFT item recipes</strong>
            <button onClick={() => load(true)} disabled={loading}>
              <Glyph name="refresh" size={15} /> {loading ? "Loading…" : "Check for new data"}
            </button>
          </div>
          <p className="muted small" style={{ margin: 0 }}>
            In game, the <strong>Items</strong> box (Ctrl+Shift+O) has the same grid with pictures. Hover an item there
            for its recipe and what it does.
          </p>
          <p className="muted small" style={{ margin: 0 }}>
            From Community Dragon, which publishes Riot's own TFT data after every patch, so this follows new sets by
            itself.
            {data?.checkedAt ? ` Last checked ${checkedText(data.checkedAt)}.` : ""}
          </p>
          {data?.stale && (
            <p className="error small">Couldn't reach Community Dragon, so this is the last saved copy.</p>
          )}
          {error && <p className="error">{error}</p>}
        </div>
        {data ? <RecipeCard data={data} /> : !error && <Loading>Loading the item recipes…</Loading>}
      </>
    );
  }
}
