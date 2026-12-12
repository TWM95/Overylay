import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Box, { useTip } from "./Box";
import { ItemTip, Pic } from "./Icons";
import { pairKey } from "../recipes";
import type { TftItemInfo, TftItemReference } from "../types";

function Cell({ info, size, item }: { info: TftItemInfo; size: number; item: (k: string) => TftItemInfo | undefined }) {
  const tip = useTip();
  return (
    <span className="item-icon" {...tip(<ItemTip info={info} name={info.name} item={item} />)}>
      <Pic src={info.icon} name={info.name} size={size} />
    </span>
  );
}

/**
 * The TFT items box: a component × component grid of what each pair makes.
 * Hover any item for its recipe and what it does. It starts minimized.
 */
export default function ItemsBox() {
  const [data, setData] = useState<TftItemReference | null>(null);
  const [error, setError] = useState<string | null>(null);

  function load() {
    invoke<TftItemReference>("get_tft_item_reference")
      .then((d) => {
        setData(d);
        setError(null);
      })
      .catch((e) => setError(String(e)));
  }

  useEffect(() => {
    load();
    // Try again for pictures (or the list) each time the overlay is shown.
    const un = listen<boolean>("overlay-visibility", (e) => {
      if (e.payload) load();
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  const byId = useMemo(() => {
    const m = new Map<string, TftItemInfo>();
    data?.components.forEach((c) => m.set(c.apiName, c));
    data?.recipes.forEach((r) => m.set(r.item.apiName, r.item));
    return m;
  }, [data]);
  const byPair = useMemo(() => new Map(data?.recipes.map((r) => [pairKey(r.from[0], r.from[1]), r.item]) ?? []), [data]);
  const item = (k: string) => byId.get(k);

  const size = 22;
  const cols = (data?.components.length ?? 0) + 1;

  return (
    <Box title="Items">
      {error && !data && <p className="error small">{error}</p>}
      {!data && !error && <p className="muted small">Loading…</p>}
      {data && (
        <>
          <div className="recipe-grid" style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, ${size + 4}px))` }}>
            <span />
            {data.components.map((c) => (
              <span key={`top-${c.apiName}`} className="recipe-head">
                <Cell info={c} size={size} item={item} />
              </span>
            ))}
            {data.components.map((row) => [
              <span key={`left-${row.apiName}`} className="recipe-head">
                <Cell info={row} size={size} item={item} />
              </span>,
              ...data.components.map((col) => {
                const it = byPair.get(pairKey(row.apiName, col.apiName));
                return (
                  <span key={`${row.apiName}-${col.apiName}`} className="recipe-cell">
                    {it && <Cell info={it} size={size} item={item} />}
                  </span>
                );
              }),
            ])}
          </div>
          <p className="muted small box-foot">Hover an item for its recipe and what it does.</p>
        </>
      )}
    </Box>
  );
}
