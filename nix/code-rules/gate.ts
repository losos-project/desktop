// The run behind nix/check-rules.ts: which files, their counts, and how
// those compare with what the baseline allows.
import type { Baseline } from "./baseline.ts";
import { type Counts, Rules } from "./rule.ts";
import { FileScanner } from "./scan.ts";

export class RulesGate {
  private readonly scanner = new FileScanner();
  private readonly found = new Map<string, Counts>();
  private readonly broken: string[] = [];
  private readonly fell: string[] = [];

  constructor(
    private readonly root: string,
    private readonly baseline: Baseline,
  ) {}

  private trackedFiles(): string[] {
    const listed = Bun.spawnSync(["git", "ls-files", "-z"], { cwd: this.root });
    if (listed.exitCode !== 0) throw new Error("git ls-files failed");
    return listed.stdout.toString().split("\0").filter(Boolean);
  }

  private compare(path: string, counts: Counts): void {
    for (const rule of Rules.all()) {
      const now = counts[rule] ?? 0;
      const was = this.baseline.count(path, rule);
      if (now > was) this.broken.push(`  ${path}: ${now} × ${rule}, ${was} allowed (${Rules.explain(rule)})`);
      else if (now < was) this.fell.push(`  ${path}: ${now} × ${rule}, recorded ${was}`);
    }
  }

  private async read(paths: string[]): Promise<void> {
    for (const path of paths) {
      const file = Bun.file(`${this.root}${path}`);
      if (!this.scanner.reads(path) || this.baseline.excludes(path) || !(await file.exists())) continue;
      const counts = this.scanner.scan(path, await file.text());
      this.found.set(path, counts);
      this.compare(path, counts);
    }
  }

  /** Checks the files named, or every tracked one; true when none is worse. */
  async check(named: string[]): Promise<boolean> {
    await this.read(named.length > 0 ? named : this.trackedFiles());
    if (this.fell.length > 0) {
      console.log("check-rules: these counts fell; run `bun nix/check-rules.ts --update`:");
      console.log(this.fell.join("\n"));
    }
    if (this.broken.length > 0) {
      console.error("check-rules: code rules broken (CLAUDE.md, Code rules):");
      console.error(this.broken.join("\n"));
      console.error("Old code that moved to another file keeps its findings: `bun nix/check-rules.ts --update`.");
      return false;
    }
    console.log(`check-rules: ${this.found.size} files checked, ${this.baseline.size()} baselined and not getting worse`);
    return true;
  }

  /** Lowers the baseline to the tree; `firstRules` have no record yet. */
  async update(firstRules: string[]): Promise<void> {
    await this.read(this.trackedFiles());
    this.baseline.settle(this.found, firstRules);
    await this.baseline.save();
    console.log(`check-rules: baseline written, ${this.baseline.size()} file(s) left`);
  }
}
