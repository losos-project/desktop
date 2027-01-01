import { expect, test } from "bun:test";
import { TreeRules } from "../tree.ts";

const subjects = (found: { subject: string }[]): string[] => found.map(({ subject }) => subject);

test("documents, films and second lock files are found", () => {
  expect(subjects(TreeRules.fileTypes(["a.rs", "b.png", "c.MP4", "d.pdf"]))).toEqual(["c.MP4", "d.pdf"]);
  expect(subjects(TreeRules.lockFiles(["Cargo.lock", "bun.lock", "backend/Cargo.lock"]))).toEqual(["backend/Cargo.lock"]);
});

test("a package outside the workspace is found, a vendored one is not", () => {
  const paths = ["package.json", "handbook/package.json", "new/package.json", "handbook/vendor/a/package.json"];
  expect(subjects(TreeRules.workspaces(paths, ["handbook"]))).toEqual(["new/package.json"]);
});

test("another toolchain's linter is found outside comments", () => {
  expect(TreeRules.runsLinter("  - run: bunx prettier --check .")).toBe(true);
  expect(TreeRules.runsLinter("# never eslint again")).toBe(false);
  expect(TreeRules.runsLinter('"tsc=reliable"')).toBe(false);
});

test("dependencies from outside are named, our own are not", () => {
  const manifest = Bun.TOML.parse(
    '[dependencies]\nserde.workspace = true\nring = "1"\nour = { path = "../our" }\n' +
      'mdx = { git = "https://github.com/losos-project/common" }\n[target.x.dev-dependencies]\nzip2 = { package = "zip", version = "1" }\n',
  ) as Record<string, unknown>;
  expect(TreeRules.cargoDependencies(manifest)).toEqual(["cargo:ring", "cargo:zip"]);
  expect(TreeRules.bunDependencies({ dependencies: { react: "19", app: "workspace:*" } })).toEqual(["bun:react"]);
});
