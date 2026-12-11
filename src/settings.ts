/** The champ select helper's "Get items from OP.GG" switch. Shared by both windows. */
const ONLINE_KEY = "overylay.onlineBuilds.v1";

export function loadOnline(): boolean {
  return localStorage.getItem(ONLINE_KEY) !== "off";
}

export function saveOnline(on: boolean) {
  localStorage.setItem(ONLINE_KEY, on ? "on" : "off");
}

/** "Import items automatically when I lock in". Off unless you turn it on. */
const AUTO_ITEMS_KEY = "overylay.autoImportItems.v1";

export function loadAutoImportItems(): boolean {
  return localStorage.getItem(AUTO_ITEMS_KEY) === "on";
}

export function saveAutoImportItems(on: boolean) {
  localStorage.setItem(AUTO_ITEMS_KEY, on ? "on" : "off");
}
