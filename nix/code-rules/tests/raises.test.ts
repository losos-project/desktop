import { expect, test } from "bun:test";
import { Raises } from "../raises.ts";

const none = () => undefined;

test("a lower count passes; a higher one, a new entry and an exclusion do not", () => {
  expect(Raises.perFile({ "a.rs": 300 }, { "a.rs": 250 }, none)).toEqual([]);
  expect(Raises.perFile({ "a.rs": 300 }, { "a.rs": 301 }, none)).toEqual(["a.rs: 301, was 300"]);
  expect(Raises.perFile({}, { "a.rs": { constant: 1 } }, none)).toEqual(["a.rs: 1 × constant, was 0"]);
  expect(Raises.exclusions(["a"], ["a", "b"])).toEqual(["exclusion added: b"]);
});

test("a renamed file keeps its entry and no more", () => {
  const former = (path: string) => (path === "b.rs" ? "a.rs" : undefined);
  expect(Raises.perFile({ "a.rs": 300 }, { "b.rs": 300 }, former)).toEqual([]);
  expect(Raises.perFile({ "a.rs": 300 }, { "b.rs": 310 }, former)).toHaveLength(1);
});

test("debt is held by its total, for the rules known before", () => {
  const before = Raises.totals([{ "a.ts": { "em-dash": 2 } }, { "b.ts": { "em-dash": 1 } }]);
  const moved = Raises.totals([{ "c.ts": { "em-dash": 3 } }]);
  const more = Raises.totals([{ "c.ts": { "em-dash": 4 } }]);
  expect(Raises.perRule(before, moved, ["em-dash"])).toEqual([]);
  expect(Raises.perRule(before, more, ["em-dash"])).toEqual(["4 × em-dash in all, was 3"]);
  expect(Raises.perRule(before, more, [])).toEqual([]);
});
