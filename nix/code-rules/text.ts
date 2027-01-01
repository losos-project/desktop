// Counts what public text must not hold. Everything in the repository is
// public: prose, comments, messages and the words on a page.
import { Rule, type Tally } from "./rule.ts";

enum Sign {
  EmDash = "\u2014",
}

export class TextScanner {
  reads(path: string): boolean {
    return /\.(md|mdx|rs|ts|tsx|js|mjs|cjs|css|html|nix|py|sh|sol|toml|ya?ml|graphql|bend)$/.test(path);
  }

  // A dash alone in quotes or in a table cell stands for "nothing here".
  private emDashes(text: string): number {
    const placeholder = new RegExp(`(["'\`>|]\\s*)${Sign.EmDash}(?=\\s*["'\`<|])`, "g");
    return text.replace(placeholder, "$1").split(Sign.EmDash).length - 1;
  }

  scan(text: string, _path: string, tally: Tally): void {
    tally.add(Rule.EmDash, this.emDashes(text));
    const links = /claude\.ai\/(code\/(session|project)|chat)[\/_]|\/mnt\/project-files/g;
    tally.add(Rule.PrivateLink, [...text.matchAll(links)].length);
  }
}
