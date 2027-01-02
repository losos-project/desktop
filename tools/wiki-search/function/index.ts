// The Neon Function that answers the wiki's search for a browser without
// JavaScript (docs/wiki.md, "The search").
import { Index } from "./pages.ts";
import { Search } from "./search.ts";

const site = process.env.SITE;
if (!site) throw new Error("wiki-search: SITE has to say where the wiki is");
const search = new Search(new Index(new URL(site)));

export default { fetch: (request: Request) => search.answer(request) };
