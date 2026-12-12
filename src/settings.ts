/** The champ select helper's "Get items from OP.GG" switch. Shared by both windows. */
const ONLINE_KEY = "overylay.onlineBuilds.v1";

export function loadOnline(): boolean {
  return localStorage.getItem(ONLINE_KEY) !== "off";
}

export function saveOnline(on: boolean) {
  localStorage.setItem(ONLINE_KEY, on ? "on" : "off");
}

/**
 * "Import items automatically when I lock in". On unless you turn it off.
 * v1 of this key defaulted to off, so it's ignored: everyone starts with it on again.
 */
const AUTO_ITEMS_KEY = "overylay.autoImportItems.v2";

export function loadAutoImportItems(): boolean {
  return localStorage.getItem(AUTO_ITEMS_KEY) !== "off";
}

export function saveAutoImportItems(on: boolean) {
  localStorage.setItem(AUTO_ITEMS_KEY, on ? "on" : "off");
}

/** "Import runes automatically when I lock in". On unless you turn it off. */
const AUTO_RUNES_KEY = "overylay.autoImportRunes.v1";

export function loadAutoImportRunes(): boolean {
  return localStorage.getItem(AUTO_RUNES_KEY) !== "off";
}

export function saveAutoImportRunes(on: boolean) {
  localStorage.setItem(AUTO_RUNES_KEY, on ? "on" : "off");
}
