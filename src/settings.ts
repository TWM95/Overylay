/** The champ select helper's "Get items from OP.GG" switch. Shared by both windows. */
const ONLINE_KEY = "overylay.onlineBuilds.v1";

export function loadOnline(): boolean {
  return localStorage.getItem(ONLINE_KEY) !== "off";
}

export function saveOnline(on: boolean) {
  localStorage.setItem(ONLINE_KEY, on ? "on" : "off");
}
