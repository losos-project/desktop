import { expect, test } from "bun:test";
import { Members } from "../members";

const unused = (app: string, code: string) =>
  new Members(
    new Map([
      ["crates/app/Cargo.toml", Bun.TOML.parse(`[package]\nname = "the-app"\n${app}`) as Record<string, unknown>],
      ["crates/core/Cargo.toml", Bun.TOML.parse('[package]\nname = "the-core"') as Record<string, unknown>],
    ]),
    new Map([
      ["crates/app/src/main.rs", code],
      ["crates/core/src/lib.rs", "pub struct Core;"],
    ]),
  )
    .unused()
    .map(({ subject }) => subject);

const taken = "[dependencies]\nthe-core.workspace = true";

test("a member that is listed and used is fine", () => {
  expect(unused(taken, "use the_core::Core;")).toEqual([]);
  expect(unused(`[target.'cfg(unix)'.dev-dependencies]\nthe-core.workspace = true`, "the_core::Core")).toEqual([]);
});

test("a crate lists no member that its code does not name", () => {
  expect(unused(taken, "use the_core_extra::Core;")).toEqual(["crates/app/Cargo.toml: the-core"]);
  expect(unused(`${taken}\nserde = "1"`, "the_core::Core")).toEqual([]);
  expect(unused(`${taken}\n[features]\nfast = ["the-core/fast"]`, "")).toEqual([]);
});

test("a renamed member is known by its new name", () => {
  const renamed = '[dependencies]\ncore2 = { path = "../core", package = "the-core" }';
  expect(unused(renamed, "use core2::Core;")).toEqual([]);
  expect(unused(renamed, "")).toEqual(["crates/app/Cargo.toml: core2"]);
});
