// Where the counts are kept: a Redis, over its own protocol, which for the
// few commands used here is less code than a client library.
//
// The Redis may be shared with something else, so every key gets PREFIX here,
// and no command that reaches past the keys it names is ever sent.

import { connect } from "node:net";

const PREFIX = "losos:";
const TIMEOUT_MS = 3000;

export interface Count {
  /** The HyperLogLogs to add the id to, and the seconds to keep each. */
  adds: [key: string, keep: string][];
  id: string;
  /** The HyperLogLogs whose sizes are wanted. */
  reads: string[];
}

export type Store = (count: Count) => Promise<number[]>;

// A command as Redis reads it: an array of strings, each after its length.
const encode = (command: string[]) =>
  `*${command.length}\r\n${command.map((part) => `$${Buffer.byteLength(part)}\r\n${part}\r\n`).join("")}`;

// Send the commands on a connection of their own and return their replies.
// Each of these commands is answered with one line.
function send(url: URL, commands: string[][]): Promise<string[]> {
  return new Promise((resolve, reject) => {
    const socket = connect({ host: url.hostname, port: Number(url.port || 6379) });
    // A deadline for all of it, not for each silence.
    const timer = setTimeout(() => socket.destroy(new Error("the store did not answer in time")), TIMEOUT_MS);
    let text = "";
    socket.setEncoding("utf8");
    socket.on("connect", () => socket.write(commands.map(encode).join("")));
    socket.on("data", (chunk) => {
      text += chunk;
      const lines = text.split("\r\n");
      if (lines.length <= commands.length) return;
      const failed = lines.find((line) => line.startsWith("-"));
      if (failed) reject(new Error(`the store refused: ${failed.slice(1)}`));
      else resolve(lines.slice(0, commands.length));
      socket.destroy();
    });
    socket.on("error", reject);
    socket.on("close", () => {
      clearTimeout(timer);
      reject(new Error("the store closed the connection"));
    });
  });
}

// The store at a redis:// address. One connection at a time, since a free
// Redis allows few and others may need them.
export function redis(address: string): Store {
  const url = new URL(address);
  if (url.protocol !== "redis:") throw new Error("REDIS_URL is not a redis:// address");
  const password = decodeURIComponent(url.password);
  const login = password ? [["AUTH", decodeURIComponent(url.username) || "default", password]] : [];
  let last: Promise<unknown> = Promise.resolve();
  return ({ adds, id, reads }) => {
    const commands = [
      ...login,
      ...adds.map(([key]) => ["PFADD", PREFIX + key, id]),
      ...adds.map(([key, keep]) => ["EXPIRE", PREFIX + key, keep]),
      ...reads.map((key) => ["PFCOUNT", PREFIX + key]),
    ];
    const replies = last.then(() => send(url, commands));
    last = replies.catch(() => {});
    return replies.then((lines) => lines.slice(-reads.length).map((line) => Number(line.slice(1)) || 0));
  };
}
