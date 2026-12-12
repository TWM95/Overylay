import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { dragWindow, getMoveMode, resetOverlayLayout, resizeWindow, stopMoving, useAppEvent } from "./appEvents";
import BuildCard from "./BuildCard";

/** The card is designed at this width. Wider or narrower windows scale it up or down. */
const BASE_WIDTH = 320;

function cardZoom() {
  return Math.min(3, Math.max(0.6, window.innerWidth / BASE_WIDTH));
}

/**
 * Transparent, click-through window with your item build once a League game
 * has started (Ctrl+Shift+O). In move mode (Ctrl+Shift+M) it takes the mouse so
 * you can drag and resize it. TFT has its own boxes (see boxes/).
 */
export default function Overlay() {
  const [moving, setMoving] = useState(false);
  const [zoom, setZoom] = useState(cardZoom);
  const [visible, setVisible] = useState(false);

  // The TFT boxes share this event, so check that it's this window that's showing.
  useAppEvent<boolean>("overlay-visibility", () => {
    getCurrentWindow()
      .isVisible()
      .then(setVisible)
      .catch(() => {});
  });
  useAppEvent<boolean>("overlay-move-mode", setMoving);

  // The window is created when it's first shown, so check how it starts.
  useEffect(() => {
    getCurrentWindow()
      .isVisible()
      .then(setVisible)
      .catch(() => {});
    getMoveMode().then(setMoving);
  }, []);

  useEffect(() => {
    const onResize = () => setZoom(cardZoom());
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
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

  return (
    <div className={moving ? "overlay moving" : "overlay"} onMouseDown={moving ? dragWindow : undefined}>
      {moving && (
        <div className="move-bar">
          <span>Drag to move. Drag the corner to resize.</span>
          <span className="move-actions">
            <button onClick={resetOverlayLayout}>Reset</button>
            <button className="primary" onClick={stopMoving}>
              Done
            </button>
          </span>
        </div>
      )}
      <div className="overlay-content" style={{ zoom }}>
        <BuildCard visible={visible || moving} />
        <p className="overlay-hint">Ctrl+Shift+O to hide · Ctrl+Shift+M to move</p>
      </div>
      {moving && <div className="resize-grip" onMouseDown={resizeWindow} title="Drag to resize" />}
    </div>
  );
}
