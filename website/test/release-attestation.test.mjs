// release-attestation.js and github-certificates.js, without GitHub.
import { test } from "node:test";
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const { pick } = require("../release-index.js");
const { digest, file } = require("../release-attestation.js");
const { sort } = require("../github-certificates.js");

const key = (name) => readFile(new URL(`../../nixos/keys/${name}.pem`, import.meta.url), "utf8");

test("the manifest's hash is the one GitHub gives its asset", () => {
  const assets = ["SHA256SUMS-x86_64", "SHA256SUMS-x86_64.gpg", "os_1_x86_64.efi"].map((name) => ({
    name,
    size: 1,
    digest: `sha256:${name}`,
    browser_download_url: `https://example.com/${name}`,
  }));
  const release = pick([{ tag_name: "nightly-20261016T1200", assets }])["nightly/x86_64"];
  assert.equal(digest(release), "sha256:SHA256SUMS-x86_64");
});

test("the file has the bundles and the certificates, and no address of GitHub's", () => {
  const answer = { attestations: [{ bundle: { a: 1 }, bundle_url: "https://example.com/?sig=1" }] };
  assert.deepEqual(JSON.parse(file(answer, ["one\n", "two\n"])), {
    attestations: [{ bundle: { a: 1 } }],
    certificates: "one\ntwo\n",
  });
});

test("the root is told from the certificates below it, and the old ones are left out", async () => {
  const [root, others] = await Promise.all([key("attestation-root"), key("attestation-certificates")]);
  const pems = `${root}${others}`.split(/(?<=-----END CERTIFICATE-----\n)/);
  const raw = (pem) => ({ rawBytes: pem.replace(/-----[^-]+-----|\s/g, "") });
  const list = {
    certificateAuthorities: [{ certChain: { certificates: pems.map(raw) } }],
    timestampAuthorities: [{ certChain: { certificates: pems.map(raw) } }],
  };
  const now = sort(list, new Date("2027-01-02"));
  assert.deepEqual(now.roots, [root]);
  assert.equal(now.others.join(""), others);
  assert.deepEqual(sort(list, new Date("2034-01-01")), { roots: [], others: [] });
});
