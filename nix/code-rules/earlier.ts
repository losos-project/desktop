// What a gate already found in the commit before. Pull requests are checked
// one by one and can be merged together, so main may break a rule that no one
// of them broke. That is for main to repair: a change answers for what it adds.

import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";

export type Ran = { passed: boolean; said: string };

export class Earlier {
  constructor(
    private readonly root: string,
    private readonly commit: string,
    private readonly run: (command: string[], folder: string) => Promise<Ran>,
  ) {}

  /** The lines of a report that name something broken, and not those of a count that fell. */
  static findings(said: string): string[] {
    return said.split("\n").filter((line) => /^ {2}\S/.test(line) && !line.includes("recorded"));
  }

  /** Whether all that `now` names was named before, in the same words. */
  static covers(before: string, now: string): boolean {
    const known = new Set(Earlier.findings(before));
    const found = Earlier.findings(now);
    return found.length > 0 && found.every((line) => known.has(line));
  }

  /** Whether `command`, which said `now`, fails in the earlier commit for all of the same. */
  async explains(command: string[], now: string): Promise<boolean> {
    // The flake check has one commit, which explains nothing of itself.
    if (Bun.spawnSync(["git", "-C", this.root, "diff", "--quiet", this.commit, "HEAD"]).exitCode !== 1) return false;
    const folder = await mkdtemp(`${tmpdir()}/check-code-`);
    const git = (...args: string[]) => Bun.spawnSync(["git", "-C", this.root, "worktree", ...args]).exitCode === 0;
    try {
      if (!git("add", "--force", "--detach", folder, this.commit)) return false;
      const before = await this.run(command, folder);
      return !before.passed && Earlier.covers(before.said, now);
    } finally {
      git("remove", "--force", folder);
      await rm(folder, { recursive: true, force: true });
    }
  }
}
