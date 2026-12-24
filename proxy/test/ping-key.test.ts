// The key ids are counted under, from the environment to the store.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHmac } from "node:crypto";
import { readFile } from "node:fs/promises";
import { settings } from "../lib/env.ts";
import { bind, handler, type Fetch } from "../lib/handler.ts";

const module = await WebAssembly.compile(
  await readFile(new URL("../api/losos_proxy.wasm", import.meta.url)),
);
const core = bind(await WebAssembly.instantiate(module, {}));
const ID = "0123456789abcdef".repeat(4);

// The ids one ping is counted under, with the settings the environment has.
async function counted(environment: Record<string, string>): Promise<Set<string>> {
  const ids = new Set<string>();
  const store: Fetch = async (_url, init = {}) => {
    const commands = JSON.parse(init.body as string) as string[][];
    for (const [command, , id] of commands) if (command === "PFADD") ids.add(id);
    return Response.json(commands.map(() => ({ result: 1 })));
  };
  const before = { ...process.env };
  Object.assign(process.env, environment);
  try {
    const request = new Request("https://cache.example/api/proxy?path=ping", {
      method: "POST",
      body: `id=${ID}\narch=x86_64`,
    });
    assert.equal((await handler(core, settings(), store)(request)).status, 200);
  } finally {
    for (const name of Object.keys(environment)) delete process.env[name];
    Object.assign(process.env, before);
  }
  return ids;
}

const kv = {
  GHCR_REPOSITORY: "dasMatus/losos-desktop",
  KV_REST_API_URL: "https://kv.example",
  KV_REST_API_TOKEN: "k",
};

test("with PING_KEY set an id is counted under that key", async () => {
  const keyed = createHmac("sha256", "secret").update(ID).digest("hex");
  assert.deepEqual(await counted({ ...kv, PING_KEY: "secret" }), new Set([keyed]));
});

test("without PING_KEY an id is counted as it was sent", async () => {
  assert.deepEqual(await counted(kv), new Set([ID]));
});
