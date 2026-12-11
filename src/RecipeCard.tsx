import { useMemo } from "react";
import { pairKey } from "./recipes";
import type { TftItem, TftRecipes } from "./types";

export function ItemIcon({ item, size }: { item: TftItem; size: number }) {
  if (item.icon) {
    return <img className="icon" src={item.icon} width={size} height={size} alt={item.name} title={item.name} />;
  }
  // No icon: show a short name so the grid still reads.
  const short = item.name
    .split(/[\s'-]+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 3);
  return (
    <span className="icon recipe-abbr" style={{ width: size, height: size }} title={item.name}>
      {short}
    </span>
  );
}

/**
 * Component × component grid: find one component on the left, the other along the
 * top, and the square where they meet is the finished item. The full version also
 * lists every recipe by name.
 */
export default function RecipeCard({ data, compact = false }: { data: TftRecipes; compact?: boolean }) {
  const byPair = useMemo(() => new Map(data.recipes.map((r) => [pairKey(r.from[0], r.from[1]), r.item])), [data]);
  const names = useMemo(() => new Map(data.components.map((c) => [c.apiName, c.name])), [data]);
  const size = compact ? 22 : 36;
  const cols = data.components.length + 1;

  return (
    <div className={compact ? "recipe-card compact" : "recipe-card"}>
      <div className="comp-head">
        <h3>Item recipes</h3>
        <span className="muted small">
          Set {data.setNumber}
          {data.setName && !/^Set\s*\d+$/i.test(data.setName) ? ` · ${data.setName}` : ""}
        </span>
      </div>
      <div className="recipe-grid" style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, ${size + 4}px))` }}>
        <span />
        {data.components.map((c) => (
          <span key={`top-${c.apiName}`} className="recipe-head">
            <ItemIcon item={c} size={size} />
          </span>
        ))}
        {data.components.map((row) => [
          <span key={`left-${row.apiName}`} className="recipe-head">
            <ItemIcon item={row} size={size} />
          </span>,
          ...data.components.map((col) => {
            const item = byPair.get(pairKey(row.apiName, col.apiName));
            return (
              <span key={`${row.apiName}-${col.apiName}`} className="recipe-cell">
                {item && <ItemIcon item={item} size={size} />}
              </span>
            );
          }),
        ])}
      </div>
      {!compact && (
        <ul className="recipe-list">
          {data.recipes.map((r) => (
            <li key={r.item.apiName}>
              <span className="muted">
                {names.get(r.from[0]) ?? r.from[0]} + {names.get(r.from[1]) ?? r.from[1]}
              </span>
              <span className="item">
                <ItemIcon item={r.item} size={20} />
                {r.item.name}
              </span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
