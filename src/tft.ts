import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { CompUnit, TftAssets, TftItemInfo, TftUnitInfo } from "./types";

/** Names typed with stars ("Jhin ★★★", "Jhin 3*") count as a star goal. */
export function starsOf(u: CompUnit): number | null {
  if (u.stars) return u.stars;
  const stars = (u.name.match(/★/g) ?? []).length;
  if (stars >= 2) return stars;
  const m = u.name.match(/\b([23])\s*\*/);
  return m ? Number(m[1]) : null;
}

/** The unit's name without any stars typed after it. */
export function plainName(name: string): string {
  return name
    .replace(/[★☆]/g, "")
    .replace(/\b[23]\s*\*/g, "")
    .trim();
}

/** What to ask the app for: the id when known, otherwise the name. */
export function unitKey(u: { name: string; apiName?: string }): string {
  return u.apiName || plainName(u.name);
}

export function itemKeys(u: CompUnit): string[] {
  return u.itemIds && u.itemIds.length === u.items.length ? u.itemIds : u.items;
}

// Details and pictures, kept for as long as the window is open. Entries with no
// picture are asked for again after a minute, in case the League client has
// started since.
const units = new Map<string, { info: TftUnitInfo; at: number }>();
const items = new Map<string, { info: TftItemInfo; at: number }>();
const RETRY_MS = 60_000;

function wanted<T extends { icon: string }>(map: Map<string, { info: T; at: number }>, keys: string[]): string[] {
  const now = Date.now();
  return Array.from(new Set(keys.filter(Boolean))).filter((k) => {
    const e = map.get(k);
    return !e || (!e.info.icon && now - e.at > RETRY_MS);
  });
}

/**
 * Unit and item details for the given ids or names. Re-renders when they arrive.
 * Change `refresh` (say, when the overlay is shown again) to retry missing pictures.
 */
export function useTftAssets(unitKeys: string[], itemKeyList: string[], refresh = 0) {
  const [, setVersion] = useState(0);
  const key = JSON.stringify([unitKeys, itemKeyList, refresh]);
  useEffect(() => {
    const u = wanted(units, unitKeys);
    const i = wanted(items, itemKeyList);
    if (!u.length && !i.length) return;
    let live = true;
    invoke<TftAssets>("get_tft_assets", { units: u, items: i })
      .then((a) => {
        const at = Date.now();
        for (const [k, info] of Object.entries(a.units)) units.set(k, { info, at });
        for (const [k, info] of Object.entries(a.items)) items.set(k, { info, at });
        if (live) setVersion((v) => v + 1);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [key]);
  return {
    unit: (k: string) => units.get(k)?.info,
    item: (k: string) => items.get(k)?.info,
  };
}

/** Units you've marked as needing to be unlocked, by name (lowercase). Saved on this PC. */
const UNLOCK_KEY = "overylay.unlockUnits.v1";

export function loadUnlocks(): Set<string> {
  try {
    const raw = JSON.parse(localStorage.getItem(UNLOCK_KEY) ?? "[]");
    return new Set(Array.isArray(raw) ? raw.filter((x) => typeof x === "string") : []);
  } catch {
    return new Set();
  }
}

export function saveUnlocks(set: Set<string>): void {
  localStorage.setItem(UNLOCK_KEY, JSON.stringify(Array.from(set).sort()));
}

export function unlockKey(name: string): string {
  return plainName(name).toLowerCase();
}

/**
 * Which components to grab on carousels, most needed first: every component of
 * every recommended item in the comp, counted. Ties go to the one the first
 * (main) carry needs. This comes only from the guide, never from your board.
 */
export function carouselPriority(
  compUnits: CompUnit[],
  item: (k: string) => TftItemInfo | undefined,
): { apiName: string; count: number }[] {
  const counts = new Map<string, { count: number; first: number }>();
  let order = 0;
  const sorted = [...compUnits].sort((a, b) => Number(!!b.carry) - Number(!!a.carry));
  for (const u of sorted) {
    for (const k of itemKeys(u)) {
      for (const c of item(k)?.components ?? []) {
        const e = counts.get(c);
        if (e) e.count += 1;
        else counts.set(c, { count: 1, first: order++ });
      }
    }
  }
  return Array.from(counts.entries())
    .sort((a, b) => b[1].count - a[1].count || a[1].first - b[1].first)
    .map(([apiName, e]) => ({ apiName, count: e.count }));
}

/** Short letters for a missing picture ("Infinity Edge" → "IE"). */
export function initials(name: string): string {
  return plainName(name)
    .split(/[\s'.-]+/)
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 3)
    .toUpperCase();
}
