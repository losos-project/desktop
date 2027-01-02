import type { GitHub, Published } from "./github.ts";
import type { Manifests } from "./manifest.ts";
import type { Release } from "./release.ts";

enum Retry {
  Times = 3,
  /** Between two tries. */
  Wait = 5_000,
}

/** Brings the list up to GitHub's releases, whoever published them. */
export class Publisher {
  constructor(
    private readonly github: GitHub,
    private readonly manifests: Manifests,
    private readonly list: string,
    private readonly channels: readonly string[],
    private readonly wait: number = Retry.Wait,
  ) {}

  /** The signed releases the list does not have, oldest first. */
  async missing(): Promise<Release[]> {
    const listed = await this.listed();
    const releases: Release[] = [];
    for (const published of await this.github.releases()) {
      if (listed.has(published.tag)) continue;
      const version = await this.version(published);
      if (version) releases.unshift({ ...published, version });
    }
    return releases;
  }

  /** Adds `releases` in this job's name, and says what was refused. */
  async add(releases: Release[], audience: string): Promise<string[]> {
    if (releases.length === 0) return [];
    const authorization = `Bearer ${await this.github.identity(audience)}`;
    const refused: string[] = [];
    for (const release of releases) {
      const headers = { authorization, "content-type": "application/json" };
      const response = await this.ask(this.list, { method: "POST", headers, body: JSON.stringify(release) });
      if (response.ok) console.log(`${release.tag} is on the list.`);
      else refused.push(`${release.tag}: ${response.status} ${(await response.text()).trim()}`);
    }
    return refused;
  }

  // The whole list is its newest hundred, and a yearly release is soon older.
  private async listed(): Promise<Set<string>> {
    const tags = new Set<string>();
    for (const channel of this.channels) {
      const response = await this.ask(new URL(channel, this.list));
      if (!response.ok) throw new Error(`release-list: the list's ${channel} releases: ${response.status}`);
      for (const { tag } of (await response.json()) as Release[]) tags.add(tag);
    }
    return tags;
  }

  // Neon starts the function when it is asked, and now and then that fails. A
  // release sent twice is added once, so asking again is safe.
  private async ask(address: string | URL, request?: RequestInit): Promise<Response> {
    for (let left = Retry.Times; ; left--) {
      const response = await fetch(address, request);
      if (response.status < 500 || left === 0) return response;
      await Bun.sleep(this.wait);
    }
  }

  // Releases from before the release key have no signature, and no version here.
  private async version({ tag, files }: Published): Promise<string | null> {
    const [manifest, signature] = ["SHA256SUMS", "SHA256SUMS.sig"].map(
      (wanted) => files.find(({ name }) => name === wanted)?.addresses[0],
    );
    if (!manifest || !signature) return null;
    const version = await this.manifests.version(await this.bytes(manifest), await this.bytes(signature));
    if (!version) console.log(`::warning::${tag} is not signed with the release key, and is not listed.`);
    return version;
  }

  private async bytes(address: string): Promise<Uint8Array> {
    const response = await fetch(address);
    if (!response.ok) throw new Error(`release-list: ${address}: ${response.status}`);
    return await response.bytes();
  }
}
