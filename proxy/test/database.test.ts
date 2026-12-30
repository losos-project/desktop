// The database behind the cache: when it is asked, and what it brings back.
import { mock, test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { Counts, type Kept } from "../lib/counts.ts";
import { Sketch } from "../lib/sketch.ts";
import type { Store } from "../lib/store.ts";
import { memory } from "./fakes.ts";

const id = (n: number) => createHash("sha256").update(`${n}`).digest("hex");
const KEPT: Kept[] = [["month", "100"]];
const people = (values: Map<string, string>) => Sketch.parse(values.get("month") ?? "").size();

const down: Store = {
  get: () => Promise.reject(new Error("down")),
  set: () => Promise.reject(new Error("down")),
};

// A database that counts how often it was asked.
function database(values = new Map<string, string>()) {
  const [store, asked] = [memory(values), { times: 0 }];
  const get: Store["get"] = (keys) => {
    asked.times += 1;
    return store.get(keys);
  };
  return { store: { ...store, get }, values, asked };
}

const clock = (t: TestContext) => {
  mock.timers.enable({ apis: ["Date"], now: 1_000_000 });
  t.after(() => mock.timers.reset());
};

test("the database is asked once an hour, and the cache every time", async (t) => {
  clock(t);
  const cache = new Map<string, string>();
  const { store, values, asked } = database();
  const counts = new Counts(memory(cache), store);
  await counts.save(KEPT);
  counts.add(["month"], id(1));
  await counts.save(KEPT);
  assert.deepEqual([people(cache), people(values), asked.times], [1, 0, 1]);
  cache.delete("database-rests");
  mock.timers.tick(3_600_000);
  await counts.save(KEPT);
  assert.deepEqual([people(values), asked.times], [1, 2]);
});

test("a restarted service leaves the database alone while the cache has the counts", async () => {
  const cache = new Map<string, string>();
  const { store, asked } = database();
  const first = new Counts(memory(cache), store);
  first.add(["month"], id(1));
  await first.save(KEPT);
  const second = new Counts(memory(cache), store);
  await second.save(KEPT);
  assert.deepEqual([second.size("month"), asked.times], [1, 1]);
});

test("a cache that lost everything is filled from the database", async () => {
  const cache = new Map<string, string>();
  const { store } = database();
  const first = new Counts(memory(cache), store);
  first.add(["month"], id(1));
  await first.save(KEPT);
  cache.clear();
  const second = new Counts(memory(cache), store);
  await second.save(KEPT);
  assert.deepEqual([second.size("month"), people(cache)], [1, 1]);
});

test("a service that stops writes whoever is new, and asks nothing otherwise", async () => {
  const { store, values, asked } = database();
  const counts = new Counts(memory(), store);
  await counts.save(KEPT);
  await counts.save(KEPT, true);
  assert.equal(asked.times, 1);
  counts.add(["month"], id(1));
  await counts.save(KEPT, true);
  assert.deepEqual([people(values), asked.times], [1, 2]);
});

test("either may be down without the other, and a failed database is asked again", async () => {
  const { store, values } = database();
  const uncached = new Counts(down, store);
  uncached.add(["month"], id(1));
  await uncached.save(KEPT);
  assert.equal(people(values), 1);
  const cache = new Map<string, string>();
  const counts = new Counts(memory(cache), down);
  counts.add(["month"], id(1));
  await counts.save(KEPT);
  assert.deepEqual([people(cache), cache.has("database-rests")], [1, false]);
});
