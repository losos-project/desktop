// The key tokens are signed with: where it comes from, and what is said of it.
import { test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import { createPublicKey } from "node:crypto";
import { neon, type Vault } from "../lib/neon.ts";
import { Signer } from "../lib/signer.ts";

// A vault that notes how often it was read.
function vault() {
  const kept: string[] = [];
  const reads = { times: 0 };
  const store: Vault = {
    read: async () => {
      reads.times += 1;
      return kept[0];
    },
    keep: async (secret) => void kept.push(secret),
  };
  return { store, kept, reads };
}

const muted = (t: TestContext) => t.mock.method(console, "warn", () => {});

test("the first service makes a key, and the next one signs with the same", async () => {
  const { store, kept, reads } = vault();
  const first = Signer.from(store);
  assert.equal(reads.times, 0);
  const key = (await first())?.publicKey();
  assert.equal((await first())?.publicKey(), key);
  assert.deepEqual([kept.length, reads.times], [1, 2]);
  assert.equal((await Signer.from(store)())?.publicKey(), key);
  assert.equal(kept.length, 1);
  assert.equal(createPublicKey(key as string).asymmetricKeyDetails?.modulusLength, 2048);
});

test("a database that is down is asked again at the next token", async (t) => {
  const warned = muted(t);
  const { store } = vault();
  let down = true;
  const signer = Signer.from({ ...store, read: () => (down ? Promise.reject(new Error("down")) : store.read()) });
  assert.equal(await signer(), undefined);
  down = false;
  assert.ok(await signer());
  assert.deepEqual(warned.mock.calls.map(({ arguments: [text] }) => text), ["no key to sign with: down"]);
});

test("the key goes to the database as a parameter, and never over another", async (t) => {
  const asked = t.mock.method(globalThis, "fetch", async () => Response.json({ rows: [{ secret: "old" }] }));
  const database = neon("postgresql://proxy:secret@ep-a.c-1.eu-central-1.aws.neon.tech/losos");
  assert.equal(await database.read(), "old");
  await database.keep("new");
  const [, init] = asked.mock.calls[1].arguments as unknown as [string, RequestInit];
  const { query, params } = JSON.parse(init.body as string) as { query: string; params: string[] };
  assert.deepEqual(params, ["new"]);
  assert.match(query, /on conflict do nothing/);
});
