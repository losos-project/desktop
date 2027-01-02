import website from "../../website/release-index.js";
import { IndexText, type ReleaseFile } from "./release.ts";

type Listed = {
  tag_name: string;
  draft: boolean;
  published_at: string;
  assets: { name: string; size: number; browser_download_url: string }[];
};

export type Published = { tag: string; published_at: string; files: ReleaseFile[] };

/** What GitHub says: a repository's releases, and who this job is. */
export class GitHub {
  constructor(private readonly environment: Record<string, string | undefined>) {}

  /** The newest releases of a channel, each with its files. */
  async releases(): Promise<Published[]> {
    const { GITHUB_API_URL: api, GITHUB_REPOSITORY: repository, GH_TOKEN: token } = this.environment;
    const response = await fetch(`${api}/repos/${repository}/releases?per_page=100`, {
      headers: { accept: "application/vnd.github+json", ...(token && { authorization: `Bearer ${token}` }) },
    });
    if (!response.ok) throw new Error(`release-list: ${repository}'s releases: ${response.status}`);
    const published: Published[] = [];
    for (const release of (await response.json()) as Listed[]) {
      const text = website.channel(release) && website.index(release);
      if (text) published.push({ tag: release.tag_name, published_at: release.published_at, files: IndexText.read(text) });
    }
    return published;
  }

  /** A token GitHub signs for this job alone, good for one `audience`. */
  async identity(audience: string): Promise<string> {
    const { ACTIONS_ID_TOKEN_REQUEST_URL: url, ACTIONS_ID_TOKEN_REQUEST_TOKEN: token } = this.environment;
    if (!url) throw new Error("release-list: this job has no `id-token: write`");
    const response = await fetch(`${url}&audience=${audience}`, { headers: { authorization: `Bearer ${token}` } });
    if (!response.ok) throw new Error(`release-list: GitHub gave no token: ${response.status}`);
    return ((await response.json()) as { value: string }).value;
  }
}
