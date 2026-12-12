import { useMemo, useState } from "react";
import AugmentPic from "./AugmentPic";
import { LETTERS, letterRank, useAugmentTiers, type AugmentEntry, type AugmentGame, type Letter } from "./augmentTiers";

const RARITIES: { key: AugmentEntry["rarity"]; label: string }[] = [
  { key: "prismatic", label: "Prismatic" },
  { key: "gold", label: "Gold" },
  { key: "silver", label: "Silver" },
];

type Group = { key: string; label: string; className: string; list: AugmentEntry[] };

/**
 * Every augment with S to D buttons to set your own letter (click it again to
 * clear). Letters are saved on this PC and show in the in-game box.
 */
export default function AugmentTierEditor({ game, augments }: { game: AugmentGame; augments: AugmentEntry[] }) {
  const { tiers, setTier, clearAll } = useAugmentTiers(game);
  const [search, setSearch] = useState("");
  const [byTier, setByTier] = useState(false);

  const q = search.trim().toLowerCase();
  const shown = augments.filter(
    (a) => !q || a.name.toLowerCase().includes(q) || (a.desc ?? "").toLowerCase().includes(q),
  );
  const lettered = augments.filter((a) => tiers[a.id]).length;

  const groups: Group[] = useMemo(() => {
    if (!byTier) {
      return RARITIES.map((r) => ({
        key: r.key,
        label: r.label,
        className: `rarity rarity-${r.key}`,
        list: shown.filter((a) => a.rarity === r.key),
      }));
    }
    const sorted = [...shown].sort(
      (a, b) => letterRank(tiers[a.id]) - letterRank(tiers[b.id]) || a.name.localeCompare(b.name),
    );
    return [...LETTERS, null].map((l) => ({
      key: l ?? "none",
      label: l ? `${l} tier` : "No letter yet",
      className: "rarity",
      list: sorted.filter((a) => (tiers[a.id] ?? null) === l),
    }));
  }, [byTier, shown, tiers]);

  function pick(a: AugmentEntry, l: Letter) {
    setTier(a.id, tiers[a.id] === l ? null : l);
  }

  return (
    <div className="recipe-card tier-card">
      <div className="aug-tools">
        <input className="tier-search" placeholder="Search augments" value={search} onChange={(e) => setSearch(e.target.value)} />
        <nav className="tabs sub-tabs">
          <button className={byTier ? "" : "active"} onClick={() => setByTier(false)}>
            By rarity
          </button>
          <button className={byTier ? "active" : ""} onClick={() => setByTier(true)}>
            By my tiers
          </button>
        </nav>
      </div>
      <p className="muted small" style={{ margin: 0 }}>
        Press S, A, B, C or D to give an augment your own letter; press it again to clear it. {lettered} of{" "}
        {augments.length} have a letter.{" "}
        {lettered > 0 && (
          <button
            className="link-button"
            onClick={() => {
              if (confirm(`Clear all ${lettered} letters?`)) clearAll();
            }}
          >
            Clear all
          </button>
        )}
      </p>
      {groups.map((g) =>
        g.list.length === 0 ? null : (
          <section key={g.key}>
            <h4 className={g.className}>
              {g.label} <span className="muted small">({g.list.length})</span>
            </h4>
            <ul className="aug-rows">
              {g.list.map((a) => (
                <li key={a.id}>
                  <AugmentPic src={a.icon} size={28} />
                  <span className="aug-text">
                    <strong className={`rarity-${a.rarity}`}>{a.name}</strong>
                    {a.desc && <span className="muted small augment-desc">{a.desc}</span>}
                  </span>
                  <span className="letter-picker">
                    {LETTERS.map((l) => (
                      <button
                        key={l}
                        className={tiers[a.id] === l ? `letter tier-${l} active` : "letter"}
                        title={tiers[a.id] === l ? "Clear" : `Set to ${l}`}
                        onClick={() => pick(a, l)}
                      >
                        {l}
                      </button>
                    ))}
                  </span>
                </li>
              ))}
            </ul>
          </section>
        ),
      )}
      {shown.length === 0 && <p className="muted">No augments match.</p>}
    </div>
  );
}
