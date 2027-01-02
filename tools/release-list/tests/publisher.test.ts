// The publisher against a stand-in for GitHub and for the function.
import { afterAll, beforeEach, expect, test } from "bun:test";
import { GitHub } from "../github.ts";
import { Manifests } from "../manifest.ts";
import { Publisher } from "../publisher.ts";
import type { Release } from "../release.ts";

const pair = await crypto.subtle.generateKey("Ed25519", true, ["sign", "verify"]);
const spki = new Uint8Array(await crypto.subtle.exportKey("spki", pair.publicKey));
const pem = `-----BEGIN PUBLIC KEY-----\n${spki.toBase64()}\n-----END PUBLIC KEY-----\n`;
const manifest = (version: string) => `${"0".repeat(64)}  os_${version}_x86_64.efi\n`;
const sign = (text: string) => crypto.subtle.sign("Ed25519", pair.privateKey, new TextEncoder().encode(text));

const served = new Map<string, string | ArrayBuffer>();
let onGitHub: object[] = [];
let onList: Release[] = [];
let failures = 0;
const server = Bun.serve({
  port: 0,
  async fetch(request) {
    const { pathname, searchParams } = new URL(request.url);
    if (pathname === "/repos/o/r/releases") return Response.json(onGitHub);
    if (pathname === "/identity") return Response.json({ value: searchParams.get("audience") });
    if (pathname.startsWith("/list/") && failures-- > 0) return new Response("no fn-node available", { status: 503 });
    if (pathname === "/list/nightly" || pathname === "/list/yearly") {
      return Response.json(onList.filter(({ tag }) => pathname.endsWith(tag.split("-")[0])));
    }
    if (pathname === "/list/") {
      if (request.headers.get("authorization") !== "Bearer us") return new Response("no", { status: 403 });
      onList.push((await request.json()) as Release);
      return new Response(null, { status: 201 });
    }
    return new Response(served.get(pathname) ?? null, { status: served.has(pathname) ? 200 : 404 });
  },
});
afterAll(() => server.stop(true));

function release(tag: string, text: string, signature: ArrayBuffer | null): object {
  const names = ["SHA256SUMS-x86_64", "SHA256SUMS-x86_64.gpg", "os_x86_64.efi"];
  served.set(`/${tag}/SHA256SUMS-x86_64`, text);
  if (signature) {
    served.set(`/${tag}/SHA256SUMS-x86_64.sig`, signature);
    names.push("SHA256SUMS-x86_64.sig");
  }
  const assets = names.map((name) => ({ name, size: 1, browser_download_url: `${server.url}${tag}/${name}` }));
  return { tag_name: tag, draft: false, published_at: "2027-01-01T09:00:00Z", assets };
}

const publisher = async () => {
  const environment = { GITHUB_API_URL: server.url.origin, GITHUB_REPOSITORY: "o/r", ACTIONS_ID_TOKEN_REQUEST_URL: `${server.url}identity?a=b` };
  return new Publisher(new GitHub(environment), await Manifests.withKeys([pem]), `${server.url}list/`, ["nightly", "yearly"], 1);
};

beforeEach(() => {
  onList = [];
  failures = 0;
});

test("signed releases the list lacks are added once, oldest first", async () => {
  const [old, young] = [manifest("20270101.081516"), manifest("20270102.081516")];
  onGitHub = [
    release("nightly-20270102T0815", young, await sign(young)),
    release("yearly-20270101T0815", old, await sign(old)),
    release("nightly-20261001T0815", old, null),
    release("nightly-20261002T0815", old, await sign(young)),
    release("by-hand", old, await sign(old)),
  ];
  const adds = await publisher();
  expect(await adds.add(await adds.missing(), "us")).toEqual([]);
  expect(onList.map(({ tag, version }) => `${tag} ${version}`)).toEqual([
    "yearly-20270101T0815 20270101.081516",
    "nightly-20270102T0815 20270102.081516",
  ]);
  expect(onList[0].files[0]).toEqual({ name: "SHA256SUMS", size: 1, addresses: [`${server.url}yearly-20270101T0815/SHA256SUMS-x86_64`] });
  expect(await adds.missing()).toEqual([]);
});

test("a refused release is named", async () => {
  const text = manifest("20270102.081516");
  onGitHub = [release("nightly-20270102T0815", text, await sign(text))];
  const adds = await publisher();
  expect(await adds.add(await adds.missing(), "them")).toEqual(["nightly-20270102T0815: 403 no"]);
});

test("a list that is not up yet is asked again, but not for ever", async () => {
  const text = manifest("20270102.081516");
  onGitHub = [release("nightly-20270102T0815", text, await sign(text))];
  const adds = await publisher();
  failures = 3;
  const missing = await adds.missing();
  failures = 3;
  expect(await adds.add(missing, "us")).toEqual([]);
  expect(onList.length).toBe(1);
  failures = 4;
  expect(adds.missing()).rejects.toThrow("503");
});
