import { expect, test } from "bun:test";
import { Earlier } from "../earlier";

const before = ["check-lines: too long", "  old.rs: 201 lines", "  both.rs: 300 lines, was 299"].join("\n");

test("what the commit before broke is not the change's", () => {
  expect(Earlier.covers(before, "check-lines: too long\n  old.rs: 201 lines")).toBe(true);
  expect(Earlier.covers(before, "  old.rs: 201 lines\n  new.rs: 202 lines")).toBe(false);
});

test("a file that got worse again is the change's", () => {
  expect(Earlier.covers(before, "  both.rs: 301 lines, was 299")).toBe(false);
});

test("counts that fell are no findings, and a failure without any is never explained", () => {
  expect(Earlier.covers(before, "  less.rs: 3 lines, recorded 4\n  old.rs: 201 lines")).toBe(true);
  expect(Earlier.covers(before, "error: no such file")).toBe(false);
});
