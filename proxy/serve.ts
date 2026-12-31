// The proxy, served by node: at its public address on Render (Dockerfile,
// ../render.yaml), or on any machine, whose Nix can then read the project's
// cache in GHCR whether or not a public address is up. It needs nothing but
// GHCR_REPOSITORY, since the packages are public and their pull tokens
// anonymous; lib/env.ts has the rest.
//
//   sh build.sh && node --experimental-strip-types serve.ts 127.0.0.1:8484
//
// Only the address given is listened on: a loopback one, unless it is meant to
// be public.
import { readFile } from "node:fs/promises";
import { Counts } from "./lib/counts.ts";
import { settings } from "./lib/env.ts";
import { bind, handler } from "./lib/handler.ts";
import { listener } from "./lib/listener.ts";
import { neon } from "./lib/neon.ts";
import { kept } from "./lib/ping.ts";
import { Signer } from "./lib/signer.ts";
import { redis } from "./lib/store.ts";

const [host, port] = (process.argv[2] || "127.0.0.1:8484").split(":");
const { instance } = await WebAssembly.instantiate(
  await readFile(new URL("./losos_proxy.wasm", import.meta.url)),
);
const env = settings();
const core = bind(instance);
const database = env.DATABASE_URL ? neon(env.DATABASE_URL) : undefined;
const counts = new Counts(env.REDIS_URL ? redis(env.REDIS_URL) : undefined, database);
const save = (stopping = false) => counts.save(kept(core), stopping);
const server = listener(handler(core, env, fetch, counts, database && Signer.from(database)));

// Read back what the service had counted before it was stopped, then save
// every minute, so that a crash loses a minute at most.
await save();
const saving = setInterval(() => save(), 60_000);

server.listen(Number(port), host, () => {
  console.log(`Serving ghcr.io/${process.env.GHCR_REPOSITORY} at http://${host}:${port}/`);
});

// In a container node is PID 1, which no signal ends by default. This
// saves the counts and finishes the answers under way first. Render stops the
// service this way too when nobody has asked it anything for a while.
process.once("SIGTERM", () => {
  clearInterval(saving);
  void save(true);
  server.close(() => save(true));
  server.closeIdleConnections();
});
