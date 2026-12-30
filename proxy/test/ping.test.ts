// The active-user count's half of the handler, against a fake store.
import { test } from "node:test";
import assert from "node:assert/strict";
import { handler, type Handler } from "../lib/handler.ts";
import type { Count, Store } from "../lib/store.ts";
import { ID, core, env, get, memory, registry, type Logged } from "./fakes.ts";

const post = (h: Handler, body: string, country = "SK") =>
  h(
    new Request("https://cache.example/ping", {
      method: "POST",
      body,
      headers: country ? { "cf-ipcountry": country } : {},
    }),
  );

const ON = (region: string) => ({ region, choice_screens: { browser: true, search: true } });
const OFF = (region: string) => ({ region, choice_screens: { browser: false, search: false } });

test("a ping with no store is answered, not counted", async () => {
  const log: Logged[] = [];
  const response = await post(handler(core, env, registry(log)), `id=${ID}\narch=x86_64\n`);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.deepEqual(await response.json(), OFF("eu"));
  assert.equal(log.length, 0);
});

test("EU users are counted once each and turn the screens on in the EEA at the threshold", async () => {
  const sets = new Map<string, Set<string>>();
  const h = handler(core, { ...env, CHOICE_SCREENS_AT: "2" }, registry(), memory(sets));
  const month = new Date().toISOString().slice(0, 7);
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "DE")).json(), OFF("eu"));
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "DE")).json(), OFF("eu"));
  // Outside the EU: counted in the total, not towards the threshold.
  assert.deepEqual(await (await post(h, `id=${"e".repeat(64)}\narch=x86_64`, "US")).json(), OFF("other"));
  assert.deepEqual(await (await post(h, `id=${"f".repeat(64)}\narch=x86_64`, "FR")).json(), ON("eu"));
  assert.deepEqual(await (await post(h, `id=${"d".repeat(64)}\narch=x86_64`, "NO")).json(), ON("eea"));
  assert.deepEqual(await (await post(h, `id=${"c".repeat(64)}\narch=x86_64`, "CH")).json(), OFF("other"));
  assert.equal(sets.get(`actives:${month}`)!.size, 5);
  assert.equal(sets.get(`actives:${month}:eu`)!.size, 2);
  assert.equal(sets.get(`actives:${month}:x86_64`)!.size, 5);
});

test("daily EU pings past their own threshold turn the screens on too", async () => {
  const sets = new Map<string, Set<string>>();
  const h = handler(core, { ...env, CHOICE_SCREENS_DAILY_AT: "2" }, registry(), memory(sets));
  const day = new Date().toISOString().slice(0, 10);
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "IT")).json(), OFF("eu"));
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "IT")).json(), OFF("eu"));
  assert.deepEqual(await (await post(h, `id=${"f".repeat(64)}\narch=x86_64`, "PL")).json(), ON("eu"));
  assert.equal(sets.get(`actives:${day}:eu`)!.size, 2);
});

test("the screens can be forced either way", async () => {
  const forced = handler(core, { ...env, CHOICE_SCREENS: "on" }, registry());
  assert.deepEqual(await (await post(forced, `id=${ID}\narch=x86_64`, "")).json(), ON("other"));
  const sets = new Map<string, Set<string>>();
  const off = handler(core, { ...env, CHOICE_SCREENS: "off", CHOICE_SCREENS_AT: "1" }, registry(), memory(sets));
  assert.deepEqual(await (await post(off, `id=${ID}\narch=x86_64`)).json(), OFF("eu"));
});

test("a malformed ping is refused before anything is stored", async () => {
  const log: Count[] = [];
  const h = handler(core, env, registry(), memory(new Map(), log));
  for (const body of [`id=${ID}`, `id=${ID.toUpperCase()}\narch=x86_64`, `id=x\narch=x86_64`, "x".repeat(600)]) {
    assert.ok([400, 413].includes((await post(h, body)).status), body);
  }
  assert.equal((await get(h, "ping")).status, 405);
  assert.equal(log.length, 0);
});

test("a store that is down still gets the client its policy", async () => {
  const down: Store = async () => {
    throw new Error("down");
  };
  const response = await post(handler(core, env, registry(), down), `id=${ID}\narch=x86_64`);
  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), OFF("eu"));
});
