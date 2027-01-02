// What the list holds (schema.sql), and how it is told: as rows, and as the
// lines website/release-index.js writes for the site, which is what
// nixos/modules/update-serve.nix reads.

export type ReleaseFile = { name: string; size: number; addresses: string[] };

/** A row without `channel`, which the database takes from the tag. */
export type Release = { tag: string; version: string; published_at: string; files: ReleaseFile[] };

/** A release's files as the site's index has them, and back. */
export class IndexText {
  static write(files: ReleaseFile[]): string {
    return files.map(({ name, size, addresses }) => `${[name, size, ...addresses].join(" ")}\n`).join("");
  }

  static read(text: string): ReleaseFile[] {
    return text
      .trimEnd()
      .split("\n")
      .map((line) => {
        const [name, size, ...addresses] = line.split(" ");
        return { name, size: Number(size), addresses };
      });
  }
}
