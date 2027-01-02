// The function as it is deployed, against a stand-in for the wiki.
import { $ } from "bun";
import { afterAll, beforeAll, expect, test } from "bun:test";

const lines = ["Turn it on <here> & now."];
const pages = [{ section: "The system", title: "Secure Boot", to: "/secure-boot", parts: [{ lines }] }];
let works = true;
const wiki = Bun.serve({
  port: 0,
  fetch: () => (works ? Response.json({ styles: ["/desktop/assets/css/styles.css"], pages }) : new Response(null, { status: 503 })),
});
type Handler = { fetch: (request: Request) => Promise<Response> };
let work = "";
let handler: Handler;
const load = async (name: string): Promise<Handler> => {
  await $`cp ${work}/index.mjs ${work}/${name}.mjs`;
  return (await import(`${work}/${name}.mjs`)).default;
};
const ask = (body: string, by = handler, caller = "192.0.2.1") =>
  by.fetch(new Request("https://search.test/", { method: "POST", body, headers: { "content-length": String(body.length), "x-forwarded-for": caller } }));

beforeAll(async () => {
  process.env.SITE = `${wiki.url}desktop/`;
  work = (await $`mktemp -d`.text()).trim();
  await $`${import.meta.dir}/../build ${work}/out.zip && unzip -q ${work}/out.zip -d ${work}`;
  handler = await load("first");
});
afterAll(async () => {
  await $`rm -r ${work}`;
  await wiki.stop(true);
});

test("what is found is drawn with the wiki's rows, style and addresses", async () => {
  const answer = await ask("q=boot");
  const html = await answer.text();
  expect(html).toStartWith("<!doctype html><html");
  expect(html).toContain(`<link rel="stylesheet" href="${wiki.url}desktop/assets/css/styles.css">`);
  expect(html).toContain(`href="${wiki.url}desktop/secure-boot" target="_top"`);
  expect(html).toContain("Turn it on &lt;here&gt; &amp; now.");
  expect(html).not.toContain("<script");
  expect(answer.headers.get("cache-control")).toBe("no-store");
});

test("nothing that was searched for is in the answer", async () => {
  const html = await (await ask(`q=${encodeURIComponent('<img src="x">')}`)).text();
  expect(html).toContain("Nothing found");
  expect(html).not.toContain("img");
});

test("a visit without a search goes to the search page", async () => {
  const answer = await handler.fetch(new Request("https://search.test/"));
  expect(answer.status).toBe(303);
  expect(answer.headers.get("location")).toBe(`${wiki.url}desktop/search`);
});

test("a long body and a caller who asks too often are turned away", async () => {
  expect((await ask(`q=${"a".repeat(2000)}`)).status).toBe(413);
  const many = await Promise.all(Array.from({ length: 130 }, () => ask("q=boot", handler, "192.0.2.2")));
  expect(many.at(-1)?.status).toBe(429);
});

test("without the wiki's index it says so, and keeps one it has", async () => {
  works = false;
  const fresh = await load("second");
  const answer = await ask("q=boot", fresh);
  expect(answer.status).toBe(502);
  expect(await answer.text()).toContain("Every article is listed below.");
  expect((await ask("q=boot")).status).toBe(200);
  works = true;
});
