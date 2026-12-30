// The database's half: what is asked of Neon, and what its answers become.
import { mock, test, type TestContext } from "node:test";
import assert from "node:assert/strict";
import { neon } from "../lib/neon.ts";
import { Sketch } from "../lib/sketch.ts";
import { ID } from "./fakes.ts";

const ADDRESS = "postgresql://proxy:secret@ep-a-b-pooler.c-1.eu-central-1.aws.neon.tech/losos?sslmode=require";

function answering(t: TestContext, answer: () => Response) {
  const asked = mock.method(globalThis, "fetch", async () => answer());
  t.after(() => asked.mock.restore());
  return () => {
    const [url, init] = asked.mock.calls[0].arguments as unknown as [string, RequestInit];
    const { query, params } = JSON.parse(init.body as string) as { query: string; params: string[] };
    return { url, init, query, input: JSON.parse(params[0]) as unknown };
  };
}

test("the sketches come back in the order asked for, null where there is none", async (t) => {
  const asked = answering(t, () => Response.json({ rows: [{ name: "b", sketch: "text" }] }));
  assert.deepEqual(await neon(ADDRESS).get(["a", "b"]), [null, "text"]);
  const { url, init, input } = asked();
  assert.equal(url, "https://api.c-1.eu-central-1.aws.neon.tech/sql");
  assert.deepEqual(init.headers, { "neon-connection-string": ADDRESS });
  assert.deepEqual(input, ["a", "b"]);
});

test("a count is written with its number, and nothing is deleted", async (t) => {
  const asked = answering(t, () => Response.json({ rows: [] }));
  const sketch = new Sketch();
  sketch.add(ID);
  const text = sketch.toString();
  await neon(ADDRESS).set([["month", "100", text]]);
  const { query, input } = asked();
  assert.deepEqual(input, [{ name: "month", seconds: "100", sketch: text, people: 1 }]);
  assert.doesNotMatch(query, /delete|truncate/i);
});

test("a refusal is an error that does not hold the address", async (t) => {
  answering(t, () => Response.json({ message: "quota exceeded" }, { status: 402 }));
  await assert.rejects(neon(ADDRESS).get(["a"]), /^Error: the database refused: quota exceeded$/);
  assert.throws(() => neon("https://example.com"), /not a postgresql/);
});
