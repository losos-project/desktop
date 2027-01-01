#!/usr/bin/env bun
// check-rules: the code rules Bun cannot check on its own, for TypeScript
// and for the text of every file. Rust's syntax has its own gate, cargo
// losos-rules (losos-project/common's).
//
//   bun nix/check-rules.ts              check every tracked file
//   bun nix/check-rules.ts FILE...      check only these
//   bun nix/check-rules.ts --update     lower the baseline after a cleanup,
//                                       or let it follow code that moved
//   bun nix/check-rules.ts --init RULE  record the old findings of a new rule
//
// nix/code-rules/rule.ts names each rule and says what it asks for. What
// broke one when it came in is counted in nix/code-rules.json and
// nix/rule-debt/bun/; a count may fall but not rise, and nix/check-baselines.ts
// stops a change that raises one by hand. nix/check-code.ts runs this.
import { Baseline } from "./code-rules/baseline.ts";
import { RulesGate } from "./code-rules/gate.ts";

const root = `${import.meta.dir}/../`;
const args = Bun.argv.slice(2);
const named = args.filter((arg) => !arg.startsWith("--"));
const gate = new RulesGate(root, await Baseline.load(root));

if (args.includes("--init")) await gate.update(named);
else if (args.includes("--update")) {
  if (named.length > 0) throw new Error("check-rules: --update reads the whole tree; give it no files");
  await gate.update([]);
} else if (!(await gate.check(named))) throw new Error("check-rules: code rules broken; see above");
