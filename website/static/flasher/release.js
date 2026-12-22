// What a release says its files are: SHA256SUMS, once its signature shows
// that it is LosOS's and not whoever serves it.

import { verifies } from "./openpgp.js";
import { Sha256 } from "./sha256.js";

export class Release {
  constructor(sums) {
    this.sums = sums;
  }

  // The release whose SHA256SUMS and SHA256SUMS.gpg are these bytes.
  static async open(manifest, signature) {
    if (!(await verifies(manifest, signature))) {
      throw new Error("SHA256SUMS is not signed with LosOS's release key, so nothing from this release is used.");
    }
    return Release.unsigned(manifest);
  }

  // The same without asking who wrote it: only for someone's own build.
  static unsigned(manifest) {
    const sums = new Map();
    for (const line of new TextDecoder().decode(manifest).split("\n")) {
      const match = line.match(/^([0-9a-f]{64}) [ *](.+)$/);
      if (match) sums.set(match[2], match[1]);
    }
    return new Release(sums);
  }

  // The name of the file that ends in `suffix`.
  find(suffix) {
    return [...this.sums.keys()].find((name) => name.endsWith(suffix));
  }

  check(name, sha256) {
    if (this.sums.get(name) !== sha256) throw new Error(`${name} does not match the release's SHA256SUMS.`);
  }

  async checkBlob(name, blob, onBytes) {
    const hash = new Sha256();
    const reader = blob.stream().getReader();
    let at = 0;
    for (;;) {
      const { value, done } = await reader.read();
      if (done) break;
      hash.update(value);
      at += value.length;
      onBytes(at, blob.size);
    }
    this.check(name, hash.hex());
  }
}
