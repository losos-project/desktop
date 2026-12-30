// The cache in front of the database (neon.ts), which the counts come back
// from when the service starts: a Redis, over its own protocol, which for the
// two commands used here is less code than a client library.
//
// The Redis may be shared with something else, so every key gets PREFIX here,
// and no command that reaches past the keys it names is ever sent.

import { connect } from "node:net";

const PREFIX = "losos:";
const TIMEOUT_MS = 3000;

export type Entry = [key: string, seconds: string, value: string];

/** What keeps counts: the cache here, or the database. */
export interface Store {
  /** The value of each key, or null for one that is not there. */
  get(keys: string[]): Promise<(string | null)[]>;
  set(entries: Entry[]): Promise<void>;
}

type Reply = string | null;

// A command as Redis reads it: an array of strings, each after its length.
const encode = (command: string[]) =>
  `*${command.length}\r\n${command.map((part) => `$${part.length}\r\n${part}\r\n`).join("")}`;

// The `count` replies in `text`, or null while the last has not all come.
function decode(text: string, count: number): Reply[] | null {
  const replies: Reply[] = [];
  let at = 0;
  while (replies.length < count) {
    const end = text.indexOf("\r\n", at);
    if (end < 0) return null;
    const [kind, line] = [text[at], text.slice(at + 1, end)];
    if (kind === "-") throw new Error(`the store refused: ${line}`);
    at = end + 2;
    if (kind !== "$") {
      replies.push(line);
    } else if (line === "-1") {
      replies.push(null);
    } else {
      const stop = at + Number(line);
      if (text.length < stop + 2) return null;
      replies.push(text.slice(at, stop));
      at = stop + 2;
    }
  }
  return replies;
}

// Send the commands on a connection of their own and return their replies.
function send(url: URL, commands: string[][]): Promise<Reply[]> {
  return new Promise((resolve, reject) => {
    const socket = connect({ host: url.hostname, port: Number(url.port || 6379) });
    // A deadline for all of it, not for each silence.
    const timer = setTimeout(() => socket.destroy(new Error("the store did not answer in time")), TIMEOUT_MS);
    let text = "";
    // A character for each byte, so that lengths are the ones Redis means.
    socket.setEncoding("latin1");
    socket.on("connect", () => socket.write(commands.map(encode).join(""), "latin1"));
    socket.on("data", (chunk) => {
      text += chunk;
      try {
        const replies = decode(text, commands.length);
        if (!replies) return;
        resolve(replies);
        socket.destroy();
      } catch (error) {
        socket.destroy(error as Error);
      }
    });
    socket.on("error", reject);
    socket.on("close", () => {
      clearTimeout(timer);
      reject(new Error("the store closed the connection"));
    });
  });
}

// The store at a redis:// address.
export function redis(address: string): Store {
  const url = new URL(address);
  if (url.protocol !== "redis:") throw new Error("REDIS_URL is not a redis:// address");
  const password = decodeURIComponent(url.password);
  const login = password ? [["AUTH", decodeURIComponent(url.username) || "default", password]] : [];
  const ask = async (commands: string[][]) => (await send(url, [...login, ...commands])).slice(login.length);
  return {
    get: (keys) => ask(keys.map((key) => ["GET", PREFIX + key])),
    async set(entries) {
      await ask(entries.map(([key, seconds, value]) => ["SET", PREFIX + key, value, "EX", seconds]));
    },
  };
}
