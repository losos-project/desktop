// The Flatpak remote: an index built from the images' labels in both
// GHCR packages, and their manifests and blobs by digest, through the
// real handler and the real module, against a fake registry.
import assert from "node:assert/strict";
import { test } from "node:test";
import { handler, type Fetch } from "../lib/handler.ts";
import { core, env, get } from "./fakes.ts";

const MANIFEST = "application/vnd.oci.image.manifest.v1+json";
const digestOf = async (bytes: Uint8Array) =>
  `sha256:${Array.from(new Uint8Array(await crypto.subtle.digest("SHA-256", bytes)))
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("")}`;

interface Image {
  repository: string;
  tag: string;
  ref: string;
  config: string;
  layer: string;
}

const hexDigest = (seed: string, fill: string) => {
  let hex = "";
  for (const b of new TextEncoder().encode(seed)) hex += b.toString(16).padStart(2, "0");
  return `sha256:${(hex + fill.repeat(64)).slice(0, 64)}`;
};

const image = (repository: string, tag: string, ref: string): Image => ({
  repository,
  tag,
  ref,
  config: hexDigest(tag, "c"),
  layer: hexDigest(tag, "1"),
});

const IMAGES: Image[] = [
  image("losos-project/losos-desktop/flatpak", "platform-x86_64", "runtime/org.freedesktop.Platform/x86_64/25.08"),
  image("losos-project/derisk/flatpak", "derisk-files-x86_64", "app/org.derisk.files/x86_64/stable"),
  image("losos-project/losos-desktop/flatpak", "losos-danube-x86_64", "app/org.losos.Danube/x86_64/stable"),
];

const manifestOf = (img: Image) =>
  JSON.stringify({
    schemaVersion: 2,
    mediaType: MANIFEST,
    config: { digest: img.config },
    layers: [{ digest: img.layer }],
  });

const configOf = (img: Image) =>
  JSON.stringify({ config: { Labels: { "org.flatpak.ref": img.ref } } });

async function fakeRegistry(): Promise<Fetch> {
  const byTag = new Map(IMAGES.map((img) => [`${img.repository}:${img.tag}`, img]));
  const byManifest = new Map<string, Image>();
  for (const img of IMAGES) {
    byManifest.set(await digestOf(new TextEncoder().encode(manifestOf(img))), img);
  }
  return async (url, init = {}) => {
    const u = new URL(url);
    if (u.pathname === "/token") return Response.json({ token: "t" });
    const match = u.pathname.match(/^\/v2\/(.+)\/(manifests|blobs)\/(.+)$/);
    assert.ok(match, url);
    const [, repo, what, ref] = match;
    assert.equal((init.headers as Record<string, string>).authorization, "Bearer t");
    if (what === "manifests") {
      const img = byTag.get(`${repo}:${ref}`) || byManifest.get(ref);
      if (!img || (byManifest.has(ref) && img.repository !== repo)) {
        return new Response("", { status: 404 });
      }
      return new Response(manifestOf(img), {
        headers: { "content-type": MANIFEST },
      });
    }
    if (init.redirect === "manual") {
      const known =
        IMAGES.some((img) => img.layer === ref) || byManifest.has(ref);
      const held = IMAGES.some((img) => img.layer === ref && img.repository === repo);
      return known && held
        ? new Response(null, { status: 307, headers: { location: `https://blob.example/${ref}` } })
        : new Response("", { status: 404 });
    }
    const img = IMAGES.find((i) => i.config === ref);
    return img ? new Response(configOf(img)) : new Response("", { status: 404 });
  };
}

const manifestDigest = async (img: Image) =>
  digestOf(new TextEncoder().encode(manifestOf(img)));

const at = (h: ReturnType<typeof handler>, path: string) =>
  h(new Request(`https://cache.example${path}`));

test("the index lists the runtime and both packages' apps by their refs", async () => {
  const h = handler(core, env, await fakeRegistry());
  const response = await at(h, "/flatpak/index/static?architecture=amd64");
  assert.equal(response.status, 200);
  const index = (await response.json()) as {
    Registry: string;
    Results: { Name: string; Images: { Digest: string; Architecture: string }[] }[];
  };
  assert.match(index.Registry, /\/flatpak\/$/);
  const names = index.Results.map((r) => r.Name).sort();
  assert.deepEqual(names, ["org.derisk.files", "org.freedesktop.Platform", "org.losos.Danube"]);
  for (const result of index.Results) {
    assert.equal(result.Images[0].Architecture, "amd64");
    assert.match(result.Images[0].Digest, /^sha256:[0-9a-f]{64}$/);
  }
  const arm = await at(h, "/flatpak/index/static?architecture=arm64");
  const armIndex = (await arm.json()) as { Results: unknown[] };
  assert.deepEqual(armIndex.Results, []);
});

test("a manifest by digest verifies against its digest, in either package", async () => {
  const h = handler(core, env, await fakeRegistry());
  for (const img of IMAGES) {
    const digest = await manifestDigest(img);
    const response = await get(h, `flatpak/v2/losos/manifests/${digest}`);
    assert.equal(response.status, 200, img.tag);
    assert.equal(await response.text(), manifestOf(img));
  }
});

test("a blob redirects to GHCR's storage", async () => {
  const h = handler(core, env, await fakeRegistry());
  const response = await get(h, `flatpak/v2/losos/blobs/${IMAGES[1].layer}`);
  assert.equal(response.status, 302);
  assert.equal(response.headers.get("location"), `https://blob.example/${IMAGES[1].layer}`);
});

test("another remote's name, and unknown digests, find nothing", async () => {
  const h = handler(core, env, await fakeRegistry());
  const digest = await manifestDigest(IMAGES[0]);
  assert.equal((await get(h, `flatpak/v2/uranium/manifests/${digest}`)).status, 404);
  const unknown = `sha256:${"f".repeat(64)}`;
  assert.equal((await get(h, `flatpak/v2/losos/manifests/${unknown}`)).status, 404);
  assert.equal((await get(h, `flatpak/v2/losos/blobs/${unknown}`)).status, 404);
});
