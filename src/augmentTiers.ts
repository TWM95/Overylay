import { useEffect, useState } from "react";
import { fetchTiers } from "./recipes";
import { invoke } from "@tauri-apps/api/core";
import type { MayhemAugment } from "./types";

/**
 * Tier letters you set yourself for augments, saved on this PC. Nothing here
 * comes from match data or win rates: the letters are only ever yours.
 */
export const LETTERS = ["S", "A", "B", "C", "D"] as const;
export type Letter = (typeof LETTERS)[number];
export type AugmentGame = "tft" | "mayhem";

/** Augment id (TFT api name, or Mayhem number as text) → letter. */
export type TierMap = Record<string, Letter>;

const KEYS: Record<AugmentGame, string> = {
  tft: "overylay.augmentTiers.tft.v1",
  mayhem: "overylay.augmentTiers.mayhem.v1",
};

export function loadTiers(game: AugmentGame): TierMap {
  try {
    const raw = JSON.parse(localStorage.getItem(KEYS[game]) ?? "{}");
    const out: TierMap = {};
    if (raw && typeof raw === "object") {
      for (const [k, v] of Object.entries(raw)) {
        if ((LETTERS as readonly string[]).includes(v as string)) out[k] = v as Letter;
      }
    }
    return out;
  } catch {
    return {};
  }
}

function saveTiers(game: AugmentGame, tiers: TierMap) {
  localStorage.setItem(KEYS[game], JSON.stringify(tiers));
}

/**
 * Your letters for one game, kept in step across windows: set one in the main
 * window and the in-game box shows it too.
 */
export function useAugmentTiers(game: AugmentGame) {
  const [tiers, setTiers] = useState<TierMap>(() => loadTiers(game));

  useEffect(() => {
    const onStorage = (e: StorageEvent) => {
      if (e.key === KEYS[game] || e.key === null) setTiers(loadTiers(game));
    };
    window.addEventListener("storage", onStorage);
    return () => window.removeEventListener("storage", onStorage);
  }, [game]);

  /** Sets a letter, or clears it with `null`. */
  function setTier(id: string, letter: Letter | null) {
    const next = { ...loadTiers(game) };
    if (letter) next[id] = letter;
    else delete next[id];
    saveTiers(game, next);
    setTiers(next);
  }

  function clearAll() {
    saveTiers(game, {});
    setTiers({});
  }

  return { tiers, setTier, clearAll, reload: () => setTiers(loadTiers(game)) };
}

/** A name, rarity and optional picture: what both games' lists have in common. */
export interface AugmentEntry {
  id: string;
  name: string;
  rarity: "silver" | "gold" | "prismatic";
  desc?: string;
  icon?: string;
}

/** The augment list for a game, in the shape both games share. */
export async function fetchAugments(game: AugmentGame, refresh = false): Promise<AugmentEntry[]> {
  if (game === "tft") {
    const t = await fetchTiers(refresh);
    return t.augments.map((a) => ({ id: a.apiName, name: a.name, rarity: a.rarity, desc: a.desc }));
  }
  const list = await invoke<MayhemAugment[]>("get_mayhem_augments");
  return list.map((a) => ({ id: String(a.id), name: a.name, rarity: a.rarity, icon: a.icon }));
}

export function letterRank(l: Letter | undefined): number {
  return l ? LETTERS.indexOf(l) : LETTERS.length;
}
