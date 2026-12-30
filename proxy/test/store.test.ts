// The store's half of a real connection, against a server that records what
// it is sent and answers what it is told to.
import { test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import { createServer, type AddressInfo } from "node:net";
import { redis } from "../lib/store.ts";
import { ID } from "./fakes.ts";

const COUNT = {
  adds: [["actives:2026-12", "100"]] as [string, string][],
  id: ID,
  reads: ["actives:2026-12", "actives:2026-11"],
};

async function answering(t: TestContext, reply: string): Promise<{ at: string; sent: string[] }> {
  const sent: string[] = [];
  const server = createServer((socket) => {
    socket.on("error", () => {});
    socket.on("data", (data) => {
      sent.push(data.toString());
      // In two parts, as a network may deliver it.
      socket.write(reply.slice(0, 3));
      setTimeout(() => socket.write(reply.slice(3)), 5);
    });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  t.after(() => server.close());
  return { at: `127.0.0.1:${(server.address() as AddressInfo).port}`, sent };
}

// The words of what was sent, without the lengths between them.
const words = (sent: string) => sent.split("\r\n").filter((line) => line && !/^[*$]\d+$/.test(line));

test("every key is under the prefix, and the sizes come back", async (t) => {
  const { at, sent } = await answering(t, ":1\r\n:1\r\n:7\r\n:3\r\n");
  assert.deepEqual(await redis(`redis://${at}`)(COUNT), [7, 3]);
  const key = "losos:actives:2026-12";
  assert.deepEqual(words(sent[0]), [
    ...["PFADD", key, ID],
    ...["EXPIRE", key, "100"],
    ...["PFCOUNT", key],
    ...["PFCOUNT", "losos:actives:2026-11"],
  ]);
});

test("a password in the address signs in first", async (t) => {
  const { at, sent } = await answering(t, "+OK\r\n:1\r\n:1\r\n:7\r\n:3\r\n");
  assert.deepEqual(await redis(`redis://u:p%40ss@${at}`)(COUNT), [7, 3]);
  assert.deepEqual(words(sent[0]).slice(0, 3), ["AUTH", "u", "p@ss"]);
});

test("a refusal is an error, and the next count still goes out", async (t) => {
  const { at, sent } = await answering(t, "-OOM full\r\n:0\r\n:0\r\n:0\r\n");
  const store = redis(`redis://${at}`);
  await assert.rejects(store(COUNT), /the store refused: OOM full/);
  await assert.rejects(store(COUNT), /OOM/);
  assert.equal(sent.length, 2);
});

test("a store that is not there is an error", async () => {
  await assert.rejects(redis("redis://127.0.0.1:1")(COUNT));
  assert.throws(() => redis("https://127.0.0.1"), /not a redis/);
});
