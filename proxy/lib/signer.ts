// The blind signatures behind the tokens (RFC 9474, RSABSSA-SHA384-PSS). The
// service signs a number that says nothing about the token, and later checks an
// ordinary RSA-PSS signature it has never seen. Both are OpenSSL's, through node.

import { constants, createPrivateKey, createPublicKey, generateKeyPairSync, privateDecrypt, publicEncrypt, verify, type KeyObject } from "node:crypto";
import type { Vault } from "./neon.ts";

const { RSA_NO_PADDING, RSA_PKCS1_PSS_PADDING } = constants;

/** The bytes of a blinded token and of its signature. */
export const SIGNED = 256;

export class Signer {
  private readonly secret: KeyObject;
  private readonly open: KeyObject;

  // `key` is the private key as PKCS #8, in base64 on one line.
  constructor(key: string) {
    this.secret = createPrivateKey({ key: Buffer.from(key, "base64"), format: "der", type: "pkcs8" });
    this.open = createPublicKey(this.secret);
    const { modulusLength } = this.secret.asymmetricKeyDetails ?? {};
    if (modulusLength !== SIGNED * 8) throw new Error("the key is not RSA of 2048 bits");
  }

  // The signer with the key in `vault`, which gets one if it has none. No one
  // sees that key. It is asked for once, at the first token or ping: reading it
  // at every start would keep a database busy that is free while it rests.
  static from(vault: Vault): () => Promise<Signer | undefined> {
    let signer: Signer | undefined;
    const read = async () => {
      const key = await vault.read();
      return key ? new Signer(key) : undefined;
    };
    return async () => {
      try {
        signer ??= await read();
        if (!signer) await vault.keep(Signer.newKey());
        signer ??= await read();
      } catch (error) {
        console.warn(`no key to sign with: ${(error as Error).message}`);
      }
      return signer;
    };
  }

  private static newKey(): string {
    const { privateKey } = generateKeyPairSync("rsa", { modulusLength: SIGNED * 8 });
    return privateKey.export({ format: "der", type: "pkcs8" }).toString("base64");
  }

  publicKey(): string {
    return this.open.export({ format: "pem", type: "spki" }).toString();
  }

  /** The signature of one blinded token. Throws for a number the key cannot sign. */
  sign(blinded: Uint8Array): Buffer {
    const signature = privateDecrypt({ key: this.secret, padding: RSA_NO_PADDING }, blinded);
    // A signature a fault spoiled would give the key away.
    const again = publicEncrypt({ key: this.open, padding: RSA_NO_PADDING }, signature);
    if (!again.equals(blinded)) throw new Error("the signature came out wrong");
    return signature;
  }

  /** Whether `signature` is this key's, of `message`. */
  signed(message: Uint8Array, signature: Uint8Array): boolean {
    return verify("sha384", message, { key: this.open, padding: RSA_PKCS1_PSS_PADDING, saltLength: 48 }, signature);
  }
}
