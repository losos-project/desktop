#!/usr/bin/env bun
// check-tree: the rules about the repository as a whole.
//
//   bun nix/check-tree.ts            check it
//   bun nix/check-tree.ts --update   take out the entries nothing needs now
//
// nix/code-rules/tree.ts says what each rule asks for. nix/tree-rules.json
// holds what broke one when it came in (nix/check-baselines.ts lets it only
// shrink) and, under "why", the reason for each dependency added since:
// "cargo:NAME" or "bun:NAME" with one sentence on why neither the standard
// library nor what is already here does the job.
import { Members } from "./code-rules/members.ts";
import { type TreeFinding, TreeRule, TreeRules } from "./code-rules/tree.ts";

type Config = {
  why: Record<string, string>;
  exclude: string[];
  baseline: Record<string, Partial<Record<TreeRule, number>>>;
};

class TreeGate {
  private readonly root = `${import.meta.dir}/../`;
  private readonly configPath = `${this.root}nix/tree-rules.json`;

  private tracked(): string[] {
    const listed = Bun.spawnSync(["git", "ls-files", "-z"], { cwd: this.root });
    if (listed.exitCode !== 0) throw new Error("git ls-files failed");
    return listed.stdout.toString().split("\0").filter(Boolean);
  }

  private async linters(paths: string[]): Promise<TreeFinding[]> {
    const found: TreeFinding[] = [];
    for (const path of paths.filter((path) => TreeRules.startsPrograms(path))) {
      if (TreeRules.runsLinter(await Bun.file(`${this.root}${path}`).text())) {
        found.push({ subject: path, rule: TreeRule.OutsideLinter });
      }
    }
    return found;
  }

  private async dependencies(paths: string[], why: Record<string, string>): Promise<TreeFinding[]> {
    const names = new Set<string>();
    for (const path of paths) {
      if (!/(^|\/)(Cargo\.toml|package\.json)$/.test(path)) continue;
      const text = await Bun.file(`${this.root}${path}`).text();
      const cargo = path.endsWith("Cargo.toml");
      const manifest = (cargo ? Bun.TOML.parse(text) : JSON.parse(text)) as Record<string, unknown>;
      for (const name of cargo ? TreeRules.cargoDependencies(manifest) : TreeRules.bunDependencies(manifest)) names.add(name);
    }
    return [...names]
      .filter((name) => (why[name] ?? "").trim() === "")
      .sort()
      .map((subject) => ({ subject, rule: TreeRule.Dependency }));
  }

  /** The crates of the workspace that another one lists and does not use. */
  private async unused(paths: string[]): Promise<TreeFinding[]> {
    const text = (path: string) => Bun.file(`${this.root}${path}`).text();
    const manifests = new Map<string, Record<string, unknown>>();
    const code = new Map<string, string>();
    for (const path of paths) {
      if (/(^|\/)Cargo\.toml$/.test(path)) manifests.set(path, Bun.TOML.parse(await text(path)) as Record<string, unknown>);
      if (path.endsWith(".rs")) code.set(path, await text(path));
    }
    return new Members(manifests, code).unused();
  }

  /** The Bun workspace's members; none in a repository without one. */
  private async members(): Promise<string[]> {
    const manifest = Bun.file(`${this.root}package.json`);
    return (await manifest.exists()) ? (((await manifest.json()).workspaces ?? []) as string[]) : [];
  }

  private async findings(config: Config): Promise<TreeFinding[]> {
    const excluded = config.exclude.map((pattern) => new RegExp(pattern));
    const paths = [];
    for (const path of this.tracked()) {
      if (excluded.some((pattern) => pattern.test(path))) continue;
      if (await Bun.file(`${this.root}${path}`).exists()) paths.push(path);
    }
    const members = await this.members();
    return [
      ...TreeRules.fileTypes(paths),
      ...TreeRules.lockFiles(paths),
      ...TreeRules.workspaces(paths, members),
      ...(await this.linters(paths)),
      ...(await this.dependencies(paths, config.why)),
      ...(await this.unused(paths)),
    ];
  }

  async run(args: string[]): Promise<void> {
    const config = (await Bun.file(this.configPath).json()) as Config;
    const found = await this.findings(config);
    const init = args.includes("--init") && Object.keys(config.baseline).length === 0;
    if (init || args.includes("--update")) {
      const kept: Config["baseline"] = {};
      for (const { subject, rule } of found) {
        if (init || config.baseline[subject]?.[rule]) kept[subject] = { ...kept[subject], [rule]: 1 };
      }
      await Bun.write(this.configPath, `${JSON.stringify({ ...config, baseline: kept }, null, 2)}\n`);
      console.log(`check-tree: ${Object.keys(kept).length} old finding(s) listed`);
      return;
    }
    const broken = found.filter(({ subject, rule }) => !config.baseline[subject]?.[rule]);
    if (broken.length > 0) {
      console.error("check-tree: rules of the repository broken:");
      for (const { subject, rule } of broken) console.error(`  ${subject}: ${TreeRules.explain(rule)}`);
      throw new Error("check-tree: see above");
    }
    console.log(`check-tree: nothing new; ${Object.keys(config.baseline).length} old finding(s) listed`);
  }
}

await new TreeGate().run(Bun.argv.slice(2));
