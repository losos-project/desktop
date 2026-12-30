// /ping: counting how many PCs use LosOS, and the policy that follows from
// it (docs/choice-screens.md).

import type { Core } from "./core.ts";
import type { Counts, Kept } from "./counts.ts";
import type { Env } from "./env.ts";

// A ping body is two short lines; anything much longer is not one.
const PING_MAX = 512;

const today = () => new Date().toISOString().slice(0, 10);

function json(status: number, body: string, headers: Record<string, string> = {}): Response {
  return new Response(body, {
    status,
    headers: { "content-type": "application/json", "cache-control": "no-store", ...headers },
  });
}

/** The counts to keep today, for Counts.save. */
export function kept(core: Core): Kept[] {
  return core.counts(today()).split(" ")[0].split(",").map((pair) => pair.split("=") as Kept);
}

// GET /ping: how many people used LosOS this month and today, for any page to
// show. Totals only: not the EU's, nor anything about one person.
export function totals(core: Core, counts: Counts): Response {
  const [month, day] = core.counts(today()).split(" ")[1].split(",").map((key) => counts.size(key));
  return json(200, JSON.stringify({ month, day }), { "access-control-allow-origin": "*" });
}

// The request's body as text, or null when it is longer than `max` bytes:
// declared so, or found so while reading, which stops at once.
async function bounded(request: Request, max: number): Promise<string | null> {
  const declared = Number(request.headers.get("content-length") || 0);
  if (declared > max || !request.body) return declared > max ? null : "";
  const reader = request.body.getReader();
  const chunks: Uint8Array[] = [];
  let size = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > max) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
  const all = new Uint8Array(size);
  let at = 0;
  for (const chunk of chunks) {
    all.set(chunk, at);
    at += chunk.length;
  }
  return new TextDecoder().decode(all);
}

// `id` keyed with the proxy's secret, when it has one: HyperLogLog hashes
// with a public function, so an id could otherwise be chosen to count as
// many; chosen through a key no one has, it cannot.
async function keyed(secret: string | undefined, id: string): Promise<string> {
  if (!secret) return id;
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const mac = new Uint8Array(await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(id)));
  return Array.from(mac, (b) => b.toString(16).padStart(2, "0")).join("");
}

// POST /ping: count the id, then answer with the policy. No address, header or
// timestamp of the request is kept, only the HyperLogLogs, from which no id
// can be read back.
export async function ping(core: Core, env: Env, counts: Counts, request: Request): Promise<Response> {
  const body = await bounded(request, PING_MAX);
  if (body === null) return json(413, '{"error":"too long"}');
  // Cloudflare, in front of every Render service, names the request's
  // country. Only the code goes on, to decide whether the EU's rules apply;
  // the address does not.
  const country = request.headers.get("cf-ipcountry") || "";
  if (!country) console.warn("a ping without cf-ipcountry: it counts as from outside the EU");
  const verdict = core.ping(`${today()}\n${country}\n${body}`);
  if (!verdict.startsWith("count ")) {
    return json(400, JSON.stringify({ error: verdict.slice("bad ".length) }));
  }
  const [, plainId, region, adds, reads] = verdict.split(" ");
  const id = await keyed(env.PING_KEY, plainId);

  counts.add(adds.split(","), id);
  const [month, lastMonth, day, yesterday] = reads.split(",").map((key) => counts.size(key));
  // The month and the day that just started have barely been counted, so each
  // size is the larger of it and the one before.
  const [monthly, daily] = [String(Math.max(month, lastMonth)), String(Math.max(day, yesterday))];
  // Only the log has the EU's counts.
  console.log(`active EU users: ${monthly} in a month, ${daily} in a day`);
  const settings = [env.CHOICE_SCREENS || "auto", region, env.CHOICE_SCREENS_AT || "", env.CHOICE_SCREENS_DAILY_AT || ""];
  return json(200, core.policy([...settings, monthly, daily].join("\n")));
}
