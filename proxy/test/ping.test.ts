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

const OFF = { region: "other", choice_screens: { browser: false, search: false } };

test("a ping is answered without asking anyone else", async () => {
  const log: Logged[] = [];
  const response = await post(handler(core, env, registry(log)), `id=${ID}\narch=x86_64\n`);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("cache-control"), "no-store");
  assert.deepEqual(await response.json(), OFF);
  assert.equal(log.length, 0);
});

test("nobody is counted, since nobody was asked", async () => {
  const counts = new Counts();
  const h = handler(core, env, registry(), counts);
  for (const country of ["DE", "US"]) await post(h, `id=${ID}\narch=x86_64`, country);
  assert.equal((await post(h, "x".repeat(600))).status, 413);
  assert.deepEqual(await (await get(h, "ping")).json(), { month: 0, day: 0 });
});

test("anyone can read the totals, from any page, and reading counts nothing", async () => {
  const h = handler(core, env, registry());
  for (let time = 0; time < 2; time += 1) {
    const response = await get(h, "ping");
    assert.equal(response.headers.get("access-control-allow-origin"), "*");
    assert.equal(response.headers.get("cache-control"), "no-store");
    assert.deepEqual(await response.json(), { month: 0, day: 0 });
  }
  assert.equal((await h(new Request("https://cache.example/ping", { method: "PUT" }))).status, 405);
});
