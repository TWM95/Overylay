import { useEffect, useRef, useState } from "react";
import CompCard from "./CompCard";
import { copyText, decodeComp, encodeComp } from "./share";
import type { Comp } from "./types";

/** "Share" button: copies the comp's code, or shows it to copy by hand if the clipboard is blocked. */
export function ShareButton({ comp, label = "Share" }: { comp: Comp; label?: string }) {
  const [state, setState] = useState<"idle" | "copied" | "manual">("idle");
  const [code, setCode] = useState("");
  const timer = useRef<number | undefined>(undefined);

  useEffect(() => () => window.clearTimeout(timer.current), []);
  // A different comp was picked: start over.
  useEffect(() => setState("idle"), [comp.id]);

  async function share() {
    const text = await encodeComp(comp);
    setCode(text);
    if (await copyText(text)) {
      setState("copied");
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setState("idle"), 2500);
    } else {
      setState("manual");
    }
  }

  return (
    <>
      <button onClick={share} title="Copy a code a friend can paste into Overylay to get this comp">
        {state === "copied" ? "✓ Code copied" : label}
      </button>
      {state === "manual" && (
        <input
          readOnly
          autoFocus
          value={code}
          onFocus={(e) => e.currentTarget.select()}
          title="Copy this code (Ctrl+C) and send it to a friend"
          style={{ flex: 1, minWidth: 160 }}
        />
      )}
    </>
  );
}

/** Paste a friend's code to add their comp to My comps. */
export function ImportComp({
  onAdd,
  onCancel,
}: {
  onAdd: (comp: Comp, pin: boolean) => void;
  onCancel: () => void;
}) {
  const [text, setText] = useState("");
  const [comp, setComp] = useState<Comp | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let live = true;
    if (!text.trim()) {
      setComp(null);
      setError(null);
      return;
    }
    decodeComp(text)
      .then((c) => live && (setComp(c), setError(null)))
      .catch((e: Error) => live && (setComp(null), setError(e.message)));
    return () => {
      live = false;
    };
  }, [text]);

  return (
    <div className="comp-card">
      <div className="comp-head">
        <h3>Add a friend's comp</h3>
      </div>
      <p className="muted small">
        Paste the code your friend copied with <strong>Share</strong>. It starts with <strong>OVY1-</strong>. You can
        paste their whole message; the code is picked out of it.
      </p>
      <textarea
        autoFocus
        rows={3}
        value={text}
        onChange={(e) => setText(e.target.value)}
        placeholder="OVY1-…"
        style={{ width: "100%", resize: "vertical", background: "var(--panel-2)", border: "1px solid #2c3140", borderRadius: 6, padding: 8 }}
      />
      {error && <p className="error small">{error}</p>}
      {comp && (
        <div style={{ margin: "10px 0" }}>
          <CompCard comp={comp} compact />
        </div>
      )}
      <div className="row" style={{ marginTop: 10 }}>
        <button className="primary" disabled={!comp} onClick={() => comp && onAdd(comp, true)}>
          Add and pin to overlay
        </button>
        <button disabled={!comp} onClick={() => comp && onAdd(comp, false)}>
          Add to My comps
        </button>
        <button onClick={onCancel}>Cancel</button>
      </div>
    </div>
  );
}
