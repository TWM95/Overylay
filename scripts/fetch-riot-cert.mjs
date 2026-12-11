// Downloads Riot's root certificate for the local League client APIs.
// Source: https://developer.riotgames.com/docs/lol (Game Client API section).
import { mkdir, writeFile } from "node:fs/promises";

const URL = "https://static.developer.riotgames.com/docs/lol/riotgames.pem";
const OUT = new globalThis.URL("../src-tauri/certs/riotgames.pem", import.meta.url);

const res = await fetch(URL);
if (!res.ok) throw new Error(`Download failed: HTTP ${res.status}`);
const pem = await res.text();
if (!pem.includes("BEGIN CERTIFICATE")) throw new Error("Response is not a PEM certificate");
await mkdir(new globalThis.URL(".", OUT), { recursive: true });
await writeFile(OUT, pem);
console.log("Saved src-tauri/certs/riotgames.pem");
