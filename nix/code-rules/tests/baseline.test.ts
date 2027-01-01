import { afterAll, expect, test } from "bun:test";
import { Baseline } from "../baseline.ts";
import { Rule } from "../rule.ts";

const root = `${process.env.TMPDIR ?? "/tmp"}/losos-code-rules-${process.pid}/`;
afterAll(() => {
  Bun.spawnSync(["rm", "-rf", root]);
});

const recorded = async (): Promise<Baseline> => {
  Bun.spawnSync(["rm", "-rf", root]);
  const own = { exclude: ["^vendor/"], baseline: { "old.ts": { constant: 2 } } };
  await Bun.write(`${root}nix/code-rules.json`, JSON.stringify(own));
  await Bun.write(`${root}nix/rule-debt/bun/web.json`, JSON.stringify({ "web/old.ts": { "open-field": 3 } }));
  return Baseline.load(root);
};

test("debt follows code to another area's file, a constant does not", async () => {
  const baseline = await recorded();
  baseline.settle(new Map([["app/new.ts", { "open-field": 3, constant: 2 }]]), []);
  await baseline.save();
  const again = await Baseline.load(root);
  expect(again.count("app/new.ts", Rule.OpenField)).toBe(3);
  expect(again.count("app/new.ts", Rule.Constant)).toBe(0);
  expect(again.count("web/old.ts", Rule.OpenField)).toBe(0);
  expect(again.excludes("vendor/a.ts")).toBe(true);
});

test("a higher total is refused, unless the rule is new", async () => {
  const found = new Map([["web/old.ts", { "open-field": 4 }]]);
  const baseline = await recorded();
  expect(() => baseline.settle(found, [])).toThrow("fix the 1 new one(s) first");
  baseline.settle(found, [Rule.OpenField]);
  expect(baseline.count("web/old.ts", Rule.OpenField)).toBe(4);
});

test("an area is two folders deep", () => {
  expect(Baseline.area("crates/derisk/src/main.rs")).toBe("crates-derisk");
  expect(Baseline.area(".github/scripts/a.ts")).toBe("github-scripts");
  expect(Baseline.area("README.md")).toBe("root");
});
