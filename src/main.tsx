import React, { Suspense, lazy } from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import "./styles.css";

// Each window loads the same page and shows its own part. Each part is its own
// file, so an overlay window in game doesn't load the main window's code.
const label = getCurrentWindow().label;
const views: Record<string, React.LazyExoticComponent<() => React.ReactElement>> = {
  overlay: lazy(() => import("./Overlay")),
  "tft-comps": lazy(() => import("./boxes/CompsBox")),
  "tft-items": lazy(() => import("./boxes/ItemsBox")),
  "tft-augments": lazy(() => import("./boxes/TftAugmentsBox")),
  "mayhem-augments": lazy(() => import("./boxes/MayhemAugmentsBox")),
};
const isOverlay = label in views;
const View = views[label] ?? lazy(() => import("./MainApp"));
document.body.classList.toggle("overlay-body", isOverlay);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <Suspense fallback={null}>
      <View />
    </Suspense>
  </React.StrictMode>,
);
