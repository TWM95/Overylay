import { newCompId } from "./comps";
import type { Comp, CompStage, CompUnit } from "./types";

/**
 * Share codes: a comp packed into one line of text a friend can paste in.
 *
 * Format: "OVY1-" + base64url(deflate-raw(JSON)). The JSON uses short keys and
 * leaves out empty fields so the code stays short enough for a chat message.
 * Nothing is uploaded anywhere: the whole comp is inside the code.
 */
const PREFIX = "OVY1-";

/** Caps, so a bad or hostile code can't flood the app. */
const MAX_CODE = 20_000;
const MAX_TEXT = 2_000;
const MAX_LIST = 30;

type Packed = {
  n: string;
  d?: "E" | "H";
  p?: string;
  t?: string[];
  /** [name, items, apiName, itemIds, stars, carry] with trailing empties dropped. */
  u?: unknown[][];
  /** [label, level, [[name, apiName?]]] */
  s?: unknown[][];
  o?: string;
};

function trimTail(a: unknown[]): unknown[] {
  const out = [...a];
  while (out.length > 1) {
    const last = out[out.length - 1];
    if (last == null || last === "" || last === 0 || last === false || (Array.isArray(last) && last.length === 0)) {
      out.pop();
    } else break;
  }
  return out;
}

function pack(comp: Comp): Packed {
  const p: Packed = { n: comp.name };
  if (comp.difficulty === "Easy") p.d = "E";
  if (comp.difficulty === "Hard") p.d = "H";
  if (comp.plan) p.p = comp.plan;
  if (comp.traits.length) p.t = comp.traits;
  if (comp.units.length) {
    p.u = comp.units.map((u) =>
      trimTail([u.name, u.items, u.apiName ?? "", u.itemIds ?? [], u.stars ?? 0, u.carry ? 1 : 0]),
    );
  }
  if (comp.stages?.length) {
    p.s = comp.stages.map((s) => [
      s.label,
      s.level ?? 0,
      s.units.map((x) => (x.apiName ? [x.name, x.apiName] : [x.name])),
    ]);
  }
  if (comp.notes) p.o = comp.notes;
  return p;
}

function str(v: unknown, max = MAX_TEXT): string {
  return typeof v === "string" ? v.slice(0, max) : "";
}

function strList(v: unknown): string[] {
  return Array.isArray(v) ? v.slice(0, MAX_LIST).map((x) => str(x, 200)).filter(Boolean) : [];
}

function list(v: unknown): unknown[] {
  return Array.isArray(v) ? v.slice(0, MAX_LIST) : [];
}

function unpack(p: unknown): Comp | null {
  if (!p || typeof p !== "object") return null;
  const o = p as Record<string, unknown>;
  const name = str(o.n, 200).trim();
  if (!name) return null;
  const units: CompUnit[] = list(o.u)
    .filter(Array.isArray)
    .map((raw) => {
      const r = raw as unknown[];
      const unit: CompUnit = { name: str(r[0], 200), items: strList(r[1]) };
      const apiName = str(r[2], 200);
      if (apiName) unit.apiName = apiName;
      const itemIds = strList(r[3]);
      if (itemIds.length) unit.itemIds = itemIds;
      if (r[4] === 2 || r[4] === 3) unit.stars = r[4];
      if (r[5]) unit.carry = true;
      return unit;
    })
    .filter((u) => u.name);
  const stages: CompStage[] = list(o.s)
    .filter(Array.isArray)
    .map((raw) => {
      const r = raw as unknown[];
      const level = typeof r[1] === "number" && r[1] > 0 && r[1] <= 10 ? Math.round(r[1]) : null;
      return {
        label: str(r[0], 40),
        level,
        units: list(r[2])
          .filter(Array.isArray)
          .map((x) => {
            const pair = x as unknown[];
            const apiName = str(pair[1], 200);
            return apiName ? { name: str(pair[0], 200), apiName } : { name: str(pair[0], 200) };
          })
          .filter((x) => x.name),
      };
    })
    .filter((s) => s.label);
  const comp: Comp = {
    id: newCompId(),
    name,
    difficulty: o.d === "E" ? "Easy" : o.d === "H" ? "Hard" : "Medium",
    plan: str(o.p, 300),
    traits: strList(o.t),
    units,
    notes: str(o.o),
  };
  if (stages.length) comp.stages = stages;
  return comp;
}

function toBase64Url(bytes: Uint8Array): string {
  let bin = "";
  for (const b of bytes) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Url(text: string): Uint8Array {
  const b64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const bin = atob(b64 + "=".repeat((4 - (b64.length % 4)) % 4));
  return Uint8Array.from(bin, (c) => c.charCodeAt(0));
}

/** Most a code may unpack to. A real comp is a few KB; this stops a tiny "zip bomb" code. */
const MAX_UNPACKED = 256 * 1024;

async function pipe(
  bytes: Uint8Array,
  stream: CompressionStream | DecompressionStream,
  max = Infinity,
): Promise<Uint8Array> {
  const reader = new Blob([bytes as BlobPart]).stream().pipeThrough(stream).getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > max) {
      await reader.cancel();
      throw new Error("Unpacked code is too big.");
    }
    chunks.push(value);
  }
  const out = new Uint8Array(size);
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.length;
  }
  return out;
}

/** Turns a comp into a share code. */
export async function encodeComp(comp: Comp): Promise<string> {
  const json = new TextEncoder().encode(JSON.stringify(pack(comp)));
  return PREFIX + toBase64Url(await pipe(json, new CompressionStream("deflate-raw")));
}

/**
 * Reads a share code back into a comp with a fresh id. Text around the code
 * (say, a whole chat message) is ignored.
 * Throws an Error with a friendly message when the code doesn't work.
 */
export async function decodeComp(text: string): Promise<Comp> {
  const match = text.match(/OVY1-([A-Za-z0-9_-]+)/);
  if (!match) throw new Error("That doesn't look like an Overylay comp code. It should start with OVY1-.");
  const body = match[1];
  if (body.length > MAX_CODE) throw new Error("That code is too long to be a comp.");
  let comp: Comp | null = null;
  try {
    const bytes = await pipe(fromBase64Url(body), new DecompressionStream("deflate-raw"), MAX_UNPACKED);
    comp = unpack(JSON.parse(new TextDecoder().decode(bytes)));
  } catch {
    comp = null;
  }
  if (!comp) throw new Error("That code is incomplete or broken. Ask your friend to copy it again.");
  return comp;
}

/** Copies text to the clipboard. Returns false if the app wasn't allowed to. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    return false;
  }
}
