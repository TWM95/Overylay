// Used by .github/workflows/release.yml only. Writes the release version and the
// updater's public key into src-tauri/tauri.conf.json on the build machine.
// Nothing here is committed back to the repo.
import { readFile, writeFile } from "node:fs/promises";

const version = (process.env.RELEASE_VERSION ?? "").trim().replace(/^v/, "");
const pubkey = (process.env.UPDATER_PUBKEY ?? "").trim();

if (!/^\d+\.\d+\.\d+$/.test(version)) {
  throw new Error(`Version must look like 0.2.0 (three numbers with dots), got "${version}"`);
}
if (!pubkey) {
  throw new Error("The TAURI_UPDATER_PUBKEY repository variable is empty. See RELEASING.md, step 1.");
}

const file = new URL("../src-tauri/tauri.conf.json", import.meta.url);
const conf = JSON.parse(await readFile(file, "utf8"));
conf.version = version;
conf.plugins.updater.pubkey = pubkey;
await writeFile(file, JSON.stringify(conf, null, 2) + "\n");
console.log(`Prepared Overylay ${version} with update signing key.`);
