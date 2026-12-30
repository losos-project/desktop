// The store's half of a real connection, against a server that records what
// it is sent and answers what it is told to.
import { test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import { createServer, type AddressInfo } from "node:net";
import { redis } from "../lib/store.ts";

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

test("every key is under the prefix, and an absent one is null", async (t) => {
  const { at, sent } = await answering(t, "$3\r\na=b\r\n$-1\r\n");
  assert.deepEqual(await redis(`redis://${at}`).get(["here", "gone"]), ["a=b", null]);
  assert.deepEqual(words(sent[0]), ["GET", "losos:here", "GET", "losos:gone"]);
});

test("a value is set with the seconds to keep it", async (t) => {
  const { at, sent } = await answering(t, "+OK\r\n");
  await redis(`redis://${at}`).set([["here", "100", "a=b"]]);
  assert.deepEqual(words(sent[0]), ["SET", "losos:here", "a=b", "EX", "100"]);
});

test("a password in the address signs in first", async (t) => {
  const { at, sent } = await answering(t, "+OK\r\n$1\r\n7\r\n");
  assert.deepEqual(await redis(`redis://u:p%40ss@${at}`).get(["here"]), ["7"]);
  assert.deepEqual(words(sent[0]).slice(0, 3), ["AUTH", "u", "p@ss"]);
});

test("a refusal and a store that is not there are errors", async (t) => {
  const { at } = await answering(t, "-OOM full\r\n");
  await assert.rejects(redis(`redis://${at}`).get(["here"]), /the store refused: OOM full/);
  await assert.rejects(redis("redis://127.0.0.1:1").get(["here"]));
  assert.throws(() => redis("https://127.0.0.1"), /not a redis/);
});
