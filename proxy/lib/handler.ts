// The proxy's I/O: everything src/lib.rs decides, carried out against GHCR.
//
// Kept apart from serve.ts so the same code runs under `node --test` with a
// fake registry (test/handler.test.ts).
// Nothing here chooses what a path means; it asks the module.

import type { Core } from "./core.ts";
import { Counts } from "./counts.ts";
import type { Env } from "./env.ts";
import { ping, publicKey, tokens, totals } from "./ping.ts";
import type { Signer } from "./signer.ts";

export { bind, type Core } from "./core.ts";

const REGISTRY = "https://ghcr.io";
const MANIFEST = "application/vnd.oci.image.manifest.v1+json";
const TITLE = "org.opencontainers.image.title";

export type Fetch = (input: string, init?: RequestInit) => Promise<Response>;
export type Handler = (request: Request) => Promise<Response>;

// One entry of an OCI manifest's layer list.
interface Layer {
  digest: string;
  annotations?: Record<string, string>;
}

function text(status: number, body: BodyInit | null, cacheControl: string): Response {
  return new Response(body, {
    status,
    headers: { "content-type": "text/plain; charset=utf-8", "cache-control": cacheControl },
  });
}

// A pull token for one repository. Anonymous for a public package; with
// GHCR_TOKEN (a token with read:packages) for a private one. GHCR pairs a
// personal access token with its owner's login, so GHCR_USERNAME names it.
// `token` serves for a GitHub Actions token, and is the default.
async function token(fetchImpl: Fetch, repository: string, env: Env): Promise<string> {
  const url = `${REGISTRY}/token?service=ghcr.io&scope=repository:${repository}:pull`;
  const headers: Record<string, string> = {};
  if (env.GHCR_TOKEN) {
    const user = env.GHCR_USERNAME || "token";
    headers.authorization = `Basic ${btoa(`${user}:${env.GHCR_TOKEN}`)}`;
  }
  const response = await fetchImpl(url, { headers });
  if (!response.ok) throw new Error(`token: ${response.status}`);
  return ((await response.json()) as { token: string }).token;
}

// Build the request handler. `env` is read as described on Env.
// `signer` signs tokens; without one the pings are not counted.
export function handler(
  core: Core,
  env: Env,
  fetchImpl: Fetch = fetch,
  counts = new Counts(),
  signer: () => Promise<Signer | undefined> = async () => undefined,
): Handler {
  const namespace = (env.GHCR_REPOSITORY || "").toLowerCase();

  return async function handle(request: Request): Promise<Response> {
    const path = new URL(request.url).pathname;
    if (path === "/ping") {
      if (request.method === "POST") return ping(core, counts, await signer(), request);
      if (request.method === "GET") return totals(core, counts);
      return text(405, "GET or POST\n", "no-store");
    }
    if (path === "/ping/tokens" && request.method === "POST") return tokens(await signer(), request);
    if (path === "/ping/key" && request.method === "GET") return publicKey(await signer());
    if (request.method !== "GET" && request.method !== "HEAD") {
      return text(405, "GET or HEAD\n", "no-store");
    }
    if (!/^[a-z0-9._-]+\/[a-z0-9._-]+$/.test(namespace)) {
      return text(500, "GHCR_REPOSITORY is not set to owner/name\n", "no-store");
    }

    const plan = core.plan(path);
    const head = request.method === "HEAD";
    const body = <T>(b: T): T | null => (head ? null : b);

    if (plan.startsWith("static ")) {
      const newline = plan.indexOf("\n");
      return new Response(body(plan.slice(newline + 1)), {
        headers: {
          "content-type": plan.slice("static ".length, newline),
          "cache-control": "public, max-age=86400",
        },
      });
    }
    if (!plan.startsWith("layer ")) {
      return text(404, body(`${plan.slice("missing ".length)}\n`), "public, max-age=3600");
    }

    const [, suffix, tag, title, kind] = plan.split(" ");
    const repository = `${namespace}/${suffix}`;
    let bearer: string;
    try {
      bearer = await token(fetchImpl, repository, env);
    } catch (error) {
      return text(502, body(`${(error as Error).message}\n`), "no-store");
    }
    const auth = { authorization: `Bearer ${bearer}` };

    const manifest = await fetchImpl(`${REGISTRY}/v2/${repository}/manifests/${tag}`, {
      headers: { ...auth, accept: MANIFEST },
    });
    if (manifest.status === 404 || manifest.status === 401 || manifest.status === 403) {
      // A narinfo that is not there yet may be pushed by the next CI run, so
      // a miss is cached briefly; nix itself caches it for an hour anyway.
      return text(404, body("not in the cache\n"), "public, max-age=60");
    }
    if (!manifest.ok) {
      return text(502, body(`manifest: ${manifest.status}\n`), "no-store");
    }
    const stored = (await manifest.json()) as { layers?: Layer[] };
    const layers = (stored.layers || [])
      .map((l) => `${l.digest}\t${(l.annotations || {})[TITLE] || ""}`)
      .join("\n");
    const digest = core.pick(`${title}\n${layers}`);
    if (!digest) {
      return text(404, body(`${tag} has no ${title}\n`), "public, max-age=60");
    }

    const blobUrl = `${REGISTRY}/v2/${repository}/blobs/${digest}`;
    if (kind === "redirect") {
      // GHCR answers a blob with a redirect to short-lived signed storage.
      // Handing that on means the bytes never pass through this function.
      const blob = await fetchImpl(blobUrl, { headers: auth, redirect: "manual" });
      const location = blob.headers.get("location");
      if (blob.status >= 300 && blob.status < 400 && location) {
        return new Response(null, {
          status: 302,
          headers: { location, "cache-control": "no-store" },
        });
      }
      if (blob.ok) {
        return new Response(body(blob.body), {
          headers: { "content-type": "application/octet-stream", "cache-control": "no-store" },
        });
      }
      return text(502, body(`blob: ${blob.status}\n`), "no-store");
    }

    const blob = await fetchImpl(blobUrl, { headers: auth });
    if (!blob.ok) {
      return text(502, body(`blob: ${blob.status}\n`), "no-store");
    }
    if (kind === "inline") {
      // Bytes, never text: SHA256SUMS.gpg is a binary OpenPGP signature, and
      // decoding it as UTF-8 would replace what is not valid UTF-8 and break
      // it. SHA256SUMS and its signature move with every release.
      const signature = title.endsWith(".gpg");
      return new Response(body(await blob.arrayBuffer()), {
        headers: {
          "content-type": signature ? "application/pgp-signature" : "text/plain; charset=utf-8",
          "cache-control": "public, max-age=60",
        },
      });
    }
    const content = await blob.text();
    if (kind === "narinfo") {
      const rewritten = core.narinfo(`${tag}\n${content}`);
      if (!rewritten) {
        return text(502, body("the stored narinfo is not one this cache wrote\n"), "no-store");
      }
      // Immutable: a store hash names exactly one narinfo.
      return new Response(body(rewritten), {
        headers: { "content-type": "text/x-nix-narinfo", "cache-control": "public, max-age=86400" },
      });
    }
    return text(502, body(`unknown kind ${kind}\n`), "no-store");
  };
}
