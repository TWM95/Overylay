// Checks whether the League client's own match history includes augments, and
// saves your recent TFT and ARAM: Mayhem games so the tier prototype can run on
// them. No Riot API key needed: it only talks to the League client on this PC.
//
//   npm run fetch-cert            (once, if src-tauri/certs/riotgames.pem is missing)
//   node scripts/probe-augments.mjs [count]
//
// Open the League client and sign in first. It reads only; it changes nothing.
// Games are saved to augment-probe/tft and augment-probe/mayhem (git ignores
// them), then try:
//   cd src-tauri
//   cargo run --example augment_tiers -- ../augment-probe/tft tft --min-games 3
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

function credentials() {
  // The client's command line has the port and password, same as the app reads.
  try {
    const cmd = execFileSync(
      "powershell",
      [
        "-NoProfile",
        "-Command",
        "(Get-CimInstance Win32_Process -Filter \"name='LeagueClientUx.exe'\").CommandLine",
      ],
      { encoding: "utf8" },
    );
    const port = cmd.match(/--app-port=(\d+)/)?.[1];
    const password = cmd.match(/--remoting-auth-token=([\w-]+)/)?.[1];
    if (port && password) return { port, password };
  } catch {}
  for (const p of ["C:/Riot Games/League of Legends/lockfile"]) {
    if (existsSync(p)) {
      const [, , port, password] = readFileSync(p, "utf8").trim().split(":");
      return { port, password };
    }
  }
  console.error("Couldn't find the League client. Open it, sign in, and try again.");
  process.exit(1);
}

const { port, password } = credentials();
const auth = "Basic " + Buffer.from(`riot:${password}`).toString("base64");

function get(path) {
  return new Promise((resolve, reject) => {
    const req = request(
      // Riot's certificate is issued to "rclient", so check it against that name.
      { host: "127.0.0.1", port, path, ca, servername: "rclient", checkServerIdentity: () => undefined, headers: { Authorization: auth, Accept: "application/json" } },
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

const me = await get("/lol-summoner/v1/current-summoner");
const puuid = me.puuid;

// --- TFT -----------------------------------------------------------------
say("== TFT ==");
const tft = await get(`/lol-match-history/v1/products/tft/${puuid}/matches?begin=0&count=${count}`);
const tftGames = tft?.games ?? [];
await mkdir(new URL("tft/", out), { recursive: true });
let tftRows = 0;
let tftRowsWithAugments = 0;
const tftAugmentKeys = new Set();
for (const entry of tftGames) {
  const game = entry.json ?? entry;
  const id = entry.metadata?.match_id ?? game.game_id ?? Math.random().toString(36).slice(2);
  for (const p of game.participants ?? []) {
    tftRows++;
    for (const k of Object.keys(p)) if (/augment/i.test(k)) tftAugmentKeys.add(k);
    if (Array.isArray(p.augments) && p.augments.length) tftRowsWithAugments++;
  }
  await writeFile(new URL(`tft/${id}.json`, out), JSON.stringify(entry, null, 1));
}
say(`${tftGames.length} TFT games, ${tftRows} player rows (whole lobby: ${tftGames.length ? (tftRows / tftGames.length).toFixed(1) : 0} per game)`);
say(`augment fields seen: ${[...tftAugmentKeys].join(", ") || "none"}`);
say(`rows with augments filled: ${tftRowsWithAugments} of ${tftRows}`);
const sample = tftGames[0]?.json?.participants?.find((p) => p.puuid === puuid);
if (sample) say(`your row in the newest game has these fields: ${Object.keys(sample).join(", ")}`);

// --- ARAM: Mayhem ----------------------------------------------------------
say("\n== League (looking for ARAM: Mayhem) ==");
const lol = await get(`/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=${Math.max(count, 50) - 1}`);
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
    full = await get(`/lol-match-history/v1/games/${g.gameId}`);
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
