// Just enough OpenPGP (RFC 4880) to check who signed a release: one detached
// version 4 signature by one Ed25519 key, which is what CI writes and what
// systemd-sysupdate checks with gpg on the desktop. Everything else in the
// format is refused, not guessed at. The Ed25519 itself is the browser's own.

// The release key, nixos/keys/update-signing.asc: its Ed25519 point. A copy,
// so that nothing the page downloads can name another key; the tests hold it
// against that file.
export const RELEASE_KEY = "2bbdd9fdb44e3ddc3ebd9efe7c7ea768955b2e3528ed7d883aabfb241f04f46a";

const SIGNATURE_PACKET = 2;
const BINARY_DOCUMENT = 0x00;
const EDDSA = 22;
const HASHES = { 8: "SHA-256", 9: "SHA-384", 10: "SHA-512" };

const fromHex = (hex) => Uint8Array.from(hex.match(/../g), (byte) => parseInt(byte, 16));

function concat(...parts) {
  const out = new Uint8Array(parts.reduce((length, part) => length + part.length, 0));
  let at = 0;
  for (const part of parts) {
    out.set(part, at);
    at += part.length;
  }
  return out;
}

// Reads bytes in order, and refuses to read past the end.
class Cursor {
  constructor(bytes) {
    this.bytes = bytes;
    this.at = 0;
  }
  take(length) {
    if (this.at + length > this.bytes.length) throw new Error("the signature is cut off");
    this.at += length;
    return this.bytes.subarray(this.at - length, this.at);
  }
  number(length) {
    return this.take(length).reduce((value, byte) => value * 256 + byte, 0);
  }
  // A multiprecision integer, as the 32 bytes of an Ed25519 half: its
  // leading zeros are not stored.
  half() {
    const bytes = this.take(Math.ceil(this.number(2) / 8));
    if (bytes.length > 32) throw new Error("the signature is not an Ed25519 one");
    return concat(new Uint8Array(32 - bytes.length), bytes);
  }
  // One packet's kind and body.
  packet() {
    const tag = this.number(1);
    if (!(tag & 0x80)) throw new Error("this is not a binary OpenPGP signature");
    if (!(tag & 0x40)) {
      const size = tag & 3;
      if (size === 3) throw new Error("the signature's length is not given");
      return { kind: (tag >> 2) & 15, body: this.take(this.number(1 << size)) };
    }
    const first = this.number(1);
    if (first >= 224 && first < 255) throw new Error("the signature is in pieces");
    const length = first < 192 ? first : first < 224 ? (first - 192) * 256 + this.number(1) + 192 : this.number(4);
    return { kind: tag & 63, body: this.take(length) };
  }
}

function parse(bytes) {
  const file = new Cursor(bytes);
  const { kind, body } = file.packet();
  if (kind !== SIGNATURE_PACKET || file.at !== bytes.length) throw new Error("this is not one detached signature");
  const packet = new Cursor(body);
  const [version, type, key, digest] = packet.take(4);
  if (version !== 4 || type !== BINARY_DOCUMENT || key !== EDDSA || !HASHES[digest]) {
    throw new Error("this is not the kind of signature a release has");
  }
  packet.take(packet.number(2));
  const signed = body.subarray(0, packet.at);
  // What is not covered by the signature, and the digest's first two bytes.
  packet.take(packet.number(2));
  packet.take(2);
  return { hash: HASHES[digest], signed, signature: concat(packet.half(), packet.half()) };
}

// Whether `signature`, a detached one, is `key`'s over `data`.
export async function verifies(data, signature, key = RELEASE_KEY) {
  const { hash, signed, signature: raw } = parse(signature);
  const length = new Uint8Array(4);
  new DataView(length.buffer).setUint32(0, signed.length);
  const trailer = Uint8Array.of(4, 0xff, ...length);
  const digest = await crypto.subtle.digest(hash, concat(data, signed, trailer));
  let point;
  try {
    point = await crypto.subtle.importKey("raw", fromHex(key), "Ed25519", false, ["verify"]);
  } catch {
    throw new Error("This browser cannot check a release's signature (Ed25519). Update it and try again.");
  }
  return crypto.subtle.verify("Ed25519", point, raw, digest);
}
