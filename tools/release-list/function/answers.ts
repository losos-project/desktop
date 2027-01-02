import { IndexText, type Release } from "../release.ts";
import { Callers } from "./callers.ts";
import type { Database } from "./database.ts";

enum Keep {
  /** The free plan's hours do not let the database run all day. */
  Answer = 3_600_000,
  /** How long an answer that Neon could not renew is used again. */
  Failure = 60_000,
}

enum Most {
  Releases = 100,
  Body = 65_536,
}

type Kept = { releases: Release[]; until: number };

/** Answers for the list, without ever naming where Neon keeps it. */
export class Answers {
  private readonly callers = new Callers();
  private readonly kept = new Map<string | null, Kept>();
  private readonly asked = new Map<string | null, Promise<Release[]>>();

  constructor(
    private readonly database: Database,
    private readonly channels: readonly string[],
  ) {}

  async answer(request: Request): Promise<Response> {
    // Neon writes this header itself, whatever a caller sent in it.
    const caller = request.headers.get("x-forwarded-for") ?? "";
    if (!this.callers.allows(caller, Date.now())) return this.say(429, "Too many requests.");
    const path = new URL(request.url).pathname;
    try {
      if (request.method === "POST" && path === "/") return await this.add(request);
      if (request.method !== "GET") return this.say(405, "Only GET.");
      return await this.read(path);
    } catch (error) {
      console.error(`release-list: ${error}`);
      return this.say(502, "The list cannot be read.");
    }
  }

  // `/` and `/nightly` are rows, `/nightly/index` the newest one's lines.
  private async read(path: string): Promise<Response> {
    const [channel, view, ...more] = path.slice(1).split("/");
    const known = channel === "" ? view === undefined : this.channels.includes(channel);
    if (!known || more.length > 0 || (view !== undefined && view !== "index")) return this.say(404, "No such list.");
    const releases = await this.newest(channel || null);
    if (view === undefined) return Response.json(releases, { headers: this.headers() });
    if (releases.length === 0) return this.say(404, "No release in this channel.");
    return new Response(IndexText.write(releases[0].files), { headers: this.headers() });
  }

  private async newest(channel: string | null): Promise<Release[]> {
    const kept = this.kept.get(channel);
    if (kept && Date.now() < kept.until) return kept.releases;
    const running = this.asked.get(channel) ?? this.renew(channel);
    this.asked.set(channel, running);
    try {
      return await running;
    } catch (error) {
      if (!kept) throw error;
      console.error(`release-list: an older answer, because ${error}`);
      kept.until = Date.now() + Keep.Failure;
      return kept.releases;
    } finally {
      this.asked.delete(channel);
    }
  }

  private async renew(channel: string | null): Promise<Release[]> {
    const releases = await this.database.newest(channel, Most.Releases);
    this.kept.set(channel, { releases, until: Date.now() + Keep.Answer });
    return releases;
  }

  private async add(request: Request): Promise<Response> {
    const authorization = request.headers.get("authorization");
    if (!authorization) return this.say(401, "Only the publish job adds a release.");
    const length = Number(request.headers.get("content-length") ?? Number.NaN);
    if (!(length <= Most.Body)) return this.say(413, "Too long for a release.");
    const status = await this.database.add(await request.text(), authorization);
    if (status === 401 || status === 403) return this.say(403, "Only the publish job adds a release.");
    if (status >= 400) {
      console.error(`release-list: the Data API answered ${status} to a new release`);
      return this.say(status < 500 ? 400 : 502, "The release was not added.");
    }
    this.kept.clear();
    return this.say(201, "Added.");
  }

  private headers(): HeadersInit {
    return { "cache-control": "public, max-age=300" };
  }

  private say(status: number, text: string): Response {
    return new Response(`${text}\n`, { status });
  }
}
