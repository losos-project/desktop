// What goes from a commit's message. The rules are those of LosOS's
// .github/scripts/scrub-message.py (dasmatus/losos), and take the credit
// lines of every bot in people.json, not of one agent.
import type { People } from "./people.ts";

/** Takes credits and session links out of a commit's message. */
export class MessageScrub {
  private readonly credits = [
    /^<!-- c(?:cr|laude)-projects-attribution:[^\n]*\n?/gim,
    /^_requested by [^\n]*\[project\s+thread\]\([^)]*\)_?[ \t]*\n?/gim,
    /^(?:-{3,}\n)?_?(?:🤖 )?generated (?:with|by)\s+\[claude\s+code\]\([^)]*\)_?[ \t]*\n?/gim,
    /^claude-session:[^\n]*\n?/gim,
    /^https:\/\/claude\.ai\/code\/\S*[ \t]*\n?/gim,
    /[ \t]*\(?https:\/\/claude\.ai\/code\/[^\s)]+\)?/gi,
  ];

  constructor(private readonly people: People) {}

  /** The message as it came when no rule fits, to the byte. */
  clean(message: string): string {
    let text = message.replace(
      /^(co-authored|signed-off)-by:([^<\n]*)<([^>\n]*)>[^\n]*(?:\n|$)/gim,
      (line, kind, name, address) => {
        // The owner is the author already. A person's signature stays.
        const again = /^co/i.test(kind) && this.people.isOwner(name);
        return again || this.people.isBot(address) ? "" : line;
      },
    );
    for (const credit of this.credits) text = text.replace(credit, "");
    text = this.withoutBranches(text);
    return text === message ? message : `${text.replace(/\n{3,}/g, "\n\n").trimEnd()}\n`;
  }

  // GitHub and git name the branch that was merged, or merged into.
  private withoutBranches(text: string): string {
    const agents = "(?:claude|copilot|cursor|dependabot)";
    return text
      .replace(new RegExp(`^(Merge pull request #\\d+) from [^/\\s]+/${agents}/\\S+$`, "gm"), "$1")
      .replace(new RegExp(`^(Merge .+) into ${agents}/\\S+$`, "gm"), "$1");
  }
}
