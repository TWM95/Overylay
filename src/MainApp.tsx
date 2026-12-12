import { useEffect, useMemo, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { emitTo } from "@tauri-apps/api/event";
import { resetOverlayLayout, useAppEvent } from "./appEvents";
import ChampSelect from "./ChampSelect";
import CompCard from "./CompCard";
import CompEditor from "./CompEditor";
import MetaComps from "./MetaComps";
import MatchHistory from "./MatchHistory";
import MayhemAugments from "./MayhemAugments";
import { ImportComp, ShareButton } from "./ShareComp";
import { loadComps, loadPinnedId, newCompId, saveComps, savePinnedId } from "./comps";
import { describeStatus } from "./status";
import TftItems from "./TftItems";
import UpdateBanner from "./UpdateBanner";
import type { Comp, LeagueStatus, PostGame } from "./types";
import { EmptyState, Glyph, type IconName } from "./ui";

type Tab = "tft" | "meta" | "items" | "league" | "mayhem" | "history";

const GROUPS = ["Teamfight Tactics", "League of Legends", "Both games"] as const;

const PAGES: { id: Tab; label: string; icon: IconName; group: (typeof GROUPS)[number]; blurb: string }[] = [
  {
    id: "tft",
    label: "My comps",
    icon: "comps",
    group: "Teamfight Tactics",
    blurb: "Your own comp guides, saved on this PC. Pin one to see it in game.",
  },
  {
    id: "meta",
    label: "Meta comps",
    icon: "meta",
    group: "Teamfight Tactics",
    blurb: "Today's top comps from OP.GG, best tier first.",
  },
  {
    id: "items",
    label: "Items & augments",
    icon: "items",
    group: "Teamfight Tactics",
    blurb: "Item recipes, the item tier list, and every augment with your own tier letters.",
  },
  {
    id: "league",
    label: "Champ select",
    icon: "champ",
    group: "League of Legends",
    blurb: "Runes, spells and a popular build for the champion you lock in.",
  },
  {
    id: "mayhem",
    label: "Mayhem augments",
    icon: "augments",
    group: "League of Legends",
    blurb: "Every ARAM: Mayhem augment, with your own tier letters for the in-game box.",
  },
  {
    id: "history",
    label: "Match history",
    icon: "history",
    group: "Both games",
    blurb: "Your recent League and TFT games, straight from your client.",
  },
];

export default function MainApp() {
  const [status, setStatus] = useState<LeagueStatus | null>(null);
  const [comps, setComps] = useState<Comp[]>(loadComps);
  const [selectedId, setSelectedId] = useState<string | null>(() => loadComps()[0]?.id ?? null);
  const [pinnedId, setPinnedId] = useState<string | null>(loadPinnedId);
  const [editing, setEditing] = useState<Comp | null>(null);
  const [importing, setImporting] = useState(false);
  const [overlayVisible, setOverlayVisible] = useState(false);
  const [overlayMoving, setOverlayMoving] = useState(false);
  const [tab, setTab] = useState<Tab>("tft");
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
    invoke<PostGame | null>("get_post_game")
      .then((g) => g && setPostGame(g))
      .catch(() => {});
  }, []);
  useAppEvent<LeagueStatus>("league-status", setStatus);
  useAppEvent<boolean>("overlay-visibility", setOverlayVisible);
  useAppEvent<boolean>("overlay-move-mode", setOverlayMoving);
  // A game just ended: show its summary.
  useAppEvent<PostGame>("post-game", (game) => {
    setPostGame(game);
    setTab("history");
  });

  const selected = useMemo(() => comps.find((c) => c.id === selectedId) ?? null, [comps, selectedId]);
  const pinned = useMemo(() => comps.find((c) => c.id === pinnedId) ?? null, [comps, pinnedId]);

  // Keep the TFT comps box in sync with the pinned comp.
  useEffect(() => {
    emitTo("tft-comps", "pinned-comp", pinned).catch(() => {});
  }, [pinned]);

  // A comp was pinned from the comps box in game: pick up the saved copy.
  useAppEvent("comps-changed", () => {
    setComps(loadComps());
    setPinnedId(loadPinnedId());
  });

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
  const page = PAGES.find((p) => p.id === tab) ?? PAGES[0];

  return (
    <div className="app">
      <aside className="nav">
        <div className="brand">
          <span className="brand-mark">O</span>
          <span className="brand-name">Overylay</span>
        </div>

        {GROUPS.map((g) => (
          <div key={g} className="nav-group">
            <div className="nav-label">{g}</div>
            {PAGES.filter((p) => p.group === g).map((p) => (
              <button
                key={p.id}
                className={`nav-item ${tab === p.id ? "active" : ""}`}
                onClick={() => setTab(p.id)}
                title={p.label}
              >
                <Glyph name={p.icon} />
                <span className="nav-text">{p.label}</span>
                {p.id === "history" && postGame && <span className="nav-dot" title="New game summary" />}
              </button>
            ))}
          </div>
        ))}

        <div className="nav-foot">
          <div className={`client ${status?.clientRunning ? "on" : "off"}`} title={describeStatus(status)}>
            <span className="client-dot" />
            <span className="nav-text">{describeStatus(status)}</span>
          </div>

          <div className="overlay-card">
            <div className="nav-label">Overlay</div>
            <button
              className={`overlay-btn ${overlayVisible ? "on" : ""}`}
              disabled={!overlayAllowed}
              title={
                overlayAllowed
                  ? "Show or hide the overlay on top of your game"
                  : "In League, the overlay shows your item build once the game starts. It's off in lobbies and champ select."
              }
              onClick={() => invoke<boolean>("toggle_overlay").then(setOverlayVisible)}
            >
              <Glyph name={overlayVisible ? "eyeOff" : "eye"} size={16} />
              <span className="nav-text">{overlayVisible ? "Hide overlay" : "Show overlay"}</span>
              <kbd>Ctrl+Shift+O</kbd>
            </button>
            <button
              className={`overlay-btn ${overlayMoving ? "on" : ""}`}
              disabled={!overlayAllowed && !overlayMoving}
              title="Drag and resize the overlay. It remembers where you put it."
              onClick={() =>
                invoke<boolean>("set_overlay_move_mode", { enabled: !overlayMoving })
                  .then(setOverlayMoving)
                  .catch(() => {})
              }
            >
              <Glyph name="move" size={16} />
              <span className="nav-text">{overlayMoving ? "Done moving" : "Move overlay"}</span>
              <kbd>Ctrl+Shift+M</kbd>
            </button>
            {overlayMoving && (
              <button
                className="link-btn"
                title="Put the overlay back at its default spot and size"
                onClick={resetOverlayLayout}
              >
                Reset position
              </button>
            )}
          </div>
        </div>
      </aside>

      <div className="main">
        <UpdateBanner />

        <header className="page-head">
          <div>
            <h1>{page.label}</h1>
            <p>{page.blurb}</p>
          </div>
          {tab === "tft" && !editing && !importing && (
            <button className="primary" onClick={startNew}>
              <Glyph name="plus" size={16} /> New comp
            </button>
          )}
        </header>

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
        ) : tab === "mayhem" ? (
          <main className="content">
            <MayhemAugments />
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
        ) : comps.length === 0 && !editing && !importing ? (
          <main className="content">
            <EmptyState
              icon="comps"
              title="No comps yet"
              actions={
                <>
                  <button className="primary" onClick={startNew}>
                    <Glyph name="plus" size={16} /> Write a comp
                  </button>
                  <button onClick={() => setTab("meta")}>
                    <Glyph name="meta" size={16} /> Browse meta comps
                  </button>
                  <button onClick={startImport}>
                    <Glyph name="paste" size={16} /> Paste a friend's comp
                  </button>
                </>
              }
            >
              Write your own comp guide, or copy one of today's top comps from the meta list. Pin one and press{" "}
              <kbd>Ctrl+Shift+O</kbd> in game to see it on top of TFT.
            </EmptyState>
          </main>
        ) : (
          <main className="layout">
            <aside className="comp-side">
              <div className="nav-label">Your comps · {comps.length}</div>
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
                      <span className={`diff-dot ${c.difficulty.toLowerCase()}`} title={c.difficulty} />
                      <span className="comp-name">{c.name || "Untitled comp"}</span>
                      {c.id === pinnedId && (
                        <span className="pin-tag" title="Pinned to the overlay">
                          📌
                        </span>
                      )}
                    </button>
                  </li>
                ))}
              </ul>
              <button
                className={`paste-btn ${importing ? "on" : ""}`}
                onClick={startImport}
                title="Paste a comp code from a friend"
              >
                <Glyph name="paste" size={16} /> Paste a friend's comp
              </button>
            </aside>

            <section className="content">
              {importing ? (
                <ImportComp onAdd={addShared} onCancel={() => setImporting(false)} />
              ) : editing ? (
                <CompEditor comp={editing} onSave={saveEdited} onCancel={() => setEditing(null)} />
              ) : selected ? (
                <>
                  <div className="row toolbar">
                    <button
                      className={selected.id === pinnedId ? "" : "primary"}
                      onClick={() => pin(selected.id === pinnedId ? null : selected.id)}
                    >
                      <Glyph name="pin" size={16} />
                      {selected.id === pinnedId ? "Unpin from overlay" : "Pin to overlay"}
                    </button>
                    <button onClick={() => setEditing(selected)}>
                      <Glyph name="edit" size={16} /> Edit
                    </button>
                    <ShareButton comp={selected} />
                    <button className="danger" onClick={() => remove(selected.id)}>
                      <Glyph name="trash" size={16} /> Delete
                    </button>
                  </div>
                  {selected.id === pinnedId && (
                    <p className="callout">
                      📌 This comp is pinned. Press <kbd>Ctrl+Shift+O</kbd> in a TFT game to see it on top of the game.
                    </p>
                  )}
                  <CompCard comp={selected} />
                </>
              ) : (
                <EmptyState icon="comps" title="Pick a comp">
                  Choose one of your comps on the left to read it, pin it or change it.
                </EmptyState>
              )}
              {inGame && (
                <p className="muted small">
                  In game, the overlay only shows the comp you pinned. Riot's TFT policy doesn't allow live advice
                  based on your board.
                </p>
              )}
            </section>
          </main>
        )}

        <footer className="legal">
          Overylay isn't endorsed by Riot Games and doesn't reflect the views or opinions of Riot Games or anyone
          officially involved in producing or managing Riot Games properties. Riot Games, and all associated
          properties are trademarks or registered trademarks of Riot Games, Inc.
        </footer>
      </div>
    </div>
  );
}
