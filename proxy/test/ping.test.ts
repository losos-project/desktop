// The pings' half of the handler, over counts in memory.
import { test } from "node:test";
import assert from "node:assert/strict";
import { Counts } from "../lib/counts.ts";
import { handler, type Handler } from "../lib/handler.ts";
import { core, env, get, registry, type Logged } from "./fakes.ts";
import { signer, wanted } from "./tokens.ts";

const day = (from = 0) => new Date(Date.now() + from * 86_400_000).toISOString().slice(0, 10);
const signing = (fetches = registry(), counts = new Counts()) => handler(core, env, fetches, counts, signer);

const post = (h: Handler, path: string, body: BodyInit, headers: Record<string, string> = {}) =>
  h(new Request(`https://cache.example/${path}`, { method: "POST", body, headers }));
const ping = (h: Handler, token: string, body = "PING") => post(h, "ping", body, { authorization: `Bearer ${token}` });

// Eight tokens for `date`, signed by the service.
async function tokens(h: Handler, date = day()): Promise<string[]> {
  const asked = Array.from({ length: 8 }, () => wanted(date));
  const response = await post(h, "ping/tokens", new Uint8Array(Buffer.concat(asked.map(({ blinded }) => blinded))));
  assert.equal(response.status, 200);
  const signed = new Uint8Array(await response.arrayBuffer());
  return asked.map(({ token }, at) => token(signed.subarray(at * 256, (at + 1) * 256)));
}

const seen = async (h: Handler) => (await get(h, "ping")).json();

test("PING with a token is answered with PONG, counted once, and asks no one else", async () => {
  const log: Logged[] = [];
  const h = signing(registry(log));
  const [first, second] = await tokens(h);
  for (const token of [first, second, first]) {
    const response = await ping(h, token);
    assert.deepEqual([response.status, await response.text()], [200, "PONG"]);
    assert.equal(response.headers.get("cache-control"), "no-store");
  }
  assert.deepEqual(await seen(h), { month: 2, day: 2 });
  assert.equal(log.length, 0);
});

test("no other token counts", async () => {
  const h = signing();
  const [good] = await tokens(h);
  const [date, randomizer, signature] = good.split(".");
  const [tomorrow] = await tokens(h, day(1));
  const swapped = [date, tomorrow.split(".")[1], signature].join(".");
  const renamed = [date, ...tomorrow.split(".").slice(1)].join(".");
  const forged = [date, randomizer, "A".repeat(342)].join(".");
  for (const token of ["", "x", tomorrow, swapped, renamed, forged]) {
    assert.equal((await ping(h, token)).status, 401, token);
  }
  for (const body of ["", "PINGS", "x".repeat(5000)]) assert.equal((await ping(h, good, body)).status, 400);
  assert.deepEqual(await seen(h), { month: 0, day: 0 });
});

test("an older system's id is not counted, whatever it says", async () => {
  const counts = new Counts();
  counts.add = () => assert.fail("counted");
  const h = signing(registry(), counts);
  const response = await post(h, "ping", `id=${"a".repeat(64)}\narch=x86_64\n`, { "cf-ipcountry": "SK" });
  assert.deepEqual([response.status, await response.json()], [200, {}]);
});

test("only eight blinded tokens are signed", async () => {
  const h = signing();
  for (const size of [0, 256, 2047, 2049]) {
    assert.equal((await post(h, "ping/tokens", new Uint8Array(size))).status, 400, `${size}`);
  }
  // Numbers past the key's.
  assert.equal((await post(h, "ping/tokens", new Uint8Array(2048).fill(255))).status, 400);
  assert.equal((await get(h, "ping/tokens")).status, 404);
});

test("without a key nothing is signed or counted", async () => {
  const [token] = await tokens(signing());
  const h = handler(core, env, registry());
  assert.equal((await post(h, "ping/tokens", new Uint8Array(2048))).status, 503);
  assert.equal((await ping(h, token)).status, 503);
  assert.equal((await get(h, "ping/key")).status, 503);
});

test("anyone can read the totals, from any page, and reading counts nothing", async () => {
  const h = signing();
  await ping(h, (await tokens(h))[0]);
  for (let time = 0; time < 2; time += 1) {
    const response = await get(h, "ping");
    assert.equal(response.headers.get("access-control-allow-origin"), "*");
    assert.equal(response.headers.get("cache-control"), "no-store");
    assert.deepEqual(await response.json(), { month: 1, day: 1 });
  }
  assert.equal((await h(new Request("https://cache.example/ping", { method: "PUT" }))).status, 405);
});
