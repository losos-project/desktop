import { expect, test } from "bun:test";
import { FileScanner } from "../scan.ts";

const scan = (text: string, path = "nix/sample.ts") => new FileScanner().scan(path, text);
const dash = String.fromCharCode(0x2014);

test("a doc comment over five lines counts once", () => {
  expect(scan("/**\n * a\n * b\n * c\n * d\n */")).toEqual({ "long-doc-comment": 1 });
  expect(scan("/** one */\nconst lower = 1;")).toEqual({});
});

test("a SCREAMING_CASE top-level const counts in TypeScript", () => {
  expect(scan("export const LIMIT = 5;\nconst LIST: string[] = [];\n  const INNER = 1;")).toEqual({ constant: 2 });
});

test("a class's open fields count, its private ones and methods do not", () => {
  const body = [
    "export class Door {",
    "  readonly key = 1;",
    "  hinge: string;",
    "  private lock = 2;",
    "  #bolt = 3;",
    "  onOpen = (by: string): void => {};",
    "  constructor(readonly wood: string, private readonly side: number, colour: string) {",
    "    this.hinge = colour;",
    "  }",
    "  open(): void {}",
    "}",
  ];
  expect(scan(body.join("\n"))).toEqual({ "open-field": 3 });
  expect(scan("type Door = {\n  key: number;\n};")).toEqual({});
});

test("tests count outside a test file only", () => {
  const text = 'import { test } from "bun:test";';
  expect(scan(text)).toEqual({ "inline-test": 1 });
  expect(scan(text, "nix/sample.test.ts")).toEqual({});
});

test("Node's API counts in the JS packages only", () => {
  const text = 'import { join } from "node:path";\n// process.exit is Node\'s';
  expect(scan(text, "website/src/a.ts")).toEqual({ "node-api": 1 });
  expect(scan(text, "tools/a.ts")).toEqual({});
});

test("a comment that silences a linter counts", () => {
  expect(scan(["  // eslint", "disable-next-line no-control-regex"].join("-"))).toEqual({ "lint-silencer": 1 });
});

test("an em dash counts in prose and not as an empty cell", () => {
  expect(scan(`One ${dash} two.`, "docs/a.md")).toEqual({ "em-dash": 1 });
  expect(scan(`| a | ${dash} |\nconst none = "${dash}";`, "docs/a.md")).toEqual({});
  expect(scan(`One ${dash} two.`, "docs/a.json")).toEqual({});
});

test("a link to a chat session counts", () => {
  const link = ["https://claude.ai", "code", "session_01"].join("/");
  expect(scan(`See ${link}`, "docs/a.md")).toEqual({ "private-link": 1 });
});
