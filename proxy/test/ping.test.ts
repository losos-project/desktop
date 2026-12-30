// The active-user count's half of the handler, over counts in memory.
import { test } from "node:test";
import assert from "node:assert/strict";
import { Counts } from "../lib/counts.ts";
import { handler, type Handler } from "../lib/handler.ts";
import { ID, core, env, get, registry, type Logged } from "./fakes.ts";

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

test("a ping is answered without asking anyone else", async () => {
  const log: Logged[] = [];
  const response = await post(handler(core, env, registry(log)), `id=${ID}\narch=x86_64\n`);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.deepEqual(await response.json(), OFF("eu"));
  assert.equal(log.length, 0);
});

test("EU users are counted once each and turn the screens on in the EEA at the threshold", async () => {
  const counts = new Counts();
  const h = handler(core, { ...env, CHOICE_SCREENS_AT: "2" }, registry(), counts);
  const month = new Date().toISOString().slice(0, 7);
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "DE")).json(), OFF("eu"));
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "DE")).json(), OFF("eu"));
  // Outside the EU: counted in the total, not towards the threshold.
  assert.deepEqual(await (await post(h, `id=${"e".repeat(64)}\narch=x86_64`, "US")).json(), OFF("other"));
  assert.deepEqual(await (await post(h, `id=${"f".repeat(64)}\narch=x86_64`, "FR")).json(), ON("eu"));
  assert.deepEqual(await (await post(h, `id=${"d".repeat(64)}\narch=x86_64`, "NO")).json(), ON("eea"));
  assert.deepEqual(await (await post(h, `id=${"c".repeat(64)}\narch=x86_64`, "CH")).json(), OFF("other"));
  assert.equal(counts.size(`actives:${month}`), 5);
  assert.equal(counts.size(`actives:${month}:eu`), 2);
  assert.equal(counts.size(`actives:${month}:x86_64`), 5);
});

test("daily EU pings past their own threshold turn the screens on too", async () => {
  const counts = new Counts();
  const h = handler(core, { ...env, CHOICE_SCREENS_DAILY_AT: "2" }, registry(), counts);
  const day = new Date().toISOString().slice(0, 10);
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "IT")).json(), OFF("eu"));
  assert.deepEqual(await (await post(h, `id=${ID}\narch=x86_64`, "IT")).json(), OFF("eu"));
  assert.deepEqual(await (await post(h, `id=${"f".repeat(64)}\narch=x86_64`, "PL")).json(), ON("eu"));
  assert.equal(counts.size(`actives:${day}:eu`), 2);
});

test("the screens can be forced either way", async () => {
  const forced = handler(core, { ...env, CHOICE_SCREENS: "on" }, registry());
  assert.deepEqual(await (await post(forced, `id=${ID}\narch=x86_64`, "")).json(), ON("other"));
  const counts = new Counts();
  const off = handler(core, { ...env, CHOICE_SCREENS: "off", CHOICE_SCREENS_AT: "1" }, registry(), counts);
  assert.deepEqual(await (await post(off, `id=${ID}\narch=x86_64`)).json(), OFF("eu"));
});

test("a malformed ping is refused and not counted", async () => {
  const h = handler(core, env, registry());
  for (const body of [`id=${ID}`, `id=${ID.toUpperCase()}\narch=x86_64`, `id=x\narch=x86_64`, "x".repeat(600)]) {
    assert.ok([400, 413].includes((await post(h, body)).status), body);
  }
  assert.deepEqual(await (await get(h, "ping")).json(), { month: 0, day: 0 });
});

test("anyone can read the totals, from any page, and reading counts nothing", async () => {
  const h = handler(core, env, registry());
  await post(h, `id=${ID}\narch=x86_64`, "DE");
  await post(h, `id=${"e".repeat(64)}\narch=x86_64`, "US");
  for (let time = 0; time < 2; time += 1) {
    const response = await get(h, "ping");
    assert.equal(response.headers.get("access-control-allow-origin"), "*");
    assert.equal(response.headers.get("cache-control"), "no-store");
    assert.deepEqual(await response.json(), { month: 2, day: 2 });
  }
  assert.equal((await h(new Request("https://cache.example/ping", { method: "PUT" }))).status, 405);
});
