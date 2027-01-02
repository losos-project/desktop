/** Reads a release's SHA256SUMS, once the release key has signed it. */
export class Manifests {
  private constructor(private readonly keys: CryptoKey[]) {}

  /** With the public halves in `pems`, any one of which will do. */
  static async withKeys(pems: string[]): Promise<Manifests> {
    const keys = pems.map((pem) => {
      const body = pem.replace(/-----[^-]+-----|\s/g, "");
      return crypto.subtle.importKey("spki", Uint8Array.fromBase64(body), "Ed25519", false, ["verify"]);
    });
    return new Manifests(await Promise.all(keys));
  }

  /** The version in the UKI's name, or null when no key signed these bytes. */
  async version(manifest: Uint8Array, signature: Uint8Array): Promise<string | null> {
    const checks = this.keys.map((key) => crypto.subtle.verify("Ed25519", key, signature, manifest));
    if (!(await Promise.all(checks)).includes(true)) return null;
    const text = new TextDecoder().decode(manifest);
    return text.match(/^[0-9a-f]{64} [ *]\S+_([0-9]{8}\.[0-9]{6})_x86_64\.efi$/m)?.[1] ?? null;
  }
}
