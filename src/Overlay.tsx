import { useEffect, useState } from "react";
import type { MouseEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import BuildCard from "./BuildCard";
import CompCard from "./CompCard";
import RecipeCard from "./RecipeCard";
import { fetchRecipes, loadShowRecipes } from "./recipes";
import { loadComps, loadPinnedId } from "./comps";
import type { Comp, LeagueStatus, TftRecipes } from "./types";

/** The card is designed at this width. Wider or narrower windows scale it up or down. */
const BASE_WIDTH = 320;

function initialPinned(): Comp | null {
  const id = loadPinnedId();
  return loadComps().find((c) => c.id === id) ?? null;
}

function cardZoom() {
  return Math.min(3, Math.max(0.6, window.innerWidth / BASE_WIDTH));
}

function stopMoving() {
  invoke("set_overlay_move_mode", { enabled: false }).catch(() => {});
}

/**
 * Transparent, click-through window. Shows the comp you pinned (TFT), or your
 * item build once a League game has started. Ctrl+Shift+O shows whichever fits.
 * In move mode (Ctrl+Shift+M) it takes the mouse so you can drag and resize it.
 */
export default function Overlay() {
  const [comp, setComp] = useState<Comp | null>(initialPinned);
  const [moving, setMoving] = useState(false);
  const [zoom, setZoom] = useState(cardZoom);
  const [showRecipes, setShowRecipes] = useState(loadShowRecipes);
  const [recipes, setRecipes] = useState<TftRecipes | null>(null);
  const [status, setStatus] = useState<LeagueStatus | null>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    invoke<LeagueStatus>("get_league_status")
      .then(setStatus)
      .catch(() => {});
    const unStatus = listen<LeagueStatus>("league-status", (e) => setStatus(e.payload));
    const unVis = listen<boolean>("overlay-visibility", (e) => setVisible(e.payload));
    const unComp = listen<Comp | null>("pinned-comp", (e) => setComp(e.payload));
    const unMove = listen<boolean>("overlay-move-mode", (e) => setMoving(e.payload));
    const onResize = () => setZoom(cardZoom());
    window.addEventListener("resize", onResize);
    return () => {
      unStatus.then((f) => f());
      unVis.then((f) => f());
      unComp.then((f) => f());
      unMove.then((f) => f());
      window.removeEventListener("resize", onResize);
    };
  }, []);

  // The item recipe card, when it's switched on in the main window's TFT items tab.
  useEffect(() => {
    if (!showRecipes) return;
    const load = () =>
      fetchRecipes()
        .then(setRecipes)
        .catch(() => {});
    load();
    const unUpdated = listen("tft-recipes-updated", load);
    return () => {
      unUpdated.then((f) => f());
    };
  }, [showRecipes]);

  useEffect(() => {
    const un = listen<boolean>("overlay-recipes", (e) => setShowRecipes(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  // Enter or Escape finishes moving.
  useEffect(() => {
    if (!moving) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" || e.key === "Enter") stopMoving();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [moving]);

  function drag(e: MouseEvent) {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    getCurrentWindow()
      .startDragging()
      .catch(() => {});
  }

  function resize(e: MouseEvent) {
    if (e.button !== 0) return;
    e.stopPropagation();
    getCurrentWindow()
      .startResizeDragging("SouthEast")
      .catch(() => {});
  }

  return (
    <div className={moving ? "overlay moving" : "overlay"} onMouseDown={moving ? drag : undefined}>
      {moving && (
        <div className="move-bar">
          <span>Drag to move. Drag the corner to resize.</span>
          <span className="move-actions">
            <button onClick={() => invoke("reset_overlay_layout").catch(() => {})}>Reset</button>
            <button className="primary" onClick={stopMoving}>
              Done
            </button>
          </span>
        </div>
      )}
      <div className="overlay-content" style={{ zoom }}>
        {status?.overlay === "build" ? (
          <BuildCard visible={visible || moving} />
        ) : (
          <>
            {comp ? (
              <CompCard comp={comp} compact />
            ) : (
              !showRecipes && <p className="muted">No comp pinned. Pin one in the main window.</p>
            )}
            {showRecipes && recipes && <RecipeCard data={recipes} compact />}
          </>
        )}
        <p className="overlay-hint">Ctrl+Shift+O to hide · Ctrl+Shift+M to move</p>
      </div>
      {moving && <div className="resize-grip" onMouseDown={resize} title="Drag to resize" />}
    </div>
  );
}
