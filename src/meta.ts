import { invoke } from "@tauri-apps/api/core";
import type { Comp, MetaComp, MetaComps } from "./types";

/** Top comps from OP.GG, kept by the app for an hour. `refresh` asks OP.GG now. */
export function fetchMetaComps(refresh = false): Promise<MetaComps> {
  return invoke<MetaComps>("get_tft_meta_comps", { refresh });
}

/** Saved copies of meta comps use this id, so copying again updates the same comp. */
export function metaCompId(meta: MetaComp): string {
  return `opgg-${meta.id}`;
}

export function rollPlan(meta: MetaComp): string {
  const lvl = meta.rollLevel;
  if (!lvl) return "Level up and roll for your carries";
  return lvl >= 8 ? `Level to ${lvl}, then roll` : `Reroll comp: slow roll at level ${lvl}`;
}

/**
 * A static copy of a meta comp in the app's own comp format, for "My comps"
 * and the overlay. No stats go in it: the overlay only shows the guide.
 */
export function metaToComp(meta: MetaComp, fetchedAt: number): Comp {
  const date = new Date((fetchedAt || Date.now() / 1000) * 1000).toLocaleDateString(undefined, {
    dateStyle: "medium",
  });
  return {
    id: metaCompId(meta),
    name: meta.name,
    difficulty: meta.difficulty ?? "Medium",
    plan: rollPlan(meta),
    traits: meta.traits.map((t) => `${t.name} ${t.count}`),
    units: meta.units.map((u) => ({
      name: u.name,
      items: u.items,
      apiName: u.apiName,
      itemIds: u.itemIds,
      stars: u.stars,
      carry: u.carry,
    })),
    stages: meta.stages.map((s) => ({
      label: s.label,
      level: s.level,
      units: s.units.map((name, i) => ({ name, apiName: s.unitIds[i] })),
    })),
    notes: `Copied from OP.GG meta comps on ${date}. Edit it however you like.`,
  };
}

export function percent(rate: number | null): string {
  return rate == null ? "–" : `${Math.round(rate * 1000) / 10}%`;
}
