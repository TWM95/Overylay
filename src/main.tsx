import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainApp from "./MainApp";
import Overlay from "./Overlay";
import "./styles.css";

const isOverlay = getCurrentWindow().label === "overlay";
document.body.classList.toggle("overlay-body", isOverlay);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>{isOverlay ? <Overlay /> : <MainApp />}</React.StrictMode>,
);
