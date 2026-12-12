import { plainName, starsOf } from "./tft";
import type { Comp } from "./types";

export default function CompCard({ comp, compact = false }: { comp: Comp; compact?: boolean }) {
  return (
    <div className={compact ? "comp-card compact" : "comp-card"}>
      <div className="comp-head">
        <h3>{comp.name}</h3>
        <span className={`badge ${comp.difficulty.toLowerCase()}`}>{comp.difficulty}</span>
      </div>
      <p className="plan">{comp.plan}</p>
      {comp.traits.length > 0 && (
        <div className="traits">
          {comp.traits.map((t) => (
            <span key={t} className="trait">
              {t}
            </span>
          ))}
        </div>
      )}
      <ul className="units">
        {comp.units.map((u, i) => (
          <li key={`${u.name}-${i}`}>
            <span className="unit">
              {plainName(u.name)}
              {(starsOf(u) ?? 0) >= 2 && <span className="stars"> {"★".repeat(starsOf(u) ?? 0)}</span>}
            </span>
            {u.items.length > 0 && <span className="items">{u.items.join(" · ")}</span>}
          </li>
        ))}
      </ul>
      {!compact && comp.notes && <p className="notes">{comp.notes}</p>}
    </div>
  );
}
