// The function against a stand-in for Neon.
import { afterAll, beforeEach, expect, test } from "bun:test";
import { Answers } from "../function/answers.ts";
import { Callers } from "../function/callers.ts";
import { Database } from "../function/database.ts";

const files = [
  { name: "SHA256SUMS", size: 10, addresses: ["https://x.test/SHA256SUMS-x86_64"] },
  { name: "os_1_usr.raw.xz", size: 7, addresses: ["https://x.test/a.part-00", "https://x.test/a.part-01"] },
];
const row = { tag: "nightly-20270101T0815", version: "20270101.081516", published_at: "2027-01-01T09:00:00Z", files };
const asked: string[] = [];
let broken = false;

const neon = Bun.serve({
  port: 0,
  async fetch(request) {
    const { pathname, searchParams } = new URL(request.url);
    asked.push(`${request.method} ${pathname}`);
    if (broken) return new Response("secret-address", { status: 500 });
    if (pathname === "/auth/token/anonymous") return Response.json({ token: "anyone", expires_at: Date.now() / 1000 + 3600 });
    const caller = request.headers.get("authorization");
    if (request.method === "POST") return new Response(null, { status: caller === "Bearer job" ? 201 : 401 });
    if (caller !== "Bearer anyone") return new Response(null, { status: 401 });
    const channel = searchParams.get("channel");
    return Response.json(!channel || channel === "eq.nightly" ? [row] : []);
  },
});
let answers: Answers;
const ask = (path: string, init?: RequestInit) => answers.answer(new Request(`https://list.test${path}`, init));
const post = (body: string, authorization?: string) =>
  ask("/", { method: "POST", body, headers: { "content-length": String(body.length), ...(authorization && { authorization }) } });

beforeEach(() => {
  broken = false;
  asked.length = 0;
  answers = new Answers(new Database(`${neon.url}api`, `${neon.url}auth`), ["nightly", "yearly"]);
});
afterAll(() => neon.stop(true));

test("a channel's index has the lines of the site's", async () => {
  const lines = "SHA256SUMS 10 https://x.test/SHA256SUMS-x86_64\nos_1_usr.raw.xz 7 https://x.test/a.part-00 https://x.test/a.part-01\n";
  expect(await (await ask("/nightly/index")).text()).toBe(lines);
});

test("the list is told as rows, whole or for a channel", async () => {
  expect(await (await ask("/")).json()).toEqual([row]);
  expect(await (await ask("/nightly")).json()).toEqual([row]);
  expect(await (await ask("/yearly")).json()).toEqual([]);
});

test("nothing else is there", async () => {
  for (const path of ["/yearly/index", "/daily", "/daily/index", "/nightly/", "/nightly/index/x", "//index"]) {
    expect((await ask(path)).status).toBe(404);
  }
  expect((await ask("/nightly", { method: "DELETE" })).status).toBe(405);
});

test("the database is asked once, and its last answer outlives it", async () => {
  await Promise.all([ask("/nightly/index"), ask("/nightly/index"), ask("/nightly")]);
  expect(asked).toEqual(["GET /auth/token/anonymous", "GET /api/releases"]);
});

test("an answer never says where the database is", async () => {
  broken = true;
  const response = await ask("/nightly/index");
  expect([response.status, await response.text()]).toEqual([502, "The list cannot be read.\n"]);
});

test("only the publish job adds, and the next answer is new", async () => {
  await ask("/nightly");
  expect((await post("{}")).status).toBe(401);
  expect((await post("{}", "Bearer someone")).status).toBe(403);
  expect((await post("x".repeat(70_000), "Bearer job")).status).toBe(413);
  expect((await post("{}", "Bearer job")).status).toBe(201);
  asked.length = 0;
  await ask("/nightly");
  expect(asked).toEqual(["GET /api/releases"]);
});

test("a caller is stopped after 120 requests in a minute, and no one else", () => {
  const callers = new Callers();
  for (let count = 0; count < 120; count++) expect(callers.allows("2001:db8:1:2::3", 1e6)).toBe(true);
  expect(callers.allows("2001:db8:1:2:9::4", 1e6)).toBe(false);
  expect(callers.allows("2001:db8:1:3::3", 1e6)).toBe(true);
  expect(callers.allows("2001:db8:1:2::3", 1e6 + 60_000)).toBe(true);
});
