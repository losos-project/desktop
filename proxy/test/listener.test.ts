// The proxy over real HTTP, as Render and CI run it.
import { test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import type { AddressInfo } from "node:net";
import { Counts } from "../lib/counts.ts";
import { handler, type Handler } from "../lib/handler.ts";
import { listener } from "../lib/listener.ts";
import { BLOBS, D3, core, env, registry } from "./fakes.ts";
import { signer, wanted } from "./tokens.ts";

async function serve(t: TestContext, handle: Handler): Promise<string> {
  const server = listener(handle);
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  t.after(() => server.close());
  return `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
}

test("a ping's token and body reach the count, and an older ping ends well", async (t) => {
  const counts = new Counts();
  const at = await serve(t, handler(core, env, registry(), counts, signer));
  const today = new Date().toISOString().slice(0, 10);
  const { blinded, token } = wanted(today);
  const signed = await fetch(`${at}/ping/tokens`, { method: "POST", body: new Uint8Array(2048).map((_, index) => blinded[index % 256]) });
  const authorization = `Bearer ${token(new Uint8Array(await signed.arrayBuffer()).subarray(0, 256))}`;
  const response = await fetch(`${at}/ping`, { method: "POST", body: "PING", headers: { authorization } });
  assert.deepEqual([response.status, await response.text()], [200, "PONG"]);
  assert.equal((await fetch(`${at}/ping`, { method: "POST", body: "id=a\narch=x86_64\n".repeat(5000) })).status, 200);
  assert.equal(counts.size(`pings:${today}`), 1);
});

test("a body that is too long is refused", async (t) => {
  const at = await serve(t, handler(core, env, registry(), new Counts(), signer));
  assert.equal((await fetch(`${at}/ping/tokens`, { method: "POST", body: "x".repeat(5000) })).status, 400);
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
