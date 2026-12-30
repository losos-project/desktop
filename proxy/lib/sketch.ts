// A HyperLogLog: how many different ids were added, to within about 1%, from
// which no id can be read back. Kept here and not only in the store, so that
// the service has the counts while the store does not.

import { deflateRawSync, inflateRawSync } from "node:zlib";

const REGISTERS = 1 << 14;
const ALPHA = 0.7213 / (1 + 1.079 / REGISTERS);

export class Sketch {
  private readonly registers = new Uint8Array(REGISTERS);

  // An id is 64 hex digits of a SHA-256, already as random as a hash of it
  // would be: 14 bits choose the register, and it keeps the most leading
  // zeros the next 32 have shown.
  add(id: string): void {
    const at = Number.parseInt(id.slice(0, 4), 16) % REGISTERS;
    const zeros = Math.clz32(Number.parseInt(id.slice(4, 12), 16)) + 1;
    this.registers[at] = Math.max(this.registers[at], zeros);
  }

  /** Count what `other` has counted too. */
  merge(other: Sketch): void {
    other.registers.forEach((zeros, at) => {
      this.registers[at] = Math.max(this.registers[at], zeros);
    });
  }

  size(): number {
    let [sum, empty] = [0, 0];
    for (const zeros of this.registers) {
      sum += 2 ** -zeros;
      if (zeros === 0) empty += 1;
    }
    const estimate = (ALPHA * REGISTERS ** 2) / sum;
    const few = estimate <= 2.5 * REGISTERS && empty > 0;
    return Math.round(few ? REGISTERS * Math.log(REGISTERS / empty) : estimate);
  }

  /** As text for the store: a few bytes for a small count, up to 10 KB. */
  toString(): string {
    return deflateRawSync(this.registers).toString("base64");
  }

  /** What toString wrote; empty for anything else. */
  static parse(text: string): Sketch {
    const sketch = new Sketch();
    try {
      const registers = inflateRawSync(Buffer.from(text, "base64"), { maxOutputLength: REGISTERS });
      if (registers.length === REGISTERS) sketch.registers.set(registers);
    } catch {
      // Not one of these. The next save replaces it.
    }
    return sketch;
  }
}
