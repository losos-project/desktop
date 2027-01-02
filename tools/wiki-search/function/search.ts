import { Callers } from "../../release-list/function/callers.ts";
import { find } from "../../../website/src/search/find.js";
import { Answer } from "./answer.tsx";
import type { Index } from "./pages.ts";

enum Most {
  Body = 1024,
  Query = 100,
}

/** Answers a search with a page. What was searched for is never written down. */
export class Search {
  private readonly callers = new Callers();

  constructor(private readonly index: Index) {}

  async answer(request: Request): Promise<Response> {
    // The search page has the field, and every article under it.
    if (request.method !== "POST") return Response.redirect(this.index.address("search").href, 303);
    // Neon writes this header itself, whatever a caller sent in it.
    const caller = request.headers.get("x-forwarded-for") ?? "";
    if (!this.callers.allows(caller, Date.now())) return this.page(429, Answer.says("Too many searches. Try again in a minute."));
    const length = Number(request.headers.get("content-length") ?? Number.NaN);
    if (!(length <= Most.Body)) return this.page(413, Answer.says("Too long to search for."));
    const query = new URLSearchParams(await request.text()).get("q") ?? "";
    try {
      const { pages, styles } = await this.index.read();
      return this.page(200, new Answer((of) => this.index.address(of).href, styles).found(find(pages, query.slice(0, Most.Query))));
    } catch (error) {
      console.error(`wiki-search: ${error}`);
      return this.page(502, Answer.says("The search does not work right now. Every article is listed below."));
    }
  }

  private page(status: number, html: string): Response {
    const { origin } = this.index.address("");
    const headers = {
      "content-type": "text/html; charset=utf-8",
      "content-security-policy": `default-src 'none'; style-src ${origin}; font-src ${origin}; img-src data: ${origin}; base-uri 'none'; form-action 'none'`,
      "cache-control": "no-store",
      "referrer-policy": "no-referrer",
      "x-content-type-options": "nosniff",
      "x-robots-tag": "noindex",
    };
    return new Response(html, { status, headers });
  }
}
