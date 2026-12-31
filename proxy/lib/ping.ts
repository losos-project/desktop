// /ping: PING, answered with PONG, and the count of them (docs/pings.md).
//
// Nothing here reads who asks: no address, no country, no header but the
// token's. Nothing is logged for a ping either.

import { createHash } from "node:crypto";
import type { Core } from "./core.ts";
import type { Counts, Kept } from "./counts.ts";
import { SIGNED, type Signer } from "./signer.ts";

// How many tokens are signed at once. Always as many, so that the number says
// nothing about how many a computer had left.
const TOKENS = 8;

const today = () => new Date().toISOString().slice(0, 10);

function answer(status: number, body: BodyInit, type = "text/plain; charset=utf-8", headers: Record<string, string> = {}): Response {
  return new Response(body, { status, headers: { "content-type": type, "cache-control": "no-store", ...headers } });
}

/** The counts to keep today, for Counts.save. */
export function kept(core: Core): Kept[] {
  return core.counts(today()).split(" ")[0].split(",").map((pair) => pair.split("=") as Kept);
}

// GET /ping: how many pings came this month and today, for any page to show.
export function totals(core: Core, counts: Counts): Response {
  const [month, day] = core.counts(today()).split(" ")[1].split(",").map((key) => counts.size(key));
  return answer(200, JSON.stringify({ month, day }), "application/json", { "access-control-allow-origin": "*" });
}

// The request's body, or null when it is not `length` bytes long. Reading
// stops at the first byte too many.
async function exactly(request: Request, length: number): Promise<Buffer | null> {
  const chunks: Uint8Array[] = [];
  let size = 0;
  const reader = request.body?.getReader();
  while (reader) {
    const { done, value } = await reader.read();
    if (done) break;
    size += value.length;
    if (size > length) {
      await reader.cancel();
      return null;
    }
    chunks.push(value);
  }
  return size === length ? Buffer.concat(chunks) : null;
}

// GET /ping/key: the public half of the key, which the image has as well.
export function publicKey(signer: Signer | undefined): Response {
  return signer ? answer(200, signer.publicKey()) : answer(503, "no key\n");
}

// POST /ping/tokens: sign blinded tokens, one after the other.
export async function tokens(signer: Signer | undefined, request: Request): Promise<Response> {
  if (!signer) return answer(503, "no key to sign with\n");
  const blinded = await exactly(request, TOKENS * SIGNED);
  if (!blinded) return answer(400, `not ${TOKENS} blinded tokens\n`);
  try {
    const each = Array.from({ length: TOKENS }, (_, at) => signer.sign(blinded.subarray(at * SIGNED, (at + 1) * SIGNED)));
    return answer(200, new Uint8Array(Buffer.concat(each)), "application/octet-stream");
  } catch {
    return answer(400, "not blinded tokens\n");
  }
}

// POST /ping: count a PING that carries a token of today's, and say PONG.
//
// It is counted by its signature, which nobody but the computer that sent it
// has seen before, so a token sent twice counts once.
export async function ping(core: Core, counts: Counts, signer: Signer | undefined, request: Request): Promise<Response> {
  const header = request.headers.get("authorization");
  // Systems older than the tokens send an id nobody agreed to. It is neither
  // read nor counted, and they take this for "nothing new".
  if (header === null) return answer(200, "{}", "application/json");
  if (!signer) return answer(503, "no key to check with\n");
  const [verdict, randomizer, signature, message, adds] = core.ping(`${today()}\n${header.replace(/^Bearer /, "")}`).split("\n");
  if (verdict !== "token") return answer(401, `${verdict}\n`);
  if ((await exactly(request, 4))?.toString("latin1") !== "PING") return answer(400, "not a PING\n");
  const bytes = Buffer.from(signature, "base64url");
  if (!signer.signed(Buffer.concat([Buffer.from(randomizer, "base64url"), Buffer.from(message)]), bytes)) {
    return answer(401, "bad signature\n");
  }
  counts.add(adds.split(","), createHash("sha256").update(bytes).digest("hex"));
  return answer(200, "PONG");
}
