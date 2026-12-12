import { useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  loadAutoImportItems,
  loadAutoImportRunes,
  loadOnline,
  saveAutoImportItems,
  saveAutoImportRunes,
  saveOnline,
} from "./settings";
import type { ChampRunes, ImportResult, ItemBuild, ItemSet, ItemSetResult, LeagueStatus, RunePage } from "./types";
import { EmptyState, Loading } from "./ui";

const POSITIONS: Record<string, string> = {
  top: "Top",
  jungle: "Jungle",
  middle: "Mid",
  bottom: "Bot",
  utility: "Support",
  TOP: "Top",
  JUNGLE: "Jungle",
  MIDDLE: "Mid",
  BOTTOM: "Bot",
  UTILITY: "Support",
  NONE: "Any role",
};

/** Gets picture links for the given client image paths. */
function useClientImages(paths: string[]): Record<string, string> {
  const [images, setImages] = useState<Record<string, string>>({});
  const key = paths.filter(Boolean).sort().join("|");
  useEffect(() => {
    const wanted = key ? key.split("|") : [];
    if (wanted.length === 0) return;
    let cancelled = false;
    invoke<Record<string, string>>("get_client_images", { paths: wanted })
      .then((found) => {
        if (!cancelled) setImages((prev) => ({ ...prev, ...found }));
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [key]);
  return images;
}

function Icon({ src, alt, size = 32 }: { src?: string; alt: string; size?: number }) {
  return src ? (
    <img className="icon" src={src} alt={alt} title={alt} width={size} height={size} />
  ) : (
    <span className="icon icon-missing" style={{ width: size, height: size }} title={alt} />
  );
}

function pct(n: number | null | undefined): string {
  return n == null ? "" : `${(n * 100).toFixed(1)}%`;
}

export default function ChampSelect({ status }: { status: LeagueStatus | null }) {
  const pick = status?.champSelect ?? null;
  const gameMode = status?.gameMode ?? "";
  const mapId = status?.mapId ?? 11;
  const championId = pick?.locked ? pick.championId : 0;
  const position = pick?.position ?? "";

  const [online, setOnline] = useState(loadOnline);
  const [runes, setRunes] = useState<ChampRunes | null>(null);
  const [runesError, setRunesError] = useState<string | null>(null);
  const [pageIndex, setPageIndex] = useState(0);
  const [items, setItems] = useState<ItemBuild | null>(null);
  const [itemsError, setItemsError] = useState<string | null>(null);
  const [itemsLoading, setItemsLoading] = useState(false);
  const [importing, setImporting] = useState(false);
  const [importMsg, setImportMsg] = useState<string | null>(null);
  const [confirmReplace, setConfirmReplace] = useState<string | null>(null);
  const [autoItems, setAutoItems] = useState(loadAutoImportItems);
  const [importingItems, setImportingItems] = useState(false);
  const [itemsMsg, setItemsMsg] = useState<string | null>(null);
  /** The build that was last auto-imported, so it only happens once per lock-in. */
  const autoImported = useRef<string | null>(null);
  const [autoRunes, setAutoRunes] = useState(loadAutoImportRunes);
  /** The rune page that was last auto-imported, so it only happens once per lock-in. */
  const autoImportedRunes = useRef<string | null>(null);

  // Riot's recommended runes for the locked champion.
  useEffect(() => {
    setRunes(null);
    setRunesError(null);
    setPageIndex(0);
    setImportMsg(null);
    setConfirmReplace(null);
    if (!championId) return;
    let cancelled = false;
    invoke<ChampRunes>("get_champ_runes", { championId, position, mapId })
      .then((r) => !cancelled && setRunes(r))
      .catch((e) => !cancelled && setRunesError(String(e)));
    return () => {
      cancelled = true;
    };
  }, [championId, position, mapId]);

  // OP.GG items, only when online builds are on.
  useEffect(() => {
    setItems(null);
    setItemsError(null);
    setItemsMsg(null);
    if (!championId || !online) return;
    let cancelled = false;
    setItemsLoading(true);
    invoke<ItemBuild>("get_item_build", { championId, position, gameMode })
      .then((b) => !cancelled && setItems(b))
      .catch((e) => !cancelled && setItemsError(String(e)))
      .finally(() => !cancelled && setItemsLoading(false));
    return () => {
      cancelled = true;
    };
  }, [championId, position, gameMode, online]);

  const page: RunePage | null = runes?.pages[pageIndex] ?? null;

  const imagePaths = useMemo(() => {
    const paths: string[] = [];
    if (runes?.champion.squarePortraitPath) paths.push(runes.champion.squarePortraitPath);
    for (const p of runes?.pages ?? []) {
      paths.push(...p.perks.map((k) => k.iconPath), ...p.summonerSpells.map((s) => s.iconPath));
    }
    const sets = [items?.starter, items?.boots, items?.core, ...(items?.situational ?? [])];
    for (const s of sets) if (s) paths.push(...s.icons);
    return paths;
  }, [runes, items]);
  const images = useClientImages(imagePaths);

  function toggleOnline() {
    const next = !online;
    setOnline(next);
    saveOnline(next);
  }

  function toggleAutoItems() {
    const next = !autoItems;
    setAutoItems(next);
    saveAutoImportItems(next);
  }

  function toggleAutoRunes() {
    const next = !autoRunes;
    setAutoRunes(next);
    saveAutoImportRunes(next);
  }

  async function importItems(auto: boolean) {
    if (!items || !runes) return;
    setImportingItems(true);
    setItemsMsg(null);
    try {
      const result = await invoke<ItemSetResult>("import_item_set", {
        set: {
          championId: runes.champion.id,
          championName: runes.champion.name,
          mapId,
          starter: items.starter?.ids ?? [],
          core: items.core?.ids ?? [],
          boots: items.boots?.ids ?? [],
          later: items.situational.map((s) => s.ids[0]).filter((id) => id != null),
          skillPriority: items.skillPriority,
        },
      });
      const how = auto ? "Imported automatically" : result.replaced ? "Updated" : "Done";
      setItemsMsg(`${how}. Find "${result.setName}" in the in-game shop (press P), under Item Sets.`);
    } catch (e) {
      setItemsMsg(`Couldn't import items: ${String(e)}`);
    } finally {
      setImportingItems(false);
    }
  }

  // Optional: import the item set by itself once the build loads after you lock in.
  useEffect(() => {
    if (!autoItems || !items || !runes || runes.champion.id !== championId) return;
    const key = `${championId}|${position}|${gameMode}|${mapId}`;
    if (autoImported.current === key) return;
    autoImported.current = key;
    void importItems(true);
  }, [autoItems, items, runes, championId, position, gameMode, mapId]);

  async function importPage(replaceCurrent: boolean, auto = false) {
    if (!page || !runes) return;
    setImporting(true);
    setImportMsg(null);
    try {
      const result = await invoke<ImportResult>("import_rune_page", {
        page: {
          championName: runes.champion.name,
          primaryStyleId: page.primaryStyleId,
          subStyleId: page.subStyleId,
          perkIds: page.perks.map((k) => k.id),
        },
        replaceCurrent,
      });
      if (result.kind === "needsReplace") {
        setConfirmReplace(result.replaceName);
      } else {
        setConfirmReplace(null);
        const how = auto ? "Imported automatically" : "Done";
        setImportMsg(`${how}. "${result.pageName}" is now your rune page.`);
      }
    } catch (e) {
      setImportMsg(`Couldn't import: ${String(e)}`);
    } finally {
      setImporting(false);
    }
  }

  // Import the first recommended rune page by itself once the runes load after you lock in.
  // It never replaces one of your own pages: if that would be needed, it asks instead.
  useEffect(() => {
    if (!autoRunes || !page || !runes || runes.champion.id !== championId || pageIndex !== 0) return;
    const key = `${championId}|${position}|${mapId}`;
    if (autoImportedRunes.current === key) return;
    autoImportedRunes.current = key;
    void importPage(false, true);
  }, [autoRunes, page, runes, championId, position, mapId, pageIndex]);

  if (!status?.clientRunning) {
    return (
      <EmptyState icon="plug" title="Open the League client">
        The champ select helper wakes up when Overylay finds your League client.
      </EmptyState>
    );
  }
  if (status.phase !== "ChampSelect" || gameMode === "TFT") {
    return (
      <EmptyState icon="champ" title="Waiting for champ select">
        Join a League game (Draft, Ranked, Blind or ARAM). When you lock in a champion, this page opens by itself with
        Riot's recommended runes and summoner spells, a popular item build, and buttons to import them into your client.
      </EmptyState>
    );
  }
  if (!championId) {
    return (
      <EmptyState icon="champ" title="Pick your champion">
        Lock in a champion to see runes and items.
      </EmptyState>
    );
  }

  return (
    <div className="champ">
      <div className="champ-head">
        <Icon src={images[runes?.champion.squarePortraitPath ?? ""]} alt={runes?.champion.name ?? ""} size={56} />
        <div>
          <h2>{runes?.champion.name ?? "Loading…"}</h2>
          <span className="muted">{POSITIONS[position] ?? (gameMode === "ARAM" ? "ARAM" : "Any role")}</span>
        </div>
      </div>

      <section className="panel">
        <div className="panel-head">
          <h3>Runes and summoner spells</h3>
          <span className="muted small">From Riot's recommendations in your client</span>
        </div>
        {runesError && <p className="error">{runesError}</p>}
        {!runes && !runesError && <Loading>Loading runes…</Loading>}
        {runes && runes.pages.length === 0 && (
          <p className="muted">Riot has no recommended rune page for this champion and mode.</p>
        )}
        {runes && runes.pages.length > 1 && (
          <div className="row tabs">
            {runes.pages.map((p, i) => (
              <button
                key={i}
                className={i === pageIndex ? "active" : ""}
                onClick={() => {
                  setPageIndex(i);
                  setImportMsg(null);
                  setConfirmReplace(null);
                }}
              >
                {p.perks[0]?.name} · {POSITIONS[p.position] ?? p.position}
              </button>
            ))}
          </div>
        )}
        {page && (
          <>
            <div className="runes">
              <div className="rune-col">
                {page.perks.slice(0, 4).map((k, i) => (
                  <div key={k.id} className={i === 0 ? "rune keystone" : "rune"}>
                    <Icon src={images[k.iconPath]} alt={k.name} size={i === 0 ? 40 : 28} />
                    <span>{k.name}</span>
                  </div>
                ))}
              </div>
              <div className="rune-col">
                {page.perks.slice(4, 6).map((k) => (
                  <div key={k.id} className="rune">
                    <Icon src={images[k.iconPath]} alt={k.name} size={28} />
                    <span>{k.name}</span>
                  </div>
                ))}
                <div className="shards">
                  {page.perks.slice(6).map((k, i) => (
                    <Icon key={i} src={images[k.iconPath]} alt={k.name} size={22} />
                  ))}
                </div>
              </div>
              <div className="rune-col">
                {page.summonerSpells.map((s) => (
                  <div key={s.id} className="rune">
                    <Icon src={images[s.iconPath]} alt={s.name} size={28} />
                    <span>{s.name || `Spell ${s.id}`}</span>
                  </div>
                ))}
              </div>
            </div>
            <div className="row">
              <button className="primary" disabled={importing} onClick={() => importPage(false)}>
                {importing ? "Importing…" : "Import runes"}
              </button>
              <label className="small toggle">
                <input type="checkbox" checked={autoRunes} onChange={toggleAutoRunes} /> Import automatically when I
                lock in
              </label>
            </div>
            {confirmReplace !== null && (
              <div className="confirm">
                <p>
                  All your rune pages are in use. Replace your page <strong>"{confirmReplace}"</strong>? Next time the
                  app reuses that page, so it won't ask again.
                </p>
                <div className="row">
                  <button className="danger" disabled={importing} onClick={() => importPage(true)}>
                    Replace it
                  </button>
                  <button onClick={() => setConfirmReplace(null)}>Cancel</button>
                </div>
              </div>
            )}
            {importMsg && <p className="small">{importMsg}</p>}
            <p className="muted small">Summoner spells aren't changed. Set them in the client yourself.</p>
          </>
        )}
      </section>

      <section className="panel">
        <div className="panel-head">
          <h3>Item build</h3>
          <label className="small toggle">
            <input type="checkbox" checked={online} onChange={toggleOnline} /> Get items from OP.GG (online)
          </label>
        </div>
        {!online && (
          <p className="muted">
            Online item builds are off. Turn them on to fetch popular items for your champion from OP.GG. Only the
            champion, role and mode are sent, never your account.
          </p>
        )}
        {online && itemsLoading && <Loading>Loading the item build…</Loading>}
        {online && itemsError && <p className="error">{itemsError}</p>}
        {online && items && (
          <>
            <ItemRow label="Start" set={items.starter} images={images} />
            <ItemRow label="Core" set={items.core} images={images} arrows />
            <ItemRow label="Boots" set={items.boots} images={images} />
            {items.situational.length > 0 && (
              <div className="item-row">
                <span className="item-label">Later</span>
                <div className="item-icons">
                  {items.situational.map((s) => (
                    <Icon key={s.ids[0]} src={images[s.icons[0]]} alt={s.names[0] ?? `Item ${s.ids[0]}`} />
                  ))}
                </div>
              </div>
            )}
            {items.skillPriority.length > 0 && (
              <div className="item-row">
                <span className="item-label">Skills</span>
                <span className="skills">{items.skillPriority.join(" > ")}</span>
              </div>
            )}
            <div className="row">
              <button
                className="primary"
                disabled={importingItems || !runes}
                onClick={() => importItems(false)}
              >
                {importingItems ? "Importing…" : "Import items"}
              </button>
              <label className="small toggle">
                <input type="checkbox" checked={autoItems} onChange={toggleAutoItems} /> Import automatically when I
                lock in
              </label>
            </div>
            {itemsMsg && <p className="small">{itemsMsg}</p>}
            <p className="muted small">
              Saved as an item set named "Overylay: {runes?.champion.name ?? "champion"}". Your own item sets are never
              changed.
            </p>
            <p className="muted small">
              Source: OP.GG
              {items.games ? `, ${items.games.toLocaleString()} games` : ""}
              {items.winRate != null ? `, ${pct(items.winRate)} win rate` : ""}. Hover an icon for its name.
            </p>
          </>
        )}
      </section>
    </div>
  );
}

function ItemRow({
  label,
  set,
  images,
  arrows = false,
}: {
  label: string;
  set: ItemSet | null;
  images: Record<string, string>;
  arrows?: boolean;
}) {
  if (!set) return null;
  return (
    <div className="item-row">
      <span className="item-label">{label}</span>
      <div className="item-icons">
        {set.ids.map((id, i) => (
          <span key={i} className="item">
            {arrows && i > 0 && <span className="muted">›</span>}
            <Icon src={images[set.icons[i]]} alt={set.names[i] ?? `Item ${id}`} />
          </span>
        ))}
      </div>
      {set.winRate != null && <span className="muted small">{pct(set.winRate)} win</span>}
    </div>
  );
}
