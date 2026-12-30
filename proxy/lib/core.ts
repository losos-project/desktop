// The decisions themselves: losos_proxy.wasm, which build.sh makes of src/
// and wasm/, and how a string gets into it and back.

// What wasm/src/exports.rs exports. Each decision takes a string and returns
// one, both passed through linear memory; the result is a pointer and a length
// packed into one i64.
interface Exports {
  memory: WebAssembly.Memory;
  alloc(length: number): number;
  free(ptr: number, length: number): void;
  plan(ptr: number, length: number): bigint;
  pick(ptr: number, length: number): bigint;
  narinfo(ptr: number, length: number): bigint;
  ping(ptr: number, length: number): bigint;
  counts(ptr: number, length: number): bigint;
  policy(ptr: number, length: number): bigint;
}

export interface Core {
  plan(path: string): string;
  pick(input: string): string;
  narinfo(input: string): string;
  ping(input: string): string;
  counts(date: string): string;
  policy(input: string): string;
}

type Call = "plan" | "pick" | "narinfo" | "ping" | "counts" | "policy";

// Wrap an instantiated losos_proxy.wasm in the calls it exports.
export function bind(instance: WebAssembly.Instance): Core {
  const wasm = instance.exports as unknown as Exports;
  const encoder = new TextEncoder();
  const decoder = new TextDecoder();
  const call = (name: Call, input: string): string => {
    const bytes = encoder.encode(input);
    const ptr = wasm.alloc(bytes.length);
    new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
    const packed = wasm[name](ptr, bytes.length);
    const outPtr = Number(packed >> 32n);
    const outLen = Number(packed & 0xffffffffn);
    const out = decoder.decode(new Uint8Array(wasm.memory.buffer, outPtr, outLen));
    wasm.free(outPtr, outLen);
    return out;
  };
  return {
    plan: (path: string) => call("plan", path),
    pick: (input: string) => call("pick", input),
    narinfo: (input: string) => call("narinfo", input),
    ping: (input: string) => call("ping", input),
    counts: (date: string) => call("counts", date),
    policy: (input: string) => call("policy", input),
  };
}
