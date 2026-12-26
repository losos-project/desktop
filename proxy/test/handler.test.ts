// The proxy against a fake GHCR: the real module, the real handler, and a
// fetch that answers the way the registry does.
import { test } from "node:test";
import assert from "node:assert/strict";
import { handler } from "../lib/handler.ts";
import { BLOBS, D2, D3, HASH, NAR, NARINFO, SIGNATURE, core, env, get, registry, type Logged } from "./fakes.ts";

test("nix-cache-info needs no registry", async () => {
  const log: Logged[] = [];
  const response = await get(handler(core, env, registry(log)), "nix-cache-info");
  assert.equal(response.status, 200);
  assert.match(await response.text(), /^StoreDir: \/nix\/store\n/);
  assert.equal(log.length, 0);
});

test("a narinfo comes back with its URL pointing at the proxy", async () => {
  const response = await get(handler(core, env, registry()), `${HASH}.narinfo`);
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "text/x-nix-narinfo");
  assert.equal(await response.text(), NARINFO.replace("URL: nar/", `URL: nar/${HASH}/`));
});

test("a NAR is a redirect to the registry's storage, never streamed", async () => {
  const response = await get(handler(core, env, registry()), `nar/${HASH}/${NAR}`);
  assert.equal(response.status, 302);
  assert.equal(response.headers.get("location"), `https://blob.example/${D2}`);
});

test("a store path not in the cache is a 404 nix can fall back on", async () => {
  const response = await get(handler(core, env, registry()), `${"a".repeat(32)}.narinfo`);
  assert.equal(response.status, 404);
});

test("sysupdate's SHA256SUMS is served inline, its images redirected", async () => {
  const h = handler(core, env, registry());
  const sums = await get(h, "updates/nightly/x86_64/SHA256SUMS");
  assert.equal(sums.status, 200);
  assert.equal(await sums.text(), BLOBS[D3]);
  const efi = await get(h, "updates/nightly/x86_64/losos-desktop_1_x86_64.efi");
  assert.equal(efi.status, 302);
});

test("SHA256SUMS.gpg comes back byte for byte", async () => {
  const response = await get(handler(core, env, registry()), "updates/nightly/x86_64/SHA256SUMS.gpg");
  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "application/pgp-signature");
  assert.deepEqual(new Uint8Array(await response.arrayBuffer()), SIGNATURE);
});

test("a build cache part is redirected, and the part after the last is a 404", async () => {
  const h = handler(core, env, registry());
  const part = await get(h, "build-cache/losos/x86_64/ccache.tar.zst.part-00");
  assert.equal(part.status, 302);
  assert.equal(part.headers.get("location"), `https://blob.example/${D2}`);
  const after = await get(h, "build-cache/losos/x86_64/ccache.tar.zst.part-01");
  assert.equal(after.status, 404);
});

test("a crafted path never reaches the registry", async () => {
  const log: Logged[] = [];
  const h = handler(core, env, registry(log));
  for (const path of ["v2/_catalog", "../x.narinfo", `nar/${HASH}/../../x`, "updates/a/b/c"]) {
    assert.equal((await get(h, path)).status, 404, path);
  }
  assert.equal(log.length, 0);
});

test("HEAD answers without a body", async () => {
  const response = await get(handler(core, env, registry()), `${HASH}.narinfo`, "HEAD");
  assert.equal(response.status, 200);
  assert.equal(await response.text(), "");
});

test("GHCR_TOKEN is only ever sent to the token endpoint", async () => {
  const log: Logged[] = [];
  const h = handler(core, { ...env, GHCR_TOKEN: "secret" }, registry(log));
  await get(h, `${HASH}.narinfo`);
  const sent = log.filter((l) => JSON.stringify(l.init).includes(btoa("token:secret")));
  assert.deepEqual(
    sent.map((l) => new URL(l.url).pathname),
    ["/token"],
  );
});

test("GHCR_USERNAME pairs with GHCR_TOKEN, as a personal access token needs", async () => {
  const log: Logged[] = [];
  const h = handler(core, { ...env, GHCR_TOKEN: "secret", GHCR_USERNAME: "someone" }, registry(log));
  await get(h, `${HASH}.narinfo`);
  const sent = log.filter((l) => JSON.stringify(l.init).includes(btoa("someone:secret")));
  assert.deepEqual(
    sent.map((l) => new URL(l.url).pathname),
    ["/token"],
  );
});

test("an unset namespace is a configuration error, not a guess", async () => {
  const response = await get(handler(core, {}, registry()), "nix-cache-info");
  assert.equal(response.status, 500);
});
