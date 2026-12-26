// A fake GHCR, a fake Redis, and the real module, for the handler's tests.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { bind, type Fetch, type Handler } from "../lib/handler.ts";

export const HASH = "0c0x1c0lyb5dh3dkw4mv1bmp8vd6gn8f";
export const NAR = "1w1fff338fvdw53sqgamddn1b2xgds473pv6y13gizdbqjv4i5p3.nar.xz";
export const NARINFO = `StorePath: /nix/store/${HASH}-hello\nURL: nar/${NAR}\nNarHash: sha256:x\nSig: k:s\n`;
const D1 = `sha256:${"1".repeat(64)}`;
export const D2 = `sha256:${"2".repeat(64)}`;
export const D3 = `sha256:${"3".repeat(64)}`;
const D4 = `sha256:${"4".repeat(64)}`;
// Not valid UTF-8 anywhere: the bytes a binary OpenPGP signature starts with.
export const SIGNATURE = new Uint8Array([0x89, 0x02, 0x33, 0x04, 0x00, 0x01, 0x08, 0xff, 0xfe, 0x80]);
const layer = (digest: string, title: string) => ({
  digest,
  annotations: { "org.opencontainers.image.title": title },
});

const ARTIFACTS: Record<string, ReturnType<typeof layer>[]> = {
  [`dasmatus/losos-desktop/nix-cache:${HASH}`]: [layer(D1, `${HASH}.narinfo`), layer(D2, NAR)],
  "dasmatus/losos-desktop/images:nightly-x86_64": [
    layer(D3, "SHA256SUMS"),
    layer(D4, "SHA256SUMS.gpg"),
    layer(D2, "losos-desktop_1_x86_64.efi"),
  ],
  "dasmatus/losos-desktop/losos-ccache:x86_64": [layer(D2, "ccache.tar.zst.part-00")],
};
export const BLOBS: Record<string, string | Uint8Array> = {
  [D1]: NARINFO,
  [D3]: "abc  losos-desktop_1_x86_64.efi\n",
  [D4]: SIGNATURE,
};

export interface Logged {
  url: string;
  init: RequestInit;
}

export function registry(log: Logged[] = []): Fetch {
  return async (url, init = {}) => {
    log.push({ url, init });
    const u = new URL(url);
    if (u.pathname === "/token") return Response.json({ token: "t" });
    const [, repo, what, ref] = u.pathname.match(/^\/v2\/(.+)\/(manifests|blobs)\/(.+)$/)!;
    assert.equal((init.headers as Record<string, string>).authorization, "Bearer t");
    if (what === "manifests") {
      const layers = ARTIFACTS[`${repo}:${ref}`];
      return layers ? Response.json({ layers }) : new Response("", { status: 404 });
    }
    if (init.redirect === "manual") {
      return new Response(null, { status: 307, headers: { location: `https://blob.example/${ref}` } });
    }
    return new Response(BLOBS[ref] as BodyInit);
  };
}

export const core = bind(
  (await WebAssembly.instantiate(await readFile(new URL("../api/losos_proxy.wasm", import.meta.url))))
    .instance,
);
export const env = { GHCR_REPOSITORY: "dasMatus/losos-desktop" };
export const get = (h: Handler, path: string, method = "GET", headers: Record<string, string> = {}) =>
  h(new Request(`https://cache.example/api/proxy?path=${encodeURIComponent(path)}`, { method, headers }));

export const ID = "0123456789abcdef".repeat(4);

// A Redis REST endpoint that keeps each HyperLogLog as a plain set.
export function redis(sets: Map<string, Set<string>>, log: Logged[] = []): Fetch {
  return async (url, init = {}) => {
    log.push({ url, init });
    assert.equal(url, "https://kv.example/pipeline");
    assert.equal((init.headers as Record<string, string>).authorization, "Bearer k");
    const commands = JSON.parse(init.body as string) as string[][];
    return Response.json(
      commands.map(([command, key, value]) => {
        const set = sets.get(key) ?? new Set();
        sets.set(key, set);
        if (command === "PFADD") return { result: set.has(value) ? 0 : (set.add(value), 1) };
        if (command === "PFCOUNT") return { result: set.size };
        return { result: 1 };
      }),
    );
  };
}
export const kv = { ...env, KV_REST_API_URL: "https://kv.example/", KV_REST_API_TOKEN: "k" };
