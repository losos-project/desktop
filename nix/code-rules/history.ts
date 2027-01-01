// What a baseline held at another commit, read out of git.

export type Listing = Record<string, number | Record<string, number>>;

type Kept = { exclude?: string[]; baseline?: Listing; old?: Listing };

/** One commit's baselines, and how files were renamed since. */
export class History {
  private readonly renamed = new Map<string, string>();

  constructor(
    private readonly root: string,
    private readonly commit: string,
  ) {
    const changes = this.git(["diff", "--name-status", "-M", "--diff-filter=R", commit]) ?? "";
    for (const line of changes.split("\n")) {
      const [, before, after] = line.split("\t");
      if (before && after) this.renamed.set(after, before);
    }
  }

  private git(args: string[]): string | null {
    const ran = Bun.spawnSync(["git", ...args], { cwd: this.root });
    return ran.exitCode === 0 ? ran.stdout.toString() : null;
  }

  /** `path`'s JSON at the commit; null when it was not there. */
  json(path: string): Kept | null {
    const text = this.git(["show", `${this.commit}:${path}`]);
    return text === null ? null : (JSON.parse(text) as Kept);
  }

  /** The debt files under `folder` at the commit. */
  files(folder: string): string[] {
    return (this.git(["ls-tree", "-r", "--name-only", this.commit, folder]) ?? "").split("\n").filter(Boolean);
  }

  /** The name `path` had at the commit, when it was renamed since. */
  formerName(path: string): string | undefined {
    return this.renamed.get(path);
  }
}
