// The proxy over real HTTP, as Render and CI run it.
import { test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import { handler, type Handler } from "../lib/handler.ts";
import { listener } from "../lib/listener.ts";
import { BLOBS, D3, ID, core, env, memory, registry } from "./fakes.ts";

async function serve(t: TestContext, handle: Handler): Promise<string> {
  const server = listener(handle);
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  t.after(() => server.close());
  return `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
}

test("a ping's body reaches the count", async (t) => {
  const sets = new Map<string, Set<string>>();
  const at = await serve(t, handler(core, env, registry(), memory(sets)));
  const response = await fetch(`${at}/ping`, {
    method: "POST",
    body: `id=${ID}\narch=x86_64\n`,
    headers: { "cf-ipcountry": "SK" },
  });
  assert.equal(response.status, 200);
  assert.equal(((await response.json()) as { region: string }).region, "eu");
  assert.equal(sets.get(`actives:${new Date().toISOString().slice(0, 7)}:eu`)!.size, 1);
});

test("a body that is too long is refused", async (t) => {
  const at = await serve(t, handler(core, env, registry(), memory(new Map())));
  assert.equal((await fetch(`${at}/ping`, { method: "POST", body: "x".repeat(600) })).status, 413);
});

test("a file and a redirect go out as the handler answers them", async (t) => {
  const at = await serve(t, handler(core, env, registry()));
  const sums = await fetch(`${at}/updates/nightly/x86_64/SHA256SUMS`);
  assert.equal(await sums.text(), BLOBS[D3]);
  const image = await fetch(`${at}/updates/nightly/x86_64/losos-desktop_1_x86_64.efi`, { redirect: "manual" });
  assert.equal(image.status, 302);
});

test("a handler that fails is a 502, and the next request is still answered", async (t) => {
  let calls = 0;
  const at = await serve(t, async () => {
    calls += 1;
    if (calls === 1) throw new Error("dropped");
    return new Response("ok");
  });
  assert.equal((await fetch(at)).status, 502);
  assert.equal(await (await fetch(at)).text(), "ok");
});
