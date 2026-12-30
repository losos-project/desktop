// The counts in memory and what a restart leaves of them.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { Counts, type Kept } from "../lib/counts.ts";
import { Sketch } from "../lib/sketch.ts";
import { memory } from "./fakes.ts";

const id = (n: number) => createHash("sha256").update(`${n}`).digest("hex");
const KEPT: Kept[] = [["month", "100"]];

test("a few ids are counted exactly and many to within 3%", () => {
  const sketch = new Sketch();
  for (const [from, to] of [[0, 1], [1, 50], [50, 30_000], [30_000, 200_000]]) {
    for (let n = from; n < to; n += 1) sketch.add(id(n));
    sketch.add(id(0));
    assert.ok(Math.abs(sketch.size() - to) <= to * 0.03, `${sketch.size()} for ${to}`);
  }
  assert.equal(Sketch.parse(sketch.toString()).size(), sketch.size());
  assert.ok(sketch.toString().length < 10_000);
});

test("a restarted service goes on from the store", async () => {
  const store = memory();
  const first = new Counts(store);
  first.add(["month"], id(1));
  await first.save(KEPT);
  const second = new Counts(store);
  await second.save(KEPT);
  second.add(["month"], id(1));
  second.add(["month"], id(2));
  assert.equal(second.size("month"), 2);
});

test("a store that lost its data gets it back, and takes none away", async () => {
  const values = new Map<string, string>();
  const counts = new Counts(memory(values));
  counts.add(["month"], id(1));
  await counts.save(KEPT);
  values.clear();
  await counts.save(KEPT);
  assert.equal(counts.size("month"), 1);
  assert.equal(Sketch.parse(values.get("month")!).size(), 1);
});

test("two services at once lose nothing of each other's", async () => {
  const store = memory();
  const [old, next] = [new Counts(store), new Counts(store)];
  await next.save(KEPT);
  old.add(["month"], id(1));
  next.add(["month"], id(2));
  await old.save(KEPT);
  await next.save(KEPT);
  assert.equal(next.size("month"), 2);
});

test("a store that is down or holds something else changes nothing", async () => {
  const counts = new Counts({
    get: async () => {
      throw new Error("down");
    },
    set: async () => {},
  });
  counts.add(["month"], id(1));
  await counts.save(KEPT);
  assert.equal(counts.size("month"), 1);
  const values = new Map([["month", "HYLL\u0001 not ours"]]);
  const other = new Counts(memory(values));
  other.add(["month"], id(1));
  await other.save(KEPT);
  assert.equal(Sketch.parse(values.get("month")!).size(), 1);
});

test("a count of a month gone by is forgotten", async () => {
  const counts = new Counts();
  counts.add(["month", "old"], id(1));
  await counts.save(KEPT);
  assert.deepEqual([counts.size("month"), counts.size("old")], [1, 0]);
});
