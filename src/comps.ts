import type { Comp } from "./types";

const STORAGE_KEY = "overylay.comps.v1";
const PINNED_KEY = "overylay.pinned.v1";

/**
 * Starter template only. Replace it with comps you like for the current set;
 * nothing here is live meta data.
 */
export const EXAMPLE_COMPS: Comp[] = [
  {
    id: "example",
    name: "Example comp (edit me)",
    difficulty: "Medium",
    plan: "Fast 8, then roll for the 4-costs",
    traits: ["Trait A (4)", "Trait B (2)", "Trait C (2)"],
    units: [
      { name: "Main carry", items: ["Item 1", "Item 2", "Item 3"] },
      { name: "Secondary carry", items: ["Item 1", "Item 2"] },
      { name: "Main tank", items: ["Tank item 1", "Tank item 2"] },
      { name: "Frontline 2", items: [] },
      { name: "Support 1", items: [] },
      { name: "Support 2", items: [] },
      { name: "Flex 1", items: [] },
      { name: "Flex 2", items: [] },
    ],
    notes: "Use the editor to replace this with your own comps.",
  },
];

export function loadComps(): Comp[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return EXAMPLE_COMPS;
    const parsed = JSON.parse(raw);
    return Array.isArray(parsed) ? (parsed as Comp[]) : EXAMPLE_COMPS;
  } catch {
    return EXAMPLE_COMPS;
  }
}

export function saveComps(comps: Comp[]): void {
  localStorage.setItem(STORAGE_KEY, JSON.stringify(comps));
}

export function loadPinnedId(): string | null {
  return localStorage.getItem(PINNED_KEY);
}

export function savePinnedId(id: string | null): void {
  if (id) localStorage.setItem(PINNED_KEY, id);
  else localStorage.removeItem(PINNED_KEY);
}

export function newCompId(): string {
  return crypto.randomUUID();
}
