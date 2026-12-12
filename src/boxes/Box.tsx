import { createContext, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import type { MouseEvent, ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Shows a hover card inside the box. */
type ShowTip = (content: ReactNode | null, e?: MouseEvent) => void;

const TipContext = createContext<ShowTip>(() => {});

/**
 * Props for anything that should show details on hover:
 * `<img {...tip(<p>Infinity Edge</p>)} />`.
 */
export function useTip() {
  const show = useContext(TipContext);
  return (content: ReactNode) => ({
    onMouseEnter: (e: MouseEvent) => show(content, e),
    onMouseMove: (e: MouseEvent) => show(content, e),
    onMouseLeave: () => show(null),
  });
}

/** The hover card, kept inside the box's window so it's never cut off. */
function Tooltip({ tip }: { tip: { content: ReactNode; x: number; y: number } | null }) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ left: 0, top: 0 });
  useLayoutEffect(() => {
    if (!tip || !ref.current) return;
    const { offsetWidth: w, offsetHeight: h } = ref.current;
    const W = window.innerWidth;
    const H = window.innerHeight;
    let left = tip.x + 12;
    let top = tip.y + 14;
    if (left + w > W - 4) left = Math.max(4, tip.x - w - 12);
    if (top + h > H - 4) top = Math.max(4, tip.y - h - 10);
    setPos({ left, top });
  }, [tip]);
  if (!tip) return null;
  return (
    <div ref={ref} className="box-tip" style={pos}>
      {tip.content}
    </div>
  );
}

function stopMoving() {
  invoke("set_overlay_move_mode", { enabled: false }).catch(() => {});
}

/**
 * A TFT box: its own small window that you drag by the title bar, resize from
 * the corner, and minimize to a small tab. The app saves where it is.
 */
export default function Box({
  title,
  actions,
  children,
}: {
  title: string;
  /** Extra buttons in the title bar. */
  actions?: ReactNode;
  children: ReactNode;
}) {
  const [minimized, setMinimized] = useState(false);
  const [moving, setMoving] = useState(false);
  const [tip, setTip] = useState<{ content: ReactNode; x: number; y: number } | null>(null);

  useEffect(() => {
    invoke<boolean>("get_box_minimized")
      .then(setMinimized)
      .catch(() => {});
    const unMin = listen<boolean>("box-minimized", (e) => setMinimized(e.payload));
    const unMove = listen<boolean>("overlay-move-mode", (e) => setMoving(e.payload));
    const unVis = listen<boolean>("overlay-visibility", () => setTip(null));
    return () => {
      unMin.then((f) => f());
      unMove.then((f) => f());
      unVis.then((f) => f());
    };
  }, []);

  function minimize(on: boolean) {
    setTip(null);
    setMinimized(on);
    invoke("set_box_minimized", { minimized: on }).catch(() => setMinimized(!on));
  }

  function drag(e: MouseEvent) {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    setTip(null);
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

  const showTip: ShowTip = (content, e) => setTip(content && e ? { content, x: e.clientX, y: e.clientY } : null);

  if (minimized) {
    return (
      <div className="box box-tab" onMouseDown={drag} title="Drag to move">
        <span className="box-title">{title}</span>
        <button className="box-btn" title="Open" onClick={() => minimize(false)}>
          ▢
        </button>
      </div>
    );
  }

  return (
    <TipContext.Provider value={showTip}>
      <div className={moving ? "box moving" : "box"}>
        <div className="box-head" onMouseDown={drag} title="Drag to move">
          <span className="box-title">{title}</span>
          <span className="box-actions">
            {actions}
            <button className="box-btn" title="Minimize" onClick={() => minimize(true)}>
              —
            </button>
          </span>
        </div>
        {moving && (
          <div className="move-bar">
            <span>Drag the title bar to move.</span>
            <span className="move-actions">
              <button onClick={() => invoke("reset_overlay_layout").catch(() => {})}>Reset</button>
              <button className="primary" onClick={stopMoving}>
                Done
              </button>
            </span>
          </div>
        )}
        <div className="box-body" onScroll={() => setTip(null)}>
          {children}
        </div>
        <div className="resize-grip" onMouseDown={resize} title="Drag to resize" />
        <Tooltip tip={tip} />
      </div>
    </TipContext.Provider>
  );
}
