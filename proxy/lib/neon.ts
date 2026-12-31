// Where the counts and the key for tokens stay for good: two tables in a Postgres at Neon
// (schema.sql), asked over HTTPS as Neon's own driver does. For two statements
// that is less code than a Postgres client.

import { Sketch } from "./sketch.ts";
import type { Store } from "./store.ts";

// Neon stops a database that nobody asks and takes a moment to start it.
const TIMEOUT_MS = 10_000;

// A count past its time gives up its sketch, never its number.
const GET = `with over as (update counts set sketch = null where until < now() and sketch is not null)
select name, sketch from counts
where until >= now() and name in (select json_array_elements_text($1::json))`;

const SET = `insert into counts (name, people, sketch, until)
select name, people, sketch, now() + seconds * interval '1 second'
from json_to_recordset($1::json) as new(name text, people integer, sketch text, seconds integer)
on conflict (name) do update
set people = excluded.people, sketch = excluded.sketch, until = excluded.until, saved = now()`;

const READ_KEY = "select secret from keys where name = 'ping'";

// Two services that start at once keep the key of the first.
const KEEP_KEY = "insert into keys (name, secret) values ('ping', $1) on conflict do nothing";

interface Row {
  name: string;
  sketch: string | null;
  secret: string;
}

/** Where the key that signs tokens is. */
export interface Vault {
  read(): Promise<string | undefined>;
  /** Keep a new key, unless there is one by now. */
  keep(secret: string): Promise<void>;
}

// The tables at a postgresql:// address that Neon gives.
export function neon(address: string): Store & Vault {
  const { protocol, hostname } = new URL(address);
  if (!protocol.startsWith("postgres")) throw new Error("DATABASE_URL is not a postgresql:// address");
  // One host in each of Neon's regions answers for all databases there.
  const endpoint = `https://${hostname.replace(/^[^.]+/, "api")}/sql`;
  const ask = async (query: string, ...params: string[]): Promise<Row[]> => {
    const response = await fetch(endpoint, {
      method: "POST",
      headers: { "neon-connection-string": address },
      body: JSON.stringify({ query, params }),
      signal: AbortSignal.timeout(TIMEOUT_MS),
    });
    if (response.ok) return ((await response.json()) as { rows: Row[] }).rows;
    const { message } = (await response.json().catch(() => ({}))) as { message?: string };
    throw new Error(`the database refused: ${message ?? response.status}`);
  };
  return {
    read: async () => (await ask(READ_KEY)).at(0)?.secret,
    async keep(secret) {
      await ask(KEEP_KEY, secret);
    },
    async get(keys) {
      const found = new Map((await ask(GET, JSON.stringify(keys))).map(({ name, sketch }) => [name, sketch]));
      return keys.map((key) => found.get(key) ?? null);
    },
    async set(entries) {
      await ask(SET, JSON.stringify(entries.map(([name, seconds, sketch]) =>
        ({ name, seconds, sketch, people: Sketch.parse(sketch).size() }))));
    },
  };
}
