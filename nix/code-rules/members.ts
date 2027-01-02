// Whether a crate that lists another crate of the workspace as a dependency
// uses it. Cargo's own lint for this takes code behind a feature that is off
// for code that is not there. It does hold [workspace.dependencies] (Cargo.toml).

import { type TreeFinding, TreeRule } from "./tree.ts";

type Table = Record<string, unknown>;

export class Members {
  private readonly names = new Map<string, string>();

  /** `manifests` by path, and the text of each Rust file by path. */
  constructor(
    private readonly manifests: Map<string, Table>,
    private readonly code: Map<string, string>,
  ) {
    for (const manifest of manifests.values()) {
      const name = (manifest.package as Table | undefined)?.name;
      const library = (manifest.lib as Table | undefined)?.name ?? name;
      if (name !== undefined) this.names.set(String(name), String(library));
    }
  }

  /** Each dependency of a manifest, also those of one target only. */
  private static dependencies(manifest: Table): [string, Table][] {
    const targets = Object.values((manifest.target as Table | undefined) ?? {});
    const tables = [manifest, ...(targets as Table[])];
    return tables
      .flatMap((table) => [table.dependencies, table["dev-dependencies"], table["build-dependencies"]])
      .flatMap((table) => Object.entries((table as Table | undefined) ?? {}))
      .map(([name, value]) => [name, typeof value === "object" && value !== null ? (value as Table) : {}]);
  }

  private static folder(manifest: string): string {
    return manifest.slice(0, -"Cargo.toml".length);
  }

  /** The Rust code of each package, without that of a package inside it. */
  private sources(): Map<string, string[]> {
    const folders = [...this.manifests.keys()].map(Members.folder).sort((one, other) => other.length - one.length);
    const sources = new Map<string, string[]>();
    for (const [path, text] of this.code) {
      const folder = folders.find((folder) => path.startsWith(folder));
      if (folder !== undefined) sources.set(folder, [...(sources.get(folder) ?? []), text]);
    }
    return sources;
  }

  /** The dependencies that the code and features of their crate never name. */
  unused(): TreeFinding[] {
    const sources = this.sources();
    return [...this.manifests].flatMap(([path, manifest]) => {
      const code = sources.get(Members.folder(path)) ?? [];
      const features = Object.values((manifest.features as Record<string, string[]> | undefined) ?? {}).flat();
      return Members.dependencies(manifest)
        .filter(([name, spec]) => {
          const library = this.names.get(String(spec.package ?? name));
          if (library === undefined) return false;
          const word = new RegExp(`\\b(${[name, library].map((word) => word.replaceAll("-", "_")).join("|")})\\b`);
          return !code.some((text) => word.test(text)) && !features.some((feature) => /^[^/?]+/.exec(feature)?.[0] === name);
        })
        .map(([name]) => ({ subject: `${path}: ${name}`, rule: TreeRule.UnusedMember }));
    });
  }
}
