import type { Release } from "../release.ts";

enum Wait {
  /** One request to Neon, which may have to start the database first. */
  Request = 20_000,
  /** How long before its end a token is no longer used. */
  Token = 60_000,
}

/** The list in Neon, read and added to through its Data API. */
export class Database {
  private token = "";
  private tokenEnds = 0;

  constructor(
    private readonly api: string,
    private readonly auth: string,
  ) {}

  /** The newest releases, of one channel or of all. */
  async newest(channel: string | null, limit: number): Promise<Release[]> {
    const query = new URLSearchParams({
      select: "tag,channel,version,published_at,files",
      order: "version.desc,published_at.desc",
      limit: String(limit),
    });
    if (channel) query.set("channel", `eq.${channel}`);
    const response = await this.ask(`${this.api}/releases?${query}`, {
      headers: { authorization: `Bearer ${await this.anonymous()}` },
    });
    if (!response.ok) throw new Error(`the Data API answered ${response.status}`);
    return (await response.json()) as Release[];
  }

  /**
   * Adds the release in `body` in the caller's own name. The database decides
   * who may (schema.sql), and a release it has already stays as it is.
   */
  async add(body: string, authorization: string): Promise<number> {
    const response = await this.ask(`${this.api}/releases`, {
      method: "POST",
      headers: {
        authorization,
        "content-type": "application/json",
        prefer: "resolution=ignore-duplicates,return=minimal",
      },
      body,
    });
    return response.status;
  }

  // Neon Auth gives this token to anyone. It may only read the list.
  private async anonymous(): Promise<string> {
    if (Date.now() < this.tokenEnds - Wait.Token) return this.token;
    const response = await this.ask(`${this.auth}/token/anonymous`, {});
    if (!response.ok) throw new Error(`Neon Auth answered ${response.status}`);
    const { token, expires_at } = (await response.json()) as { token: string; expires_at: number };
    this.token = token;
    this.tokenEnds = expires_at * 1000;
    return token;
  }

  private ask(url: string, request: RequestInit): Promise<Response> {
    return fetch(url, { ...request, signal: AbortSignal.timeout(Wait.Request) });
  }
}
