// The old findings that may stay: nix/code-rules.json, file by file, for
// the first two rules, and nix/rule-debt/bun/<area>.json for the others, so
// that changes to different areas never edit the same file.
import { Glob } from "bun";
import { type Counts, Rules, type Rule } from "./rule.ts";

export type FileCounts = Record<string, Counts>;

type Stored = { exclude: string[]; baseline: FileCounts };

/** Reads and writes both records of one repository. */
export class Baseline {
  private constructor(
    private readonly root: string,
    private readonly excluded: string[],
    private recorded: FileCounts,
  ) {}

  static async load(root: string): Promise<Baseline> {
    const stored = (await Bun.file(`${root}nix/code-rules.json`).json()) as Stored;
    const recorded: FileCounts = stored.baseline;
    for (const path of Baseline.debtFiles(root)) {
      const debt = (await Bun.file(`${root}${path}`).json()) as FileCounts;
      for (const [file, counts] of Object.entries(debt)) recorded[file] = { ...recorded[file], ...counts };
    }
    return new Baseline(root, stored.exclude, recorded);
  }

  private static debtFiles(root: string): string[] {
    return [...new Glob("nix/rule-debt/bun/*.json").scanSync({ cwd: root })];
  }

  /** The folder a file's debt is kept under: two levels deep. */
  static area(path: string): string {
    const folders = path.split("/").slice(0, -1);
    return folders.slice(0, 2).join("-").replace(/^\./, "") || "root";
  }

  excludes(path: string): boolean {
    return this.excluded.some((pattern) => new RegExp(pattern).test(path));
  }

  count(path: string, rule: Rule): number {
    return this.recorded[path]?.[rule] ?? 0;
  }

  size(): number {
    return Object.keys(this.recorded).length;
  }

  /** Takes on what the whole tree holds. A count in code-rules.json only
   *  falls; debt follows its code while the total does not rise. */
  settle(found: Map<string, Counts>, firstRules: string[]): void {
    for (const rule of Rules.all().filter((rule) => Rules.isDebt(rule) && !firstRules.includes(rule))) {
      const was = Baseline.total(Object.values(this.recorded), rule);
      const now = Baseline.total([...found.values()], rule);
      if (now > was) throw new Error(`check-rules: ${now} × ${rule}, ${was} recorded: fix the ${now - was} new one(s) first`);
    }
    const next: FileCounts = {};
    for (const [path, counts] of found) {
      const kept: Counts = {};
      for (const rule of Rules.all()) {
        const now = counts[rule] ?? 0;
        const count = Rules.isDebt(rule) ? now : Math.min(now, this.count(path, rule));
        if (count > 0) kept[rule] = count;
      }
      if (Object.keys(kept).length > 0) next[path] = kept;
    }
    this.recorded = next;
  }

  private static total(all: Counts[], rule: Rule): number {
    return all.reduce((sum, counts) => sum + (counts[rule] ?? 0), 0);
  }

  async save(): Promise<void> {
    const own: FileCounts = {};
    const areas: Record<string, FileCounts> = {};
    for (const path of Object.keys(this.recorded).sort()) {
      for (const [rule, count] of Object.entries(this.recorded[path] ?? {})) {
        const into = Rules.isDebt(rule) ? (areas[Baseline.area(path)] ??= {}) : own;
        (into[path] ??= {})[rule as Rule] = count;
      }
    }
    for (const path of Baseline.debtFiles(this.root)) await Bun.file(`${this.root}${path}`).delete();
    for (const [area, debt] of Object.entries(areas)) await this.write(`nix/rule-debt/bun/${area}.json`, debt);
    await this.write("nix/code-rules.json", { exclude: this.excluded, baseline: own });
  }

  private async write(path: string, value: unknown): Promise<void> {
    await Bun.write(`${this.root}${path}`, `${JSON.stringify(value, null, 2)}\n`);
  }
}
