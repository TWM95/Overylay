import { invoke } from "@tauri-apps/api/core";
import type { TftRecipes, TftTiers } from "./types";

const SHOW_KEY = "overylay.overlayRecipes.v1";

/** Whether the item recipe card is shown on the overlay. Off until you turn it on. */
export function loadShowRecipes(): boolean {
  return localStorage.getItem(SHOW_KEY) === "1";
}

export function saveShowRecipes(show: boolean): void {
  if (show) localStorage.setItem(SHOW_KEY, "1");
  else localStorage.removeItem(SHOW_KEY);
}

/** Recipes from the app (saved copy if recent). `refresh` checks Community Dragon now. */
export function fetchRecipes(refresh = false): Promise<TftRecipes> {
  return invoke<TftRecipes>("get_tft_recipes", { refresh });
}

/** Key for a pair of components, in either order. */
export function pairKey(a: string, b: string): string {
  return a < b ? `${a}|${b}` : `${b}|${a}`;
}

/** Item tiers and augments from the app (saved copy if recent). `refresh` checks OP.GG now. */
export function fetchTiers(refresh = false): Promise<TftTiers> {
  return invoke<TftTiers>("get_tft_tiers", { refresh });
}
