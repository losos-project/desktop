// flatpak-index.js against a registry with what publish-script.nix pushes.
import { after, before, test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtemp, readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { tmpdir } from "node:os";
import { join } from "node:path";

const { outdated, remote, write } = createRequire(import.meta.url)("../flatpak-index.js");

const sha = (text) => createHash("sha256").update(text).digest("hex");
const NAME = "project/flatpak";
const site = new Map();
const objects = new Map();
let server;
let registry;

const blob = (text) => {
  objects.set(`blobs/sha256:${sha(text)}`, text);
  return { digest: `sha256:${sha(text)}` };
};

const push = (tag, labels, signature) => {
  const config = blob(JSON.stringify({ config: { Labels: labels } }));
  const manifest = JSON.stringify({ config, layers: [blob(`layer of ${tag}`)] });
  objects.set(`manifests/${tag}`, manifest);
  if (signature) {
    const signed = JSON.stringify({ config: blob("{}"), layers: [blob(signature)] });
    objects.set(`manifests/sha256-${sha(manifest)}.sig`, signed);
  }
  return sha(manifest);
};

before(async () => {
  server = createServer((request, response) => {
    const { pathname, searchParams } = new URL(request.url, registry);
    if (pathname.startsWith("/site/")) {
      const page = site.get(pathname.slice(6));
      return page ? response.end(page) : response.writeHead(404).end();
    }
    if (pathname === "/token") return response.end(JSON.stringify({ token: "t" }));
    if (request.headers.authorization !== "Bearer t") return response.writeHead(401).end();
    const what = pathname.replace(`/v2/${NAME}/`, "");
    if (what === "tags/list") {
      // Two pages, as GHCR has once there are over a thousand.
      const tags = [...objects.keys()].filter((key) => key.startsWith("manifests/"));
      const page = searchParams.has("last") ? tags.slice(1) : tags.slice(0, 1);
      if (!searchParams.has("last")) {
        response.setHeader("link", `</v2/${NAME}/tags/list?last=1>; rel="next"`);
      }
      return response.end(JSON.stringify({ tags: page.map((key) => key.slice(10)) }));
    }
    if (!objects.has(what)) return response.writeHead(404).end();
    return response.end(objects.get(what));
  });
  await new Promise((done) => server.listen(0, "127.0.0.1", done));
  registry = `http://127.0.0.1:${server.address().port}`;
});

after(() => server.close());

test("a signed image is listed under its digest, with its signature", async () => {
  const labels = { "org.flatpak.ref": "app/org.example.App/x86_64/stable" };
  const digest = push("weekly-app-x86_64", labels, "signed");
  push("weekly-unsigned-x86_64", labels);
  const found = await remote([NAME, "project/missing"], registry);
  const index = found.indexes.get("weekly");
  assert.equal(index.Registry, `${registry}/`);
  assert.equal(index.Results.length, 1);
  const [{ Name, Images }] = index.Results;
  assert.equal(Name, NAME);
  assert.deepEqual(Images.map((image) => image.Digest), [`sha256:${digest}`]);
  assert.deepEqual(Images[0].Labels, labels);

  const out = await mkdtemp(join(tmpdir(), "flatpak-index-"));
  await write(out, found);
  assert.deepEqual(JSON.parse(await readFile(join(out, "weekly/index/static"))), index);
  const signature = join(out, "signatures", `${NAME}@sha256=${digest}`, "signature-1");
  assert.equal(await readFile(signature, "utf8"), "signed");
});

test("an app named by its ID alone is in every channel", async () => {
  objects.clear();
  const labels = { "org.flatpak.ref": "app/org.example.Browser/x86_64/stable" };
  push("org.example.Browser-x86_64", labels, "signed");
  push("browser-x86_64", labels, "signed too");
  const { indexes } = await remote([NAME], registry);
  for (const index of indexes.values()) {
    const tags = index.Results.flatMap(({ Images }) => Images.flatMap(({ Tags }) => Tags));
    assert.deepEqual(tags, ["org.example.Browser-x86_64"]);
  }
});

test("a channel has its own images, and every runtime", async () => {
  objects.clear();
  const kinds = { runtime: "runtime", app: "app", "nightly-app": "app", "weekly-app": "app" };
  for (const [name, kind] of Object.entries(kinds)) {
    const labels = { "org.flatpak.ref": `${kind}/org.example.${name}/x86_64/stable` };
    push(`${name}-x86_64`, labels, `signature of ${name}`);
  }
  const found = await remote([NAME], registry);
  const tags = (channel) =>
    found.indexes.get(channel).Results.flatMap(({ Images }) => Images.map(({ Tags }) => Tags[0]));
  assert.deepEqual(tags("nightly"), ["runtime-x86_64", "nightly-app-x86_64"]);
  assert.deepEqual(tags("weekly"), ["runtime-x86_64", "weekly-app-x86_64"]);
  assert.deepEqual(tags("yearly"), ["runtime-x86_64"]);
  assert.equal(found.signatures.length, 4);

  const page = `${registry}/site`;
  assert.equal(await outdated(page, found), true);
  for (const [channel, index] of found.indexes) {
    site.set(`flatpak/${channel}/index/static`, JSON.stringify(index));
  }
  assert.equal(await outdated(page, found), false);
  site.set("flatpak/weekly/index/static", site.get("flatpak/yearly/index/static"));
  assert.equal(await outdated(page, found), true);
});
