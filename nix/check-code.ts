#!/usr/bin/env bun
// check-code: every code rule, in one run.
//
//   bun nix/check-code.ts           the whole tree
//   bun nix/check-code.ts COMMIT    the same, with check-baselines comparing
//                                   against that commit (CI: HEAD^1)
//
// The gates are independent, so all of them run and all of them report. The
// code-rules workflow and the flake check of that name run this. The rules
// and the gates are LosOS's (dasmatus/losos, nix/check-code.ts); those for
// Rust's syntax are cargo losos-rules (losos-project/common's).

class CodeGates {
  private readonly root = `${import.meta.dir}/..`;

  constructor(private readonly commit: string[]) {}

  private bun(): string[][] {
    return [
      ["nix/check-lines.ts"],
      ["nix/check-rules.ts"],
      ["nix/check-tree.ts"],
      ["nix/check-baselines.ts", ...this.commit],
      ["test", "./nix/code-rules", "./.github/scripts/pr-text.test.ts"],
    ];
  }

  /** Cargo's, where there is Rust, and the design rules where they are held. */
  private async cargo(): Promise<string[][]> {
    const held = async (path: string): Promise<boolean> => Bun.file(`${this.root}/${path}`).exists();
    const rules = ["bash", "tools/losos-rules"];
    const gates: string[][] = [];
    if (await held("nix/cargo-rules.json")) gates.push(rules);
    if (await held("nix/design-rules.json")) gates.push([...rules, "--design"]);
    return gates;
  }

  private async one(command: string[]): Promise<boolean> {
    const ran = Bun.spawn(command, { cwd: this.root, stdout: "pipe", stderr: "pipe" });
    const said = await Promise.all([new Response(ran.stdout).text(), new Response(ran.stderr).text()]);
    const passed = (await ran.exited) === 0;
    const name = command.filter((word) => word !== process.execPath && word !== "bash").join(" ");
    console.log(`── ${name}: ${passed ? "passed" : "FAILED"}\n${said.join("").trim()}`);
    return passed;
  }

  async run(): Promise<void> {
    const bun = this.bun().map((command) => [process.execPath, ...command]);
    const passed = await Promise.all([...bun, ...(await this.cargo())].map((command) => this.one(command)));
    if (passed.includes(false)) process.exitCode = 1;
  }
}

await new CodeGates(Bun.argv.slice(2, 3)).run();
