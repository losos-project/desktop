//! `losos_proxy.wasm`: how the proxy's decisions (`losos_proxy`) are called
//! from JavaScript (`proxy/lib/core.ts`), and nothing else. Only the host may
//! call the exports. They exist for WebAssembly alone, because a `free` in a
//! program for Linux would replace the C library's.

#[cfg(any(target_arch = "wasm32", test))]
mod buffer;
#[cfg(target_arch = "wasm32")]
mod exports;
