// Signs which version is each channel's newest, with the time of signing.
//
//   LOSOS_RELEASE_KEY=... GITHUB_REPOSITORY=... bun tools/sign-newest.ts nixos/keys OUT
//
// A release's own signature says that it is LosOS's, and not that it is the
// newest: whoever can change the site could go on offering an old one. So
// docs.yml runs this every day, and writes for each channel
//
//   OUT/<channel>/x86_64/newest       what Newest.text gives
//   OUT/<channel>/x86_64/newest.sig   its signature by the release key
//
// An installed system that has not seen a fresh one for a week says so
// (nixos/modules/update-confirmed.nix).
import { picked } from "../website/release-index.js";

/** What a PEM block holds. */
class Pem {
  static decode(text: string): Uint8Array<ArrayBuffer> {
    return Uint8Array.fromBase64(text.replace(/-----[^-]+-----|\s/g, ""));
  }
}

/** The release keys' public halves, any of which may have signed. */
class PublicKeys {
  readonly #keys: CryptoKey[];

  private constructor(keys: CryptoKey[]) {
    this.#keys = keys;
  }

  static async read(folder: string): Promise<PublicKeys> {
    const names = [...new Bun.Glob("release-signing*.pem").scanSync(folder)];
    const keys = names.map(async (name) => {
      const der = Pem.decode(await Bun.file(`${folder}/${name}`).text());
      return crypto.subtle.importKey("spki", der, "Ed25519", false, ["verify"]);
    });
    return new PublicKeys(await Promise.all(keys));
  }

  async signed(data: BufferSource, signature: BufferSource): Promise<boolean> {
    const checks = this.#keys.map((key) => crypto.subtle.verify("Ed25519", key, signature, data));
    return (await Promise.all(checks)).includes(true);
  }
}

/** One channel's newest release, as its index on the site lists it. */
class Newest {
  readonly #channel: string;
  readonly #urls: Map<string, string>;

  constructor(key: string, index: string) {
    this.#channel = key.slice(0, key.indexOf("/"));
    this.#urls = new Map(index.split("\n").map((line) => {
      const [name = "", , url = ""] = line.split(" ");
      return [name, url];
    }));
  }

  async #get(name: string): Promise<ArrayBuffer> {
    const url = this.#urls.get(name);
    if (!url) throw new Error(`the release has no ${name}`);
    const response = await fetch(url);
    if (!response.ok) throw new Error(`${url}: ${response.status}`);
    return response.arrayBuffer();
  }

  /** The version its manifest names, once a release key has signed that. */
  async #version(keys: PublicKeys): Promise<string> {
    const manifest = await this.#get("SHA256SUMS");
    if (!(await keys.signed(manifest, await this.#get("SHA256SUMS.sig")))) {
      throw new Error("the release key did not sign its manifest");
    }
    const names = new TextDecoder().decode(manifest).matchAll(/^[0-9a-f]+ .+_([^_\s]+)_x86_64\.efi$/gm);
    const versions = new Set([...names].map((match) => match[1]));
    const [version] = versions;
    if (!version || versions.size !== 1) throw new Error("its manifest names no single version");
    return version;
  }

  async text(keys: PublicKeys, seconds: number): Promise<string> {
    const version = await this.#version(keys);
    return `losos-desktop newest\nchannel ${this.#channel}\nversion ${version}\nsigned ${seconds}\n`;
  }
}

const [folder, out] = Bun.argv.slice(2);
const secret = process.env.LOSOS_RELEASE_KEY;
if (!folder || !out) throw new Error("usage: sign-newest.ts KEYS OUT");
if (secret) {
  const keys = await PublicKeys.read(folder);
  const key = await crypto.subtle.importKey("pkcs8", Pem.decode(secret), "Ed25519", false, ["sign"]);
  const seconds = Math.floor(Date.now() / 1000);
  for (const [name, { text: index }] of Object.entries<{ text: string }>(await picked())) {
    try {
      const text = await new Newest(name, index).text(keys, seconds);
      const data = new TextEncoder().encode(text);
      const signature = await crypto.subtle.sign("Ed25519", key, data);
      if (!(await keys.signed(data, signature))) throw new Error("no public key in the tree fits LOSOS_RELEASE_KEY");
      await Bun.write(`${out}/${name}/newest`, text);
      await Bun.write(`${out}/${name}/newest.sig`, signature);
      console.log(text);
    } catch (error) {
      // The other channels' systems still get theirs.
      console.log(`::error::${name}: ${error instanceof Error ? error.message : error}`);
      process.exitCode = 1;
    }
  }
} else {
  console.log("::notice::LOSOS_RELEASE_KEY is not set, so nothing says which release is the newest.");
}
