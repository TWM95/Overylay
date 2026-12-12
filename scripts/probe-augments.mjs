// Checks whether the League client's own match history includes augments, and
// saves your recent TFT and ARAM: Mayhem games so the tier prototype can run on
// them. No Riot API key needed: it only talks to the League client on this PC.
//
//   npm run fetch-cert            (once, if src-tauri/certs/riotgames.pem is missing)
//   node scripts/probe-augments.mjs [count]
//
// Open the League client and sign in first. It reads only; it changes nothing.
// Works with the League client, the standalone TFT client, or both open.
// Games are saved to augment-probe/tft-<program name> and augment-probe/mayhem (git ignores
// them), then try:
//   cd src-tauri
//   cargo run --example augment_tiers -- ../augment-probe/tft-LeagueClientUxexe tft --min-games 3
//   cargo run --example augment_tiers -- ../augment-probe/mayhem mayhem --min-games 3
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";
import { mkdir, writeFile } from "node:fs/promises";
import { request } from "node:https";

const MAYHEM_QUEUE = 2400; // reported by community projects; the report below double-checks it
const count = Number(process.argv[2]) || 20;
const root = new URL("../", import.meta.url);
const certPath = new URL("src-tauri/certs/riotgames.pem", root);
if (!existsSync(certPath)) {
  console.error("Missing src-tauri/certs/riotgames.pem. Run `npm run fetch-cert` first.");
  process.exit(1);
}
const ca = readFileSync(certPath);

// Every Riot program that exposes a local API: the League client, and the
// standalone TFT client (Nov 2026) if it has one. Found by their command lines.
function clients() {
  const found = [];
  try {
    const json = execFileSync(
      "powershell",
      [
        "-NoProfile",
        "-Command",
        "Get-CimInstance Win32_Process | Where-Object { $_.CommandLine -like '*--remoting-auth-token=*' } | Select-Object Name,CommandLine | ConvertTo-Json",
      ],
      { encoding: "utf8" },
    );
    const rows = [].concat(JSON.parse(json || "[]"));
    for (const r of rows) {
      const port = r.CommandLine.match(/--app-port=(\d+)/)?.[1];
      const password = r.CommandLine.match(/--remoting-auth-token=([\w-]+)/)?.[1];
      if (port && password && !found.some((c) => c.port === port)) found.push({ name: r.Name, port, password });
    }
  } catch {}
  const lockfile = "C:/Riot Games/League of Legends/lockfile";
  if (!found.length && existsSync(lockfile)) {
    const [, , port, password] = readFileSync(lockfile, "utf8").trim().split(":");
    found.push({ name: "League lockfile", port, password });
  }
  if (!found.length) {
    console.error("Couldn't find the League or TFT client. Open one, sign in, and try again.");
    process.exit(1);
  }
  return found;
}

function get(client, path) {
  const auth = "Basic " + Buffer.from(`riot:${client.password}`).toString("base64");
  return new Promise((resolve, reject) => {
    const req = request(
      // Riot's certificate is issued to "rclient", so the host name isn't checked;
      // the certificate itself must still be Riot's.
      { host: "127.0.0.1", port: client.port, path, ca, servername: "rclient", checkServerIdentity: () => undefined, headers: { Authorization: auth, Accept: "application/json" } },
      (res) => {
        let body = "";
        res.on("data", (c) => (body += c));
        res.on("end", () =>
          res.statusCode < 300 ? resolve(JSON.parse(body || "null")) : reject(new Error(`${path}: HTTP ${res.statusCode}`)),
        );
      },
    );
    req.on("error", reject);
    req.end();
  });
}

const out = new URL("augment-probe/", root);
const report = [];
const say = (line) => {
  console.log(line);
  report.push(line);
};

const found = clients();
say(`Riot programs with a local API: ${found.map((c) => `${c.name} (port ${c.port})`).join(", ")}`);
let league = null;

for (const client of found) {
  say(`\n== TFT, from ${client.name} ==`);
  let puuid;
  try {
    puuid = (await get(client, "/lol-summoner/v1/current-summoner")).puuid;
    league ??= { client, puuid };
  } catch (e) {
    say(`no League-style summoner endpoint (${e.message}); trying the TFT history anyway`);
    try {
      puuid = (await get(client, "/riot-client-auth/v1/userinfo"))?.sub;
    } catch {}
  }
  let tft;
  try {
    tft = await get(client, `/lol-match-history/v1/products/tft/${puuid}/matches?begin=0&count=${count}`);
  } catch (e) {
    say(`no TFT match history here (${e.message})`);
    continue;
  }
  const tftGames = tft?.games ?? [];
  const folder = `tft-${client.name.replace(/\W+/g, "")}/`;
  await mkdir(new URL(folder, out), { recursive: true });
  let tftRows = 0;
  let tftRowsWithAugments = 0;
  const tftAugmentKeys = new Set();
  const sets = {};
  let newest = 0;
  for (const entry of tftGames) {
    const game = entry.json ?? entry;
    const id = entry.metadata?.match_id ?? game.game_id ?? Math.random().toString(36).slice(2);
    sets[game.tft_set_number] = (sets[game.tft_set_number] ?? 0) + 1;
    newest = Math.max(newest, game.game_datetime ?? 0);
    for (const k of Object.keys(game)) if (/augment/i.test(k)) tftAugmentKeys.add(`game.${k}`);
    for (const p of game.participants ?? []) {
      tftRows++;
      for (const k of Object.keys(p)) if (/augment/i.test(k)) tftAugmentKeys.add(k);
      if (Array.isArray(p.augments) && p.augments.length) tftRowsWithAugments++;
    }
    await writeFile(new URL(`${folder}${id}.json`, out), JSON.stringify(entry, null, 1));
  }
  say(`${tftGames.length} TFT games, ${tftRows} player rows (whole lobby: ${tftGames.length ? (tftRows / tftGames.length).toFixed(1) : 0} per game)`);
  say(`sets: ${JSON.stringify(sets)}, newest game: ${newest ? new Date(newest).toISOString().slice(0, 10) : "?"}`);
  say(`augment fields seen: ${[...tftAugmentKeys].join(", ") || "none"}`);
  say(`rows with augments filled: ${tftRowsWithAugments} of ${tftRows}`);
  const sample = tftGames[0]?.json?.participants?.find((p) => p.puuid === puuid);
  if (sample) say(`your row in the newest game has these fields: ${Object.keys(sample).join(", ")}`);
}

// --- ARAM: Mayhem ----------------------------------------------------------
say("\n== League (looking for ARAM: Mayhem) ==");
if (!league) {
  say("League client not open, skipping Mayhem.");
  await writeFile(new URL("report.txt", out), report.join("\n") + "\n");
  process.exit(0);
}
const lol = await get(league.client, `/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=${Math.max(count, 50) - 1}`);
const lolGames = lol?.games?.games ?? [];
const queues = {};
for (const g of lolGames) queues[`${g.queueId} ${g.gameMode}`] = (queues[`${g.queueId} ${g.gameMode}`] ?? 0) + 1;
say(`queues in your last ${lolGames.length} League games: ${JSON.stringify(queues)}`);
const mayhemList = lolGames.filter((g) => g.queueId === MAYHEM_QUEUE || /mayhem|kiwi/i.test(g.gameMode ?? ""));
say(`Mayhem games found: ${mayhemList.length}`);
await mkdir(new URL("mayhem/", out), { recursive: true });
let lolRows = 0;
let lolRowsWithAugments = 0;
const lolAugmentKeys = new Set();
for (const g of mayhemList) {
  // The list has only your own row; the game detail has everyone.
  let full = g;
  try {
    full = await get(league.client, `/lol-match-history/v1/games/${g.gameId}`);
  } catch (e) {
    say(`  game ${g.gameId}: detail not available (${e.message}), using your row only`);
  }
  for (const p of full.participants ?? []) {
    lolRows++;
    const stats = p.stats ?? p;
    for (const k of Object.keys(stats)) if (/augment|subteam/i.test(k)) lolAugmentKeys.add(k);
    if ([1, 2, 3, 4, 5, 6].some((i) => stats[`playerAugment${i}`] > 0)) lolRowsWithAugments++;
  }
  await writeFile(new URL(`mayhem/${g.gameId}.json`, out), JSON.stringify(full, null, 1));
}
say(`player rows: ${lolRows} (${mayhemList.length ? (lolRows / mayhemList.length).toFixed(1) : 0} per game)`);
say(`augment fields seen: ${[...lolAugmentKeys].join(", ") || "none"}`);
say(`rows with augments filled: ${lolRowsWithAugments} of ${lolRows}`);

await writeFile(new URL("report.txt", out), report.join("\n") + "\n");
console.log(`\nSaved games and report.txt to ${out.pathname}`);
