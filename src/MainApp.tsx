import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emitTo, listen } from "@tauri-apps/api/event";
import ChampSelect from "./ChampSelect";
import CompCard from "./CompCard";
import CompEditor from "./CompEditor";
import MetaComps from "./MetaComps";
import MatchHistory from "./MatchHistory";
import { ImportComp, ShareButton } from "./ShareComp";
import { loadComps, loadPinnedId, newCompId, saveComps, savePinnedId } from "./comps";
import { describeStatus } from "./status";
import TftItems from "./TftItems";
import UpdateBanner from "./UpdateBanner";
import type { Comp, LeagueStatus, PostGame } from "./types";

export default function MainApp() {
  const [status, setStatus] = useState<LeagueStatus | null>(null);
  const [comps, setComps] = useState<Comp[]>(loadComps);
  const [selectedId, setSelectedId] = useState<string | null>(() => loadComps()[0]?.id ?? null);
  const [pinnedId, setPinnedId] = useState<string | null>(loadPinnedId);
  const [editing, setEditing] = useState<Comp | null>(null);
  const [importing, setImporting] = useState(false);
  const [overlayVisible, setOverlayVisible] = useState(false);
  const [overlayMoving, setOverlayMoving] = useState(false);
  const [tab, setTab] = useState<"tft" | "meta" | "items" | "league" | "history">("tft");
  const [postGame, setPostGame] = useState<PostGame | null>(null);

  // Jump to the League helper when a League champ select starts.
  const inLeagueChampSelect = status?.phase === "ChampSelect" && status.gameMode !== "TFT";
  useEffect(() => {
    if (inLeagueChampSelect) setTab("league");
  }, [inLeagueChampSelect]);

  useEffect(() => {
    invoke<LeagueStatus>("get_league_status")
      .then(setStatus)
      .catch(() => {});
    const unStatus = listen<LeagueStatus>("league-status", (e) => setStatus(e.payload));
    const unVis = listen<boolean>("overlay-visibility", (e) => setOverlayVisible(e.payload));
    const unMove = listen<boolean>("overlay-move-mode", (e) => setOverlayMoving(e.payload));
    invoke<PostGame | null>("get_post_game")
      .then((g) => g && setPostGame(g))
      .catch(() => {});
    // A game just ended: show its summary.
    const unPost = listen<PostGame>("post-game", (e) => {
      setPostGame(e.payload);
      setTab("history");
    });
    return () => {
      unPost.then((f) => f());
      unStatus.then((f) => f());
      unVis.then((f) => f());
      unMove.then((f) => f());
    };
  }, []);

  const selected = useMemo(() => comps.find((c) => c.id === selectedId) ?? null, [comps, selectedId]);
  const pinned = useMemo(() => comps.find((c) => c.id === pinnedId) ?? null, [comps, pinnedId]);

  // Keep the TFT comps box in sync with the pinned comp.
  useEffect(() => {
    emitTo("tft-comps", "pinned-comp", pinned).catch(() => {});
  }, [pinned]);

  // A comp was pinned from the comps box in game: pick up the saved copy.
  useEffect(() => {
    const un = listen("comps-changed", () => {
      setComps(loadComps());
      setPinnedId(loadPinnedId());
    });
    return () => {
      un.then((f) => f());
    };
  }, []);

  function updateComps(next: Comp[]) {
    setComps(next);
    saveComps(next);
  }

  function pin(id: string | null) {
    setPinnedId(id);
    savePinnedId(id);
  }

  function saveEdited(comp: Comp) {
    const exists = comps.some((c) => c.id === comp.id);
    updateComps(exists ? comps.map((c) => (c.id === comp.id ? comp : c)) : [...comps, comp]);
    setSelectedId(comp.id);
    setEditing(null);
  }

  /** Adds or updates a copy of a meta comp (same id each time) in My comps. */
  function saveMeta(comp: Comp) {
    const exists = comps.some((c) => c.id === comp.id);
    updateComps(exists ? comps.map((c) => (c.id === comp.id ? comp : c)) : [...comps, comp]);
  }

  function pinMeta(comp: Comp) {
    saveMeta(comp);
    pin(comp.id);
    setSelectedId(comp.id);
  }

  function startNew() {
    setImporting(false);
    setEditing({
      id: newCompId(),
      name: "",
      difficulty: "Medium",
      plan: "",
      traits: [],
      units: [],
      notes: "",
    });
  }

  function startImport() {
    setEditing(null);
    setImporting(true);
  }

  /** A friend's comp from a share code. */
  function addShared(comp: Comp, andPin: boolean) {
    updateComps([...comps, comp]);
    if (andPin) pin(comp.id);
    setSelectedId(comp.id);
    setImporting(false);
  }

  function remove(id: string) {
    updateComps(comps.filter((c) => c.id !== id));
    if (pinnedId === id) pin(null);
    if (selectedId === id) setSelectedId(null);
  }

  const inGame = status?.phase === "InProgress";
  // Set by the app: comps in TFT (or with no game), your build once a League game starts.
  const overlayAllowed = status ? status.overlay !== null : true;

  return (
    <div className="app">
      <header className="topbar">
        <strong>Overylay</strong>
        <nav className="tabs">
          <button className={tab === "tft" ? "active" : ""} onClick={() => setTab("tft")}>
            TFT comps
          </button>
          <button className={tab === "meta" ? "active" : ""} onClick={() => setTab("meta")}>
            TFT meta
          </button>
          <button className={tab === "items" ? "active" : ""} onClick={() => setTab("items")}>
            TFT items
          </button>
          <button className={tab === "league" ? "active" : ""} onClick={() => setTab("league")}>
            League champ select
          </button>
          <button className={tab === "history" ? "active" : ""} onClick={() => setTab("history")}>
            Match history
          </button>
        </nav>
        <span className={`status ${status?.clientRunning ? "on" : "off"}`}>{describeStatus(status)}</span>
        <button
          disabled={!overlayAllowed}
          title={
            overlayAllowed
              ? undefined
              : "In League, the overlay shows your item build once the game starts. It's off in lobbies and champ select."
          }
          onClick={() => invoke<boolean>("toggle_overlay").then(setOverlayVisible)}
        >
          {overlayVisible ? "Hide overlay" : "Show overlay"} <kbd>Ctrl+Shift+O</kbd>
        </button>
        <button
          className={overlayMoving ? "primary" : undefined}
          disabled={!overlayAllowed && !overlayMoving}
          title="Drag and resize the overlay. It remembers where you put it."
          onClick={() =>
            invoke<boolean>("set_overlay_move_mode", { enabled: !overlayMoving })
              .then(setOverlayMoving)
              .catch(() => {})
          }
        >
          {overlayMoving ? "Done moving" : "Move overlay"} <kbd>Ctrl+Shift+M</kbd>
        </button>
        {overlayMoving && (
          <button
            title="Put the overlay back at its default spot and size"
            onClick={() => invoke("reset_overlay_layout").catch(() => {})}
          >
            Reset position
          </button>
        )}
      </header>

      <UpdateBanner />

      {tab === "history" ? (
        <main className="content">
          <MatchHistory
            status={status}
            postGame={postGame}
            onDismiss={() => {
              setPostGame(null);
              invoke("dismiss_post_game").catch(() => {});
            }}
          />
        </main>
      ) : tab === "league" ? (
        <main className="content">
          <ChampSelect status={status} />
        </main>
      ) : tab === "meta" ? (
        <main className="content">
          <MetaComps
            savedIds={new Set(comps.map((c) => c.id))}
            pinnedId={pinnedId}
            onSave={saveMeta}
            onPin={pinMeta}
          />
        </main>
      ) : tab === "items" ? (
        <main className="content">
          <TftItems />
        </main>
      ) : (
        <main className="layout">
          <aside className="sidebar">
            <div className="sidebar-head">
              <h2>TFT comps</h2>
              <button onClick={startNew}>+ New</button>
            </div>
            <ul className="comp-list">
              {comps.map((c) => (
                <li key={c.id}>
                  <button
                    className={c.id === selectedId ? "active" : ""}
                    onClick={() => {
                      setSelectedId(c.id);
                      setEditing(null);
                      setImporting(false);
                    }}
                  >
                    {c.id === pinnedId && <span title="Pinned">📌 </span>}
                    {c.name}
                  </button>
                </li>
              ))}
            </ul>
            <button
              className={importing ? "active-filter" : ""}
              onClick={startImport}
              title="Paste a comp code from a friend"
              style={{ width: "100%", marginTop: 8 }}
            >
              Paste a friend's comp
            </button>
          </aside>

          <section className="content">
            {importing ? (
              <ImportComp onAdd={addShared} onCancel={() => setImporting(false)} />
            ) : editing ? (
              <CompEditor comp={editing} onSave={saveEdited} onCancel={() => setEditing(null)} />
            ) : selected ? (
              <>
                <div className="row">
                  <button className="primary" onClick={() => pin(selected.id === pinnedId ? null : selected.id)}>
                    {selected.id === pinnedId ? "Unpin from overlay" : "Pin to overlay"}
                  </button>
                  <button onClick={() => setEditing(selected)}>Edit</button>
                  <ShareButton comp={selected} />
                  <button className="danger" onClick={() => remove(selected.id)}>
                    Delete
                  </button>
                </div>
                <CompCard comp={selected} />
              </>
            ) : (
              <p className="muted">Pick a comp on the left, or add a new one.</p>
            )}
            {inGame && (
              <p className="muted small">
                In game, the overlay only shows the comp you pinned. Riot's TFT policy doesn't allow live advice based
                on your board.
              </p>
            )}
          </section>
        </main>
      )}

      <footer className="legal">
        Overylay isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone
        officially involved in producing or managing Riot Games properties. Riot Games, and all associated properties
        are trademarks or registered trademarks of Riot Games, Inc.
      </footer>
    </div>
  );
}
