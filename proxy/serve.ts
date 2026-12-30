// The proxy, served by node: at its public address on Render (Dockerfile,
// ../render.yaml), and in CI, which starts one per job (tools/ci-serve-cache)
// and gives Nix its address as a substituter, so a build reads the project's
// cache in GHCR whether or not the public one is up. It needs nothing but
// GHCR_REPOSITORY, since the packages are public and their pull tokens
// anonymous; lib/env.ts has the rest.
//
//   sh build.sh && node --experimental-strip-types serve.ts 127.0.0.1:8484
//
// Only the address given is listened on: a loopback one, unless it is meant to
// be public.
import { readFile } from "node:fs/promises";
import { settings } from "./lib/env.ts";
import { bind, handler } from "./lib/handler.ts";
import { listener } from "./lib/listener.ts";
import { redis } from "./lib/store.ts";

const [host, port] = (process.argv[2] || "127.0.0.1:8484").split(":");
const { instance } = await WebAssembly.instantiate(
  await readFile(new URL("./losos_proxy.wasm", import.meta.url)),
);
const env = settings();
const store = env.REDIS_URL ? redis(env.REDIS_URL) : undefined;
const server = listener(handler(bind(instance), env, fetch, store));

server.listen(Number(port), host, () => {
  console.log(`Serving ghcr.io/${process.env.GHCR_REPOSITORY} at http://${host}:${port}/`);
});

// In a container node is PID 1, which no signal ends by default. This
// finishes the answers under way first.
process.once("SIGTERM", () => server.close());
