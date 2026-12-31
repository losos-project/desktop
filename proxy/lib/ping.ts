// /ping: counting how many PCs use LosOS, and the policy that follows from
// it (docs/choice-screens.md).

import type { Core } from "./core.ts";
import type { Counts, Kept } from "./counts.ts";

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

// POST /ping: answered, and counted for nobody: the systems that send it
// never asked the person first. They get the policy they expect, with both
// screens off, since an error would show them a failed service every day.
export async function ping(core: Core, request: Request): Promise<Response> {
  const body = await bounded(request, PING_MAX);
  if (body === null) return json(413, '{"error":"too long"}');
  return json(200, core.policy("off\nother\n\n\n0\n0"));
}
