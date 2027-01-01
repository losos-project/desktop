// Writes a repository's commits again without their bots. Files, dates and
// the order of the commits stay. A commit no rule fits keeps its hash and its
// signature, which git-filter-repo takes from every commit it reads.
import type { MessageScrub } from "./message.ts";
import type { People } from "./people.ts";

export type Moved = { old: string; now: string; ref: string };

/** Rewrites the main branch of a bare clone, and what was built on it. */
export class Rewrite {
  private readonly moved = new Map<string, string>();
  private readonly seen = new Set<string>();

  constructor(
    private readonly repository: string,
    private readonly people: People,
    private readonly messages: MessageScrub,
  ) {}

  private git(args: string[], input = ""): Buffer {
    const ran = Bun.spawnSync(["git", "-C", this.repository, ...args], { stdin: Buffer.from(input) });
    if (ran.exitCode !== 0) throw new Error(`git ${args[0]}: ${ran.stderr.toString()}`);
    return ran.stdout;
  }

  /** The branches that have to move. Nothing is written to a ref. */
  run(main: string): Moved[] {
    const listed = this.git(["for-each-ref", "--format=%(objectname) %(refname)", "refs/heads"]).toString();
    const heads = listed.trim().split("\n").map((line) => line.split(" "));
    const mainRef = `refs/heads/${main}`;
    const tip = heads.find(([, ref]) => ref === mainRef)?.[0];
    if (!tip) throw new Error(`there is no branch ${main}`);

    this.rewrite(this.commits(tip));
    const now = new Set(this.commits(this.moved.get(tip) ?? tip));
    return heads.flatMap(([old, ref]) => {
      const commits = this.commits(old);
      this.rewrite(commits);
      // A branch with work of its own alone is somebody's to push to. One
      // with an old copy of main's commits would bring them back.
      const copies = commits.some((commit) => now.has(this.moved.get(commit) ?? ""));
      const moved = this.moved.get(old);
      return moved && (ref === mainRef || copies) ? [{ old, now: moved, ref }] : [];
    });
  }

  // Parents first.
  private commits(head: string): string[] {
    return this.git(["rev-list", "--topo-order", "--reverse", head]).toString().trim().split("\n");
  }

  private rewrite(commits: string[]): void {
    const wanted = commits.filter((commit) => !this.seen.has(commit));
    if (wanted.length === 0) return;
    const batch = this.git(["cat-file", "--batch"], `${wanted.join("\n")}\n`);
    let at = 0;
    for (const hash of wanted) {
      const start = batch.indexOf("\n", at) + 1;
      const size = Number(batch.subarray(at, start).toString().trim().split(" ")[2]);
      const raw = batch.subarray(start, start + size);
      at = start + size + 1;
      this.seen.add(hash);
      const written = this.commit(raw);
      if (written) this.moved.set(hash, written);
    }
  }

  // An old copy of a commit and the commit itself become one parent.
  private parents(header: string): string {
    const lines = header.split("\n").map((line) => {
      const moved = line.startsWith("parent ") && this.moved.get(line.slice(7));
      return moved ? `parent ${moved}` : line;
    });
    return lines.filter((line, at) => !line.startsWith("parent ") || lines.indexOf(line) === at).join("\n");
  }

  // The new hash, or null when the commit stays as it is.
  private commit(raw: Buffer): string | null {
    const utf8 = raw.toString("utf8");
    const encoding = Buffer.from(utf8, "utf8").equals(raw) ? "utf8" : "latin1";
    const text = encoding === "utf8" ? utf8 : raw.toString(encoding);
    const end = text.indexOf("\n\n");
    const before = text.slice(0, end);
    const message = text.slice(end + 2);
    const header = this.parents(before)
      .replace(/^(author|committer) (.*)$/gm, (_line, role, who) => `${role} ${this.people.signature(who)}`);
    const cleaned = this.messages.clean(message);
    if (header === before && cleaned === message) return null;

    // It signed the old text. GitHub refuses a push with a leftover line of it.
    const unsigned = header.replace(/\ngpgsig(?:-sha256)? .*(?:\n .*)*/g, "");
    const object = Buffer.from(`${unsigned}\n\n${cleaned}`, encoding);
    const ran = Bun.spawnSync(["git", "-C", this.repository, "hash-object", "-t", "commit", "-w", "--stdin"], { stdin: object });
    if (ran.exitCode !== 0) throw new Error(`git hash-object: ${ran.stderr.toString()}`);
    return ran.stdout.toString().trim();
  }
}
