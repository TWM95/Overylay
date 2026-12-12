import { useEffect, useMemo, useState } from "react";
import type { MouseEvent } from "react";
import { emitTo, listen } from "@tauri-apps/api/event";
import Box, { useTip } from "./Box";
import { ItemIcon, Pic, Stars } from "./Icons";
import { loadComps, loadPinnedId, saveComps, savePinnedId } from "../comps";
import { fetchMetaComps, metaToComp } from "../meta";
import {
  carouselPriority,
  itemKeys,
  loadUnlocks,
  plainName,
  saveUnlocks,
  starsOf,
  unitKey,
  unlockKey,
  useTftAssets,
} from "../tft";
import type { Comp, CompUnit, MetaComps, TftItemInfo, TftUnitInfo } from "../types";

function initialPinned(): Comp | null {
  const id = loadPinnedId();
  return loadComps().find((c) => c.id === id) ?? null;
}

type Assets = ReturnType<typeof useTftAssets>;

/** A unit picture with its star goal, items and an unlock marker. Hover for details. */
function UnitTile({
  unit,
  assets,
  locked,
  onToggleLock,
  showItems,
}: {
  unit: CompUnit;
  assets: Assets;
  locked: boolean;
  onToggleLock: () => void;
  showItems: boolean;
}) {
  const tip = useTip();
  const info: TftUnitInfo | undefined = assets.unit(unitKey(unit));
  const name = plainName(unit.name);
  const stars = starsOf(unit);
  const keys = showItems ? itemKeys(unit) : [];
  const itemNames = keys.map((k, i) => assets.item(k)?.name || unit.items[i] || k);

  const details = (
    <div className="tip-unit">
      <strong>{name}</strong>
      {stars && <span className="tip-line">Goal: {stars} stars</span>}
      {info && info.traits.length > 0 && <span className="tip-line muted">{info.traits.join(" · ")}</span>}
      {itemNames.length > 0 && <span className="tip-line">Items: {itemNames.join(", ")}</span>}
      {unit.carry && <span className="tip-line muted">Carry</span>}
      {locked && <span className="tip-line warn">🔒 Needs unlocking</span>}
      <span className="tip-hint">Right-click to {locked ? "clear" : "mark"} as needs unlocking</span>
    </div>
  );

  function onContext(e: MouseEvent) {
    e.preventDefault();
    onToggleLock();
  }

  return (
    <div className={unit.carry ? "unit-tile carry" : "unit-tile"}>
      <span className="unit-pic" {...tip(details)} onContextMenu={onContext}>
        <Pic src={info?.icon} name={name} size={44} />
        {locked && <span className="lock-badge">🔒</span>}
        <Stars n={showItems ? stars : null} />
      </span>
      {keys.length > 0 && (
        <span className="unit-items">
          {keys.map((k, i) => (
            <ItemIcon key={`${k}-${i}`} k={k} name={unit.items[i]} size={15} item={assets.item} />
          ))}
        </span>
      )}
    </div>
  );
}

/** Components to grab on carousels, most needed first. */
function Carousel({ comp, item }: { comp: Comp; item: (k: string) => TftItemInfo | undefined }) {
  const list = carouselPriority(comp.units, item).slice(0, 6);
  if (!list.length) return null;
  return (
    <div className="carousel">
      <span className="section-label" title="Components the comp's items need, most needed first">
        Carousel
      </span>
      <span className="carousel-items">
        {list.map((c, i) => (
          <span key={c.apiName} className="carousel-pick">
            {i > 0 && <span className="arrow">›</span>}
            <ItemIcon
              k={c.apiName}
              size={20}
              item={item}
              badge={c.count > 1 ? <span className="count">×{c.count}</span> : undefined}
            />
          </span>
        ))}
      </span>
    </div>
  );
}

/** The comp list you scroll through to pick one to pin. Guides only: no stats in game. */
function Browse({
  pinnedId,
  onPick,
  assets,
}: {
  pinnedId: string | null;
  onPick: (comp: Comp) => void;
  assets: Assets;
}) {
  const [meta, setMeta] = useState<MetaComps | null>(null);
  const [error, setError] = useState<string | null>(null);
  const mine = useMemo(() => loadComps().filter((c) => !c.id.startsWith("opgg-")), []);

  useEffect(() => {
    fetchMetaComps(false)
      .then(setMeta)
      .catch((e) => setError(String(e)));
  }, []);

  const metaComps = useMemo(() => meta?.comps.map((m) => metaToComp(m, meta.fetchedAt)) ?? [], [meta]);
  // Ask for every portrait in the list in one go.
  const keys = useMemo(
    () => [...mine, ...metaComps].flatMap((c) => c.units.slice(0, 5).map(unitKey)),
    [mine, metaComps],
  );
  const list = useTftAssets(keys, []);

  function row(c: Comp) {
    const shown = [...c.units].sort((a, b) => Number(!!b.carry) - Number(!!a.carry)).slice(0, 5);
    return (
      <li key={c.id}>
        <button className={c.id === pinnedId ? "browse-row pinned" : "browse-row"} onClick={() => onPick(c)}>
          <span className="browse-name">
            {c.id === pinnedId && "📌 "}
            {c.name}
            <span className={`badge ${c.difficulty.toLowerCase()}`}>{c.difficulty}</span>
          </span>
          <span className="browse-units">
            {shown.map((u, i) => (
              <Pic
                key={`${u.name}-${i}`}
                src={(list.unit(unitKey(u)) ?? assets.unit(unitKey(u)))?.icon}
                name={plainName(u.name)}
                size={26}
                className={u.carry ? "carry" : undefined}
              />
            ))}
          </span>
        </button>
      </li>
    );
  }

  return (
    <div className="browse">
      <p className="muted small">Pick a comp to pin it.</p>
      {mine.length > 0 && (
        <>
          <h4>My comps</h4>
          <ul>{mine.map(row)}</ul>
        </>
      )}
      <h4>Meta comps (OP.GG)</h4>
      {error && <p className="error small">{error}</p>}
      {!meta && !error && <p className="muted small">Loading…</p>}
      <ul>{metaComps.map(row)}</ul>
    </div>
  );
}

type Stage = "Early" | "Mid" | "Late";

/**
 * The TFT comps box: the comp you pinned as pictures (board by stage, star
 * goals, items, carousel picks), and a list to pick another comp from.
 */
export default function CompsBox() {
  const [comp, setComp] = useState<Comp | null>(initialPinned);
  const [browsing, setBrowsing] = useState(() => !initialPinned());
  const [stage, setStage] = useState<Stage>("Late");
  const [unlocks, setUnlocks] = useState(loadUnlocks);
  const [shown, setShown] = useState(0);

  useEffect(() => {
    const unComp = listen<Comp | null>("pinned-comp", (e) => {
      setComp(e.payload);
      if (e.payload) setBrowsing(false);
    });
    // Ask again for missing pictures each time the overlay is shown.
    const unVis = listen<boolean>("overlay-visibility", (e) => {
      if (e.payload) {
        setShown((n) => n + 1);
        setUnlocks(loadUnlocks());
      }
    });
    return () => {
      unComp.then((f) => f());
      unVis.then((f) => f());
    };
  }, []);

  useEffect(() => setStage("Late"), [comp?.id]);

  const stages = comp?.stages ?? [];
  const boardUnits: CompUnit[] = useMemo(() => {
    if (!comp) return [];
    if (stage === "Late") return comp.units;
    const s = stages.find((x) => x.label === stage);
    return s ? s.units.map((u) => ({ name: u.name, apiName: u.apiName, items: [] })) : comp.units;
  }, [comp, stage, stages]);

  const allUnits = useMemo(
    () => (comp ? [...comp.units, ...stages.flatMap((s) => s.units)].map(unitKey) : []),
    [comp, stages],
  );
  const allItems = useMemo(() => (comp ? comp.units.flatMap(itemKeys) : []), [comp]);
  const assets = useTftAssets(allUnits, allItems, shown);

  function pick(c: Comp) {
    // Same as "Pin to overlay" in the main window: save a copy in My comps and pin it.
    const comps = loadComps();
    const next = comps.some((x) => x.id === c.id) ? comps.map((x) => (x.id === c.id ? c : x)) : [...comps, c];
    saveComps(next);
    savePinnedId(c.id);
    setComp(c);
    setBrowsing(false);
    emitTo("main", "comps-changed").catch(() => {});
  }

  function toggleLock(name: string) {
    const next = new Set(loadUnlocks());
    const k = unlockKey(name);
    if (next.has(k)) next.delete(k);
    else next.add(k);
    saveUnlocks(next);
    setUnlocks(next);
  }

  const actions = (
    <button
      className={browsing ? "box-btn active" : "box-btn"}
      title={browsing ? "Back to the pinned comp" : "Pick another comp"}
      onClick={() => setBrowsing(!browsing)}
      disabled={browsing && !comp}
    >
      {browsing ? "‹" : "☰"}
    </button>
  );

  return (
    <Box title={comp && !browsing ? comp.name : "Comps"} actions={actions}>
      {browsing || !comp ? (
        <Browse pinnedId={comp?.id ?? null} onPick={pick} assets={assets} />
      ) : (
        <div className="pinned">
          {comp.plan && <p className="plan small">{comp.plan}</p>}
          {stages.length > 0 && (
            <div className="stage-tabs">
              {(["Early", "Mid", "Late"] as Stage[]).map((s) => {
                const st = stages.find((x) => x.label === s);
                if (s !== "Late" && !st) return null;
                return (
                  <button key={s} className={stage === s ? "active" : ""} onClick={() => setStage(s)}>
                    {s}
                    {st?.level ? ` · lv ${st.level}` : ""}
                  </button>
                );
              })}
            </div>
          )}
          <div className="board">
            {boardUnits.map((u, i) => (
              <UnitTile
                key={`${stage}-${u.name}-${i}`}
                unit={u}
                assets={assets}
                locked={unlocks.has(unlockKey(u.name))}
                onToggleLock={() => toggleLock(u.name)}
                showItems={stage === "Late"}
              />
            ))}
          </div>
          {comp.traits.length > 0 && stage === "Late" && (
            <div className="traits">
              {comp.traits.map((t) => (
                <span key={t} className="trait">
                  {t}
                </span>
              ))}
            </div>
          )}
          <Carousel comp={comp} item={assets.item} />
        </div>
      )}
    </Box>
  );
}
