import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import CompCard from "./CompCard";
import { loadComps, loadPinnedId } from "./comps";
import type { Comp } from "./types";

function initialPinned(): Comp | null {
  const id = loadPinnedId();
  return loadComps().find((c) => c.id === id) ?? null;
}

/** Transparent, click-through window. Shows only the comp you pinned. */
export default function Overlay() {
  const [comp, setComp] = useState<Comp | null>(initialPinned);

  useEffect(() => {
    const un = listen<Comp | null>("pinned-comp", (e) => setComp(e.payload));
    return () => {
      un.then((f) => f());
    };
  }, []);

  return (
    <div className="overlay">
      {comp ? <CompCard comp={comp} compact /> : <p className="muted">No comp pinned. Pin one in the main window.</p>}
      <p className="overlay-hint">Ctrl+Shift+O to hide</p>
    </div>
  );
}
