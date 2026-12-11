import { useEffect, useState } from "react";
import { emitTo } from "@tauri-apps/api/event";
import RecipeCard from "./RecipeCard";
import TftTiers from "./TftTiers";
import { fetchRecipes, loadShowRecipes, saveShowRecipes } from "./recipes";
import type { TftRecipes } from "./types";

function checkedText(secs: number): string {
  if (!secs) return "";
  return new Date(secs * 1000).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
}

type View = "recipes" | "items" | "augments";

/**
 * Main window tab: the current set's item recipes (and the switch that puts them
 * on the overlay), the item tier list, and the augment list.
 */
export default function TftItems() {
  const [view, setView] = useState<View>("recipes");
  const [data, setData] = useState<TftRecipes | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [onOverlay, setOnOverlay] = useState(loadShowRecipes);

  function load(refresh: boolean) {
    setLoading(true);
    setError(null);
    fetchRecipes(refresh)
      .then((d) => {
        setData(d);
        // Let the overlay pick up the new copy too.
        emitTo("overlay", "tft-recipes-updated").catch(() => {});
      })
      .catch((e) => setError(String(e)))
      .finally(() => setLoading(false));
  }

  useEffect(() => load(false), []);

  function toggleOverlay(show: boolean) {
    setOnOverlay(show);
    saveShowRecipes(show);
    emitTo("overlay", "overlay-recipes", show).catch(() => {});
  }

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
              {loading ? "Loading…" : "Check for new data"}
            </button>
          </div>
          <label className="toggle">
            <input type="checkbox" checked={onOverlay} onChange={(e) => toggleOverlay(e.target.checked)} />
            Show the recipe grid on the overlay (Ctrl+Shift+O)
          </label>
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
        {data ? <RecipeCard data={data} /> : !error && <p className="muted">Loading the item recipes…</p>}
      </>
    );
  }
}
