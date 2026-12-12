import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainApp from "./MainApp";
import Overlay from "./Overlay";
import CompsBox from "./boxes/CompsBox";
import ItemsBox from "./boxes/ItemsBox";
import "./styles.css";

// Each window loads the same page and shows its own part.
const label = getCurrentWindow().label;
const views: Record<string, () => React.ReactElement> = {
  overlay: () => <Overlay />,
  "tft-comps": () => <CompsBox />,
  "tft-items": () => <ItemsBox />,
};
const view = views[label];
document.body.classList.toggle("overlay-body", !!view);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{view ? view() : <MainApp />}</React.StrictMode>,
);
