#!/usr/bin/env bun
// check-baselines: a list of old violations may only get shorter.
//
//   bun nix/check-baselines.ts          against where this branch left main
//   bun nix/check-baselines.ts COMMIT   against that commit (CI: HEAD^1)
//
// Each code rule came in with a list of what already broke it. The gates
// compare the tree with those lists, so a list raised by hand switches a
// rule off without a word. This compares the lists themselves with the ones
// main has: no count, no new entry and no new exclusion. A renamed file keeps
// its entry. The debt under nix/rule-debt may move between files, so only its
// total per rule is held, for the rules nix/rule-debt/rules.json lists. The
// design rules' old findings (nix/design-rules) are held per crate.
import { History, type Listing } from "./code-rules/history.ts";
import { Raises } from "./code-rules/raises.ts";

class BaselinesGate {
  private readonly root = `${import.meta.dir}/../`;
  private readonly raised: string[] = [];

  private static files(): string[] {
    return ["nix/line-limit.json", "nix/cargo-rules.json", "nix/code-rules.json", "nix/tree-rules.json"];
  }

  private git(...args: string[]): string | null {
    const ran = Bun.spawnSync(["git", ...args], { cwd: this.root });
    return ran.exitCode === 0 ? ran.stdout.toString().trim() : null;
  }

  // While main is being merged in, the lists already hold main's newest
  // state, so that merge is the one to compare with.
  private branchPoint(): string | null {
    const heads = ["HEAD"];
    if (this.git("rev-parse", "-q", "--verify", "MERGE_HEAD") !== null) heads.unshift("MERGE_HEAD");
    for (const head of heads) {
      const base = this.git("merge-base", "origin/main", head);
      if (base) return base;
    }
    return null;
  }

  private note(path: string, lines: string[]): void {
    this.raised.push(...lines.map((line) => `  ${path}: ${line}`));
  }

  private async compareFile(history: History, path: string): Promise<void> {
    const before = history.json(path);
    if (before === null) return;
    const now = await Bun.file(`${this.root}${path}`).json();
    const former = (file: string) => history.formerName(file);
    this.note(path, Raises.perFile(before.baseline ?? {}, now.baseline ?? {}, former));
    this.note(path, Raises.exclusions(before.exclude ?? [], now.exclude ?? []));
    if (now.limit !== undefined && now.limit > ((before as { limit?: number }).limit ?? 0)) {
      this.note(path, [`the limit went up to ${now.limit}`]);
    }
  }

  private async compareDebt(history: History, gate: string): Promise<void> {
    const folder = `nix/rule-debt/${gate}/`;
    const known = history.json("nix/rule-debt/rules.json") as Record<string, string[]> | null;
    const before = history.files(folder).map((path) => history.json(path) as Listing);
    const paths = [...new Bun.Glob(`${folder}*.json`).scanSync({ cwd: this.root })];
    const now = await Promise.all(paths.map((path) => Bun.file(`${this.root}${path}`).json() as Promise<Listing>));
    this.note(folder, Raises.perRule(Raises.totals(before), Raises.totals(now), known?.[gate] ?? []));
  }

  /** What nix/design-rules/<crate>.json lists as `old`; its `allowed` entries
   *  each have a reason and may grow. A rule new to the tool may come in, and
   *  one that waited on main may still rise. */
  private async compareDesign(history: History): Promise<void> {
    const settings = history.json("nix/design-rules.json");
    if (settings === null) return;
    const folder = "nix/design-rules/";
    const before = new Map(history.files(folder).map((path) => [path, history.json(path)?.old ?? {}]));
    const waiting = Object.keys(settings.waiting ?? {});
    const known = Object.keys(Raises.totals([...before.values()])).filter((rule) => !waiting.includes(rule));
    for (const path of new Bun.Glob(`${folder}*.json`).scanSync({ cwd: this.root })) {
      const now = ((await Bun.file(`${this.root}${path}`).json()) as { old?: Listing }).old ?? {};
      this.note(path, Raises.perRule(Raises.totals([before.get(path) ?? {}]), Raises.totals([now]), known));
    }
  }

  async run(given: string | undefined): Promise<void> {
    const base = given ?? this.branchPoint();
    if (base === null) throw new Error("check-baselines: no origin/main to compare with; run `git fetch origin main`");
    if (this.git("rev-parse", "-q", "--verify", `${base}^{commit}`) === null) {
      throw new Error(`check-baselines: ${base} is not a commit of this clone`);
    }
    const history = new History(this.root, base);
    for (const path of BaselinesGate.files()) await this.compareFile(history, path);
    for (const gate of ["cargo", "bun"]) await this.compareDebt(history, gate);
    await this.compareDesign(history);
    if (this.raised.length > 0) {
      console.error("check-baselines: lists of old violations were raised. Fix the code and take the entry out:");
      console.error(this.raised.join("\n"));
      throw new Error("check-baselines: a baseline may only shrink; see above");
    }
    console.log(`check-baselines: nothing raised since ${base.slice(0, 9)}`);
  }
}

await new BaselinesGate().run(Bun.argv[2]);
