import { afterAll, beforeAll, expect, test } from "bun:test";
import { mkdtempSync, rmSync } from "node:fs";
import people from "./people.json";

const folder = mkdtempSync(`${process.env.TMPDIR ?? "/tmp"}/history-scrub-`);
const owner = people.owner;
const claude = "Claude <noreply@anthropic.com>";

function git(args: string[], who = owner): string {
  const [, name, mail] = who.match(/^(.*) <(.*)>$/) ?? [];
  const env = { ...process.env, GIT_AUTHOR_NAME: name, GIT_AUTHOR_EMAIL: mail, GIT_COMMITTER_NAME: name, GIT_COMMITTER_EMAIL: mail };
  const ran = Bun.spawnSync(["git", "-C", folder, "-c", "commit.gpgsign=false", ...args], { env });
  if (ran.exitCode !== 0) throw new Error(ran.stderr.toString());
  return ran.stdout.toString().trim();
}

async function commit(name: string, message: string, who = owner): Promise<string> {
  await Bun.write(`${folder}/${name}`, name);
  git(["add", name]);
  git(["commit", "-q", "-m", message], who);
  return git(["rev-parse", "HEAD"]);
}

function scrub(): Map<string, string> {
  const ran = Bun.spawnSync([`${import.meta.dir}/scrub.ts`, folder, "main"]);
  if (ran.exitCode !== 0) throw new Error(ran.stderr.toString());
  const lines = ran.stdout.toString().trim().split("\n").filter(Boolean);
  return new Map(lines.map((line) => [line.split(" ")[2], line.split(" ")[1]]));
}

const at: Record<string, string> = {};
let moved = new Map<string, string>();

beforeAll(async () => {
  git(["init", "-q", "-b", "main"]);
  at.person = await commit("one", "feat: one\n\nCo-authored-by: Ada <ada@example.org>", "Ada <ada@example.org>");
  git(["branch", "own-work"]);
  const credits = `Co-Authored-By: ${claude}\nCo-authored-by: Ada <ada@example.org>\nClaude-Session: https://claude.ai/x`;
  at.agent = await commit("two", `feat: two\n\nWhy.\n\n${credits}`, claude);
  git(["checkout", "-q", "-b", "on-main"]);
  await commit("three", "Merge branch 'main' into claude/three", "Matus <old@example.org>");
  git(["checkout", "-q", "own-work"]);
  await commit("four", "feat: four", claude);
  git(["checkout", "-q", "main"]);
  moved = scrub();
});

afterAll(() => rmSync(folder, { recursive: true }));

test("an agent's commit becomes the owner's, and a person keeps their credit", () => {
  const now = moved.get("refs/heads/main") ?? "";
  expect(git(["log", "-1", "--format=%an <%ae>|%cn <%ce>", now])).toBe(`${owner}|${owner}`);
  expect(git(["log", "-1", "--format=%B", now])).toBe("feat: two\n\nWhy.\n\nCo-authored-by: Ada <ada@example.org>");
});

test("files, dates and a person's commits stay", () => {
  const now = moved.get("refs/heads/main") ?? "";
  const same = (commit: string) => git(["log", "-1", "--format=%T %at %ct %P", commit]);
  expect(same(now)).toBe(same(at.agent));
  expect(git(["rev-parse", `${now}^`])).toBe(at.person);
});

test("nothing of a signature stays in the header", () => {
  const signature = "gpgsig -----BEGIN PGP SIGNATURE-----\n \n abc\n -----END PGP SIGNATURE-----\n ";
  const [header, message] = git(["cat-file", "commit", at.agent]).split(/\n\n(.*)/s);
  const signed = Bun.spawnSync(["git", "-C", folder, "hash-object", "-t", "commit", "-w", "--stdin"], {
    stdin: Buffer.from(`${header}\n${signature}\n\n${message}\n`),
  });
  git(["update-ref", "refs/heads/signed", signed.stdout.toString().trim()]);
  const now = scrub().get("refs/heads/signed") ?? "";
  git(["update-ref", "-d", "refs/heads/signed"]);
  expect(now).toBe(moved.get("refs/heads/main") ?? "");
});

test("a branch on main's commits moves with them, and one with its own alone does not", () => {
  const now = moved.get("refs/heads/on-main") ?? "";
  expect(git(["rev-parse", `${now}^`])).toBe(moved.get("refs/heads/main") ?? "");
  expect(git(["log", "-1", "--format=%an <%ae> %s", now])).toBe(`${owner} Merge branch 'main'`);
  expect(moved.has("refs/heads/own-work")).toBe(false);
});

test("a branch that merges the old copy into the new is cleared, and a clean history stays", () => {
  for (const [ref, now] of moved) git(["update-ref", ref, now]);
  expect(scrub().size).toBe(0);
  const tree = git(["rev-parse", "main^{tree}"]);
  git(["update-ref", "refs/heads/late", git(["commit-tree", tree, "-p", at.agent, "-p", "main", "-m", "Merge"])]);
  const again = scrub();
  expect([...again.keys()]).toEqual(["refs/heads/late"]);
  expect(git(["log", "-1", "--format=%P", again.get("refs/heads/late") ?? ""])).toBe(moved.get("refs/heads/main") ?? "");
});
