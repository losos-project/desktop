// Writes the certificates GitHub signs its releases' attestations with into
// nixos/keys/attestation-certificates.pem, for images and installers that
// cannot get them from the documentation site. tools/update-lockfiles runs it
// every week.
//
//   bun tools/attestation-certificates.ts nixos/keys
//
// The root they lead to, attestation-root.pem, is only compared. A new one
// means that GitHub changed whom LosOS has to trust, which a person decides.
import { certificates } from "../website/github-certificates.js";

/** The two files, in the folder of the image's public keys. */
class Keys {
  readonly #folder: string;

  constructor(folder: string) {
    this.#folder = folder;
  }

  async update(): Promise<void> {
    const { roots, others } = await certificates();
    const root = await this.#file("attestation-root").text();
    if (!roots.includes(root)) throw new Error("GitHub no longer names the root LosOS trusts");
    if (roots.length > 1) console.error("::warning::GitHub names a second root for its attestations.");
    const file = this.#file("attestation-certificates");
    const pem = others.join("");
    if ((await file.text()) === pem) return;
    await file.write(pem);
    console.log("- `nixos/keys/attestation-certificates.pem`: the certificates GitHub signs with now");
  }

  #file(name: string): Bun.BunFile {
    return Bun.file(`${this.#folder}/${name}.pem`);
  }
}

await new Keys(Bun.argv[2] ?? "nixos/keys").update();
