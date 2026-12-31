// A LosOS Desktop's side of the tokens, as src/losos-ping has it, for the
// tests: RFC 9474's steps over node's own RSA.
import { constants, createHash, createPublicKey, generateKeyPairSync, publicEncrypt, randomBytes, type KeyObject } from "node:crypto";
import { Signer } from "../lib/signer.ts";

const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });

/** The service's signer, with a key of the tests' own. */
export const signer = Signer.from({
  read: async () => privateKey.export({ format: "der", type: "pkcs8" }).toString("base64"),
  keep: () => Promise.reject(new Error("there is a key")),
});

const number = (bytes: Uint8Array) => BigInt(`0x${Buffer.from(bytes).toString("hex")}`);
const bytes = (value: bigint) => Buffer.from(value.toString(16).padStart(512, "0"), "hex");
const hash = (...parts: Uint8Array[]) => createHash("sha384").update(Buffer.concat(parts)).digest();
const n = number(Buffer.from(publicKey.export({ format: "jwk" }).n as string, "base64url"));

function inverse(of: bigint): bigint {
  let [a, b, x, y] = [of, n, 1n, 0n];
  while (b) [a, b, x, y] = [b, a % b, y, x - (a / b) * y];
  return ((x % n) + n) % n;
}

// EMSA-PSS for a modulus of 2048 bits, SHA-384 and a salt of 48 bytes.
function encoded(message: Uint8Array): Buffer {
  const salt = randomBytes(48);
  const digest = hash(Buffer.alloc(8), hash(message), salt);
  const block = Buffer.concat([Buffer.alloc(158), Buffer.of(1), salt]);
  for (let at = 0; at < block.length; at += 48) {
    const counter = Buffer.alloc(4);
    counter.writeUInt32BE(at / 48);
    hash(digest, counter).forEach((byte, index) => {
      if (at + index < block.length) block[at + index] ^= byte;
    });
  }
  block[0] &= 0x7f;
  return Buffer.concat([block, digest, Buffer.of(0xbc)]);
}

const raw = (value: bigint, key: KeyObject = createPublicKey(publicKey.export({ format: "pem", type: "spki" }))) =>
  number(publicEncrypt({ key, padding: constants.RSA_NO_PADDING }, bytes(value)));

/** A token for `day`: the number to have signed, and the token from its signature. */
export function wanted(day: string): { blinded: Buffer; token(signature: Uint8Array): string } {
  const randomizer = randomBytes(32);
  const factor = number(randomBytes(255));
  const message = number(encoded(Buffer.concat([randomizer, Buffer.from(`losos-ping ${day}`)])));
  return {
    blinded: bytes((message * raw(factor)) % n),
    token: (signature) =>
      [day, randomizer.toString("base64url"), bytes((number(signature) * inverse(factor)) % n).toString("base64url")].join("."),
  };
}
