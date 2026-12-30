// The key ids are counted under, from the environment to the store.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { readFile } from "node:fs/promises";
import { Counts } from "../lib/counts.ts";
import { settings } from "../lib/env.ts";
import { bind, handler } from "../lib/handler.ts";

const module = await WebAssembly.compile(
  await readFile(new URL("../losos_proxy.wasm", import.meta.url)),
);
const core = bind(await WebAssembly.instantiate(module, {}));
const ID = "0123456789abcdef".repeat(4);

// The ids one ping is counted under, with the settings the environment has.
async function counted(environment: Record<string, string>): Promise<Set<string>> {
  const ids = new Set<string>();
  const counts = new Counts();
  counts.add = (_keys, id) => void ids.add(id);
  const before = { ...process.env };
  Object.assign(process.env, environment);
  try {
    const request = new Request("https://cache.example/ping", {
      method: "POST",
      body: `id=${ID}\narch=x86_64`,
    });
    assert.equal((await handler(core, settings(), fetch, counts)(request)).status, 200);
  } finally {
    for (const name of Object.keys(environment)) delete process.env[name];
    Object.assign(process.env, before);
  }
  return ids;
}

const environment = { GHCR_REPOSITORY: "dasMatus/losos-desktop" };

test("with PING_KEY set an id is counted under that key", async () => {
  const keyed = createHmac("sha256", "secret").update(ID).digest("hex");
  assert.deepEqual(await counted({ ...environment, PING_KEY: "secret" }), new Set([keyed]));
});

test("without PING_KEY an id is counted as it was sent", async () => {
  assert.deepEqual(await counted(environment), new Set([ID]));
});
