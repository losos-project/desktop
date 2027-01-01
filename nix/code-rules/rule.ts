// The rules nix/check-rules.ts holds, by the names the baselines use.

export enum Rule {
  LongDocComment = "long-doc-comment",
  Constant = "constant",
  OpenField = "open-field",
  InlineTest = "inline-test",
  NodeApi = "node-api",
  LintSilencer = "lint-silencer",
  EmDash = "em-dash",
  PrivateLink = "private-link",
}

export type Counts = Partial<Record<Rule, number>>;

/** What a rule asks for, and where its old findings are kept. */
export class Rules {
  static all(): Rule[] {
    return Object.values(Rule);
  }

  /** The first two are in nix/code-rules.json, file by file; the others are
   *  debt, kept per area, which may follow code to another file. */
  static isDebt(rule: string): boolean {
    return rule !== Rule.LongDocComment && rule !== Rule.Constant;
  }

  static explain(rule: Rule): string {
    switch (rule) {
      case Rule.LongDocComment:
        return "a doc comment is at most five lines";
      case Rule.Constant:
        return "no SCREAMING_CASE top-level const; use an enum";
      case Rule.OpenField:
        return "a class's fields are private; other code goes through methods";
      case Rule.InlineTest:
        return "tests live in their own files (*.test.ts or tests/)";
      case Rule.NodeApi:
        return "the JS packages use Bun's and the web's APIs, never Node's";
      case Rule.LintSilencer:
        return "no comment that silences a linter or type checker";
      case Rule.EmDash:
        return "no em dash in prose, comments or messages";
      case Rule.PrivateLink:
        return "no link to a chat session and no path outside the repository";
    }
  }
}

/** The findings of one file while it is read. */
export class Tally {
  private readonly counts: Counts = {};

  add(rule: Rule, times = 1): void {
    if (times > 0) this.counts[rule] = (this.counts[rule] ?? 0) + times;
  }

  found(): Counts {
    return { ...this.counts };
  }
}
