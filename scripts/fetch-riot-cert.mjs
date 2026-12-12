// Downloads Riot's root certificate for the local League client APIs.
// Source: https://developer.riotgames.com/docs/lol (Game Client API section).
//
// The app trusts only this certificate when it talks to the League client, so the
// download must be exactly Riot's "LoL Game Engineering Certificate Authority"
// (valid 2013 to 2043). If the fingerprint doesn't match, the build stops.
import { X509Certificate } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";

const URL = "https://static.developer.riotgames.com/docs/lol/riotgames.pem";
const OUT = new globalThis.URL("../src-tauri/certs/riotgames.pem", import.meta.url);
const SHA256 =
  "CA:8C:9D:32:5B:4C:DC:46:4C:6C:94:A5:85:C8:5E:91:EC:23:D4:0B:A5:BF:3A:E2:82:2B:95:1A:4A:50:4E:A3";

const res = await fetch(URL);
if (!res.ok) throw new Error(`Download failed: HTTP ${res.status}`);
const pem = await res.text();
const count = pem.match(/-----BEGIN CERTIFICATE-----/g)?.length ?? 0;
if (count !== 1) throw new Error(`Expected one certificate, got ${count}`);
const got = new X509Certificate(pem).fingerprint256;
if (got !== SHA256) {
  throw new Error(`Riot certificate fingerprint changed.\n  expected ${SHA256}\n  got      ${got}`);
}
await mkdir(new globalThis.URL(".", OUT), { recursive: true });
await writeFile(OUT, pem);
console.log("Saved src-tauri/certs/riotgames.pem (fingerprint checked)");
