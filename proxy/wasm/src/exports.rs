//! The functions the host calls, by the names it knows (`proxy/lib/core.ts`).
//!
//! Strings go in and out over linear memory: the host calls `alloc`, writes
//! UTF-8, calls a function, and gets back `(ptr << 32) | len` of a string it
//! must hand to `free` after copying.

use crate::buffer::Buffer;

/// The functions of `losos_proxy.wasm`.
struct Exports;

impl Exports {
    /// Reserve `len` bytes for the host to write a string into. The call
    /// that takes them releases them.
    #[unsafe(no_mangle)]
    extern "C" fn alloc(len: usize) -> *mut u8 {
        Buffer::zeroed(len).into_host().0
    }

    /// Release a string a function below returned.
    ///
    /// # Safety
    /// `ptr` and `len` must be exactly what a function below returned, and
    /// must not be used afterwards.
    #[unsafe(no_mangle)]
    unsafe extern "C" fn free(ptr: *mut u8, len: usize) {
        // SAFETY: the caller's promise.
        drop(unsafe { Buffer::from_host(ptr, len) });
    }

    /// Take the host's string, and hand back what `decide` answers.
    ///
    /// # Safety
    /// `ptr` and `len` must come from [`Self::alloc`]; ownership passes here.
    unsafe fn call(ptr: *mut u8, len: usize, decide: fn(&str) -> String) -> u64 {
        // SAFETY: the caller's promise.
        let input = unsafe { Buffer::from_host(ptr, len) };
        let (ptr, len) = input.answer(decide).into_host();
        ((ptr as u64) << 32) | len as u64
    }

    /// # Safety
    /// As for [`Self::call`].
    #[unsafe(no_mangle)]
    unsafe extern "C" fn plan(ptr: *mut u8, len: usize) -> u64 {
        // SAFETY: the caller's promise.
        unsafe { Self::call(ptr, len, losos_proxy::plan) }
    }

    /// # Safety
    /// As for [`Self::call`].
    #[unsafe(no_mangle)]
    unsafe extern "C" fn pick(ptr: *mut u8, len: usize) -> u64 {
        // SAFETY: as for `plan`.
        unsafe { Self::call(ptr, len, losos_proxy::pick) }
    }

    /// # Safety
    /// As for [`Self::call`].
    #[unsafe(no_mangle)]
    unsafe extern "C" fn narinfo(ptr: *mut u8, len: usize) -> u64 {
        // SAFETY: as for `plan`.
        unsafe { Self::call(ptr, len, losos_proxy::narinfo) }
    }

    /// # Safety
    /// As for [`Self::call`].
    #[unsafe(no_mangle)]
    unsafe extern "C" fn ping(ptr: *mut u8, len: usize) -> u64 {
        // SAFETY: as for `plan`.
        unsafe { Self::call(ptr, len, losos_proxy::ping) }
    }

    /// # Safety
    /// As for [`Self::call`].
    #[unsafe(no_mangle)]
    unsafe extern "C" fn counts(ptr: *mut u8, len: usize) -> u64 {
        // SAFETY: as for `plan`.
        unsafe { Self::call(ptr, len, losos_proxy::Dates::counts) }
    }

    /// # Safety
    /// As for [`Self::call`].
    #[unsafe(no_mangle)]
    unsafe extern "C" fn policy(ptr: *mut u8, len: usize) -> u64 {
        // SAFETY: as for `plan`.
        unsafe { Self::call(ptr, len, losos_proxy::policy) }
    }
}
