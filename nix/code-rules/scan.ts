// The scanners behind nix/check-rules.ts: each reads one source file and
// counts where it breaks a code rule. They read lines, not a syntax tree.
// An odd file can be misread; the counts stay stable, which is what the
// baseline needs.
import { ClassScanner } from "./classes.ts";
import { type Counts, Rule, Tally } from "./rule.ts";
import { TextScanner } from "./text.ts";

enum Limit {
  DocCommentLines = 5,
}

export class ScriptScanner {
  private readonly classes = new ClassScanner();

  private countLongDocComments(lines: string[], tally: Tally): void {
    let start = -1;
    lines.forEach((line, index) => {
      if (start < 0 && /^\s*\/\*\*/.test(line)) start = index;
      if (start >= 0 && line.includes("*/")) {
        if (index - start + 1 > Limit.DocCommentLines) tally.add(Rule.LongDocComment);
        start = -1;
      }
    });
  }

  // A top-level constant: a SCREAMING_CASE `const` at the start of a line.
  private countConstants(lines: string[], tally: Tally): void {
    const item = /^(export\s+)?const\s+[A-Z][A-Z0-9_]*\s*[:=]/;
    tally.add(Rule.Constant, lines.filter((line) => item.test(line)).length);
  }

  // Nothing lints or type checks here but Bun, so a comment that silences
  // another linter hides a warning nobody reads.
  private countSilencers(lines: string[], tally: Tally): void {
    const silencer = /(\/\/|\/\*)\s*(eslint-disable|@ts-(ignore|nocheck|expect-error)|biome-ignore|prettier-ignore)/;
    tally.add(Rule.LintSilencer, lines.filter((line) => silencer.test(line)).length);
  }

  // The JS packages use Bun's and the web's APIs. Scripts elsewhere may not.
  private countNodeApis(path: string, lines: string[], tally: Tally): void {
    if (!/^(proxy|website)\//.test(path)) return;
    const api = /(from|import)\s*\(?\s*["']node:|\brequire\(\s*["']|\bprocess\.[a-z]|\bBuffer\.[a-z]/;
    const code = lines.filter((line) => !/^\s*(\/\/|\*|\/\*)/.test(line));
    tally.add(Rule.NodeApi, code.filter((line) => api.test(line)).length);
  }

  private countInlineTests(path: string, text: string, tally: Tally): void {
    if (/(^|\/)(tests?|__tests__)\/|\.(test|unit|browser|spec)\.[a-z]+$/.test(path)) return;
    if (/from\s*["']bun:test["']/.test(text)) tally.add(Rule.InlineTest);
  }

  scan(text: string, path: string, tally: Tally): void {
    const lines = text.split("\n");
    this.countLongDocComments(lines, tally);
    this.countConstants(lines, tally);
    this.countSilencers(lines, tally);
    this.countNodeApis(path, lines, tally);
    this.countInlineTests(path, text, tally);
    tally.add(Rule.OpenField, this.classes.openFields(text).length);
  }
}

/** Counts every rule that applies to one file, by its path. */
export class FileScanner {
  private readonly script = new ScriptScanner();
  private readonly text = new TextScanner();

  private isScript(path: string): boolean {
    return /\.(ts|tsx)$/.test(path) && !path.endsWith(".d.ts");
  }

  reads(path: string): boolean {
    return this.isScript(path) || this.text.reads(path);
  }

  scan(path: string, text: string): Counts {
    const tally = new Tally();
    if (this.isScript(path)) this.script.scan(text, path, tally);
    if (this.text.reads(path)) this.text.scan(text, path, tally);
    return tally.found();
  }
}
