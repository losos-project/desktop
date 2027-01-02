// The rules about the tree itself, not about what is in one source file:
// what may be kept in the repository, which tools may judge it, and what it
// may depend on.

export enum TreeRule {
  FileType = "file-type",
  LockFile = "lock-file",
  Workspace = "workspace",
  OutsideLinter = "outside-linter",
  Dependency = "dependency",
  UnusedMember = "unused-member",
}

type Manifest = Record<string, unknown>;

/** One thing found: the file or dependency, and the rule it breaks. */
export type TreeFinding = { subject: string; rule: TreeRule };

export class TreeRules {
  static explain(rule: TreeRule): string {
    switch (rule) {
      case TreeRule.FileType:
        return "the repository holds code, Markdown and images; no video, sound, office document, archive or disk image";
      case TreeRule.LockFile:
        return "one Cargo.lock and one bun.lock, both at the root";
      case TreeRule.Workspace:
        return "every package.json is in the root's workspaces";
      case TreeRule.OutsideLinter:
        return "only Bun and Cargo lint this repository";
      case TreeRule.Dependency:
        return 'a new dependency says why it is needed, under "why" in nix/tree-rules.json';
      case TreeRule.UnusedMember:
        return "a crate lists another crate of the workspace only when its code uses it; take the line out";
    }
  }

  static fileTypes(paths: string[]): TreeFinding[] {
    const refused =
      /\.(mp4|webm|mov|mkv|avi|wav|mp3|ogg|flac|m4a|pdf|docx?|xlsx?|pptx?|od[tspg]|paper|slides|iso|qcow2|img|vmdk|zip|gz|xz|zst|bz2|7z|tar|jar|exe|dll|so|dylib|onnx|bin)$/i;
    return paths.filter((path) => refused.test(path)).map((subject) => ({ subject, rule: TreeRule.FileType }));
  }

  static lockFiles(paths: string[]): TreeFinding[] {
    const lock = /(^|\/)(Cargo\.lock|bun\.lockb?|package-lock\.json|npm-shrinkwrap\.json|yarn\.lock|pnpm-lock\.yaml|deno\.lock)$/;
    return paths
      .filter((path) => lock.test(path) && path !== "Cargo.lock" && path !== "bun.lock")
      .map((subject) => ({ subject, rule: TreeRule.LockFile }));
  }

  static workspaces(paths: string[], members: string[]): TreeFinding[] {
    return paths
      .filter((path) => path.endsWith("/package.json") && !path.includes("/vendor/"))
      .filter((path) => !members.includes(path.slice(0, -"/package.json".length)))
      .map((subject) => ({ subject, rule: TreeRule.Workspace }));
  }

  /** Whether a file that starts programs is one to read for linters. */
  static startsPrograms(path: string): boolean {
    return /(\.nix|\.ya?ml|(^|\/)package\.json|\.sh)$/.test(path);
  }

  /** A linter, formatter or type checker of another toolchain, outside a
   *  comment. */
  static runsLinter(text: string): boolean {
    const tool =
      /\b(eslint|prettier|biome (check|lint|ci|format)|oxlint|stylelint|markdownlint|nixfmt|alejandra|deadnix|statix|ruff|flake8|pylint|mypy|yamllint|tsgo|tsc)(?=\s|["';)]|$)(?!=)/;
    return text.split("\n").some((line) => !/^\s*(#|\/\/|\*)/.test(line) && !line.includes("clocksource") && tool.test(line));
  }

  /** The packages one Cargo.toml takes from outside the repository. */
  static cargoDependencies(manifest: Manifest): string[] {
    const tables: unknown[] = [];
    const collect = (table: Manifest | undefined): void => {
      for (const key of ["dependencies", "dev-dependencies", "build-dependencies"]) tables.push(table?.[key]);
    };
    collect(manifest);
    collect(manifest.workspace as Manifest | undefined);
    Object.values((manifest.target as Manifest | undefined) ?? {}).forEach((target) => collect(target as Manifest));
    return tables.flatMap((table) => Object.entries((table as Manifest | undefined) ?? {})).flatMap(([name, value]) => {
      const spec = typeof value === "object" && value !== null ? (value as Manifest) : {};
      const ours = spec.path !== undefined || spec.workspace === true || String(spec.git ?? "").includes("/losos-project/");
      return ours ? [] : [`cargo:${String(spec.package ?? name)}`];
    });
  }

  /** The packages one package.json takes from outside the repository. */
  static bunDependencies(manifest: Manifest): string[] {
    return ["dependencies", "devDependencies", "optionalDependencies"]
      .flatMap((key) => Object.entries((manifest[key] as Record<string, string> | undefined) ?? {}))
      .filter(([, version]) => !/^(workspace:|file:|link:)/.test(version))
      .map(([name]) => `bun:${name}`);
  }
}
