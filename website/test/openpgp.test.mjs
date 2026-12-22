// The flasher's signature check, on a manifest the release key really signed
// (the Windows installer's test data) and on ones it did not.
import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { RELEASE_KEY, verifies } from "../static/flasher/openpgp.js";
import { Release } from "../static/flasher/release.js";

const root = new URL("../../", import.meta.url);
const data = (name) => new Uint8Array(readFileSync(new URL(`src/losos-windows-installer/tests/data/${name}`, root)));
const manifest = data("SHA256SUMS");
const signature = data("SHA256SUMS.gpg");

test("the pinned key is the one releases are signed with", () => {
  const armoured = readFileSync(new URL("nixos/keys/update-signing.asc", root), "utf8");
  const body = armoured.split(/\r?\n\r?\n/)[1].split(/\r?\n[=-]/)[0];
  const packet = Buffer.from(body, "base64");
  // The primary key's packet: algorithm 22 with Ed25519's curve, then the
  // point as a 263-bit integer that starts 0x40.
  const prefix = Buffer.from("16092b06010401da470f01010740", "hex");
  const at = packet.indexOf(prefix) + prefix.length;
  assert.equal(packet.subarray(at, at + 32).toString("hex"), RELEASE_KEY);
});

test("a release the key signed opens", async () => {
  const release = await Release.open(manifest, signature);
  const [[name, sum]] = release.sums;
  release.check(name, sum);
  assert.throws(() => release.check(name, "0".repeat(64)), /does not match/);
  assert.throws(() => release.check("other.img", sum), /does not match/);
});

test("a changed manifest, another key and a changed signature do not", async () => {
  const changed = manifest.slice();
  changed[0] ^= 1;
  await assert.rejects(Release.open(changed, signature), /not signed/);
  assert.equal(await verifies(manifest, signature, `${RELEASE_KEY.slice(0, 62)}6b`).catch(() => false), false);
  const forged = signature.slice();
  forged[forged.length - 1] ^= 1;
  await assert.rejects(Release.open(manifest, forged), /not signed/);
});

test("anything but one detached signature is refused", async () => {
  const twice = new Uint8Array([...signature, ...signature]);
  for (const bytes of [new Uint8Array(), signature.slice(0, 40), twice, new TextEncoder().encode("-----BEGIN PGP")]) {
    await assert.rejects(verifies(manifest, bytes));
  }
});

test("one's own build is checked for damage only", async () => {
  const bytes = new TextEncoder().encode("image");
  const sum = createHash("sha256").update(bytes).digest("hex");
  const release = Release.unsigned(new TextEncoder().encode(`${sum}  a_1_gsi-vbmeta.img\n`));
  assert.equal(release.find("_gsi-vbmeta.img"), "a_1_gsi-vbmeta.img");
  await release.checkBlob("a_1_gsi-vbmeta.img", new Blob([bytes]), () => {});
  await assert.rejects(release.checkBlob("a_1_gsi-vbmeta.img", new Blob(["other"]), () => {}));
});
