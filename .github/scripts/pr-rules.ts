#!/usr/bin/env bun
// pr-rules: holds a pull request's title and description to
// .github/pull_request_template.md and the rules in CLAUDE.md.
//
//   bun .github/scripts/pr-rules.ts NUMBER                    read it from GitHub
//   bun .github/scripts/pr-rules.ts --file BODY.md "TITLE"    check a draft
//
// The text is read when this runs, not from the event, so after an edit a
// re-run of the job is enough. A bot's pull request answers for its title
// alone. pr-rules.yml runs this on every edit.
import { PullText, Template } from "./pr-text.ts";

type Pull = { title: string; body: string | null; user: { type: string }; head: { ref: string } };

class PullRules {
  private async fromGitHub(number: string): Promise<Pull> {
    if (!/^[1-9][0-9]*$/.test(number)) throw new Error("pr-rules: give a pull request's number, or --file BODY TITLE");
    const repo = Bun.env.GITHUB_REPOSITORY ?? "";
    const headers: Record<string, string> = { Accept: "application/vnd.github+json" };
    if (Bun.env.GH_TOKEN) headers.Authorization = `Bearer ${Bun.env.GH_TOKEN}`;
    const answer = await fetch(`https://api.github.com/repos/${repo}/pulls/${number}`, { headers });
    if (!answer.ok) throw new Error(`pr-rules: GitHub answered ${answer.status} for #${number}`);
    return (await answer.json()) as Pull;
  }

  private async read(args: string[]): Promise<Pull> {
    const [first = "", path = "", title = ""] = args;
    if (first !== "--file") return this.fromGitHub(first);
    return { title, body: await Bun.file(path).text(), user: { type: "User" }, head: { ref: "" } };
  }

  async run(args: string[]): Promise<void> {
    const pull = await this.read(args);
    const template = new Template(await Bun.file(`${import.meta.dir}/../pull_request_template.md`).text());
    const bot = pull.user.type === "Bot" || /^(bot|dependabot)\//.test(pull.head.ref);
    const problems = new PullText(pull.title, pull.body ?? "", template).check(bot);
    if (problems.length === 0) return console.log("pr-rules: the title and the description follow the template");
    console.error("pr-rules: edit the pull request so that:");
    for (const problem of problems) console.error(Bun.env.GITHUB_ACTIONS ? `::error::${problem}` : `  ${problem}`);
    process.exitCode = 1;
  }
}

await new PullRules().run(Bun.argv.slice(2));
