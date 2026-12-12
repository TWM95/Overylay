import type { MouseEvent, ReactNode } from "react";
import { useTip } from "./Box";
import { initials } from "../tft";
import type { TftItemInfo } from "../types";

/** A picture, or short letters when there's no picture. */
export function Pic({ src, name, size, className }: { src?: string; name: string; size: number; className?: string }) {
  const cls = `pic ${className ?? ""}`;
  return src ? (
    <img className={cls} src={src} width={size} height={size} alt={name} draggable={false} />
  ) : (
    <span className={`${cls} pic-abbr`} style={{ width: size, height: size, fontSize: Math.max(8, size / 3) }}>
      {initials(name)}
    </span>
  );
}

/** Hover card for an item: name, recipe, and what it does. */
export function ItemTip({ info, name, item }: { info?: TftItemInfo; name: string; item: (k: string) => TftItemInfo | undefined }) {
  const parts = info?.components.map((c) => item(c)).filter((c): c is TftItemInfo => !!c) ?? [];
  return (
    <div className="tip-item">
      <strong>{info?.name || name}</strong>
      {parts.length === 2 && (
        <div className="tip-recipe">
          <Pic src={parts[0].icon} name={parts[0].name} size={16} /> {parts[0].name} +{" "}
          <Pic src={parts[1].icon} name={parts[1].name} size={16} /> {parts[1].name}
        </div>
      )}
      {info?.desc && <p className="tip-desc">{info.desc}</p>}
    </div>
  );
}

/** An item picture with its details on hover. */
export function ItemIcon({
  k,
  name,
  size,
  item,
  badge,
}: {
  /** Id or name to look up. */
  k: string;
  name?: string;
  size: number;
  item: (k: string) => TftItemInfo | undefined;
  badge?: ReactNode;
}) {
  const tip = useTip();
  const info = item(k);
  const label = info?.name || name || k;
  return (
    <span className="item-icon" {...tip(<ItemTip info={info} name={label} item={item} />)}>
      <Pic src={info?.icon} name={label} size={size} />
      {badge}
    </span>
  );
}

export function Stars({ n }: { n: number | null | undefined }) {
  if (!n || n < 2) return null;
  return <span className={`star-goal s${n}`}>{"★".repeat(n)}</span>;
}

export function stopContext(e: MouseEvent) {
  e.preventDefault();
}
