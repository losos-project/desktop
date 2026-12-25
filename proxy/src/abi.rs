//! The linear-memory interface. Only compiled for the target the host loads,
//! so `cargo test` exercises the functions it wraps directly.

use std::ptr::slice_from_raw_parts_mut;

/// Every buffer that crosses is a boxed slice, whose allocation is exactly
/// its length -- so `(ptr, len)` is all either side needs to free it.
fn leak(bytes: Box<[u8]>) -> (*mut u8, usize) {
    let len = bytes.len();
    (Box::into_raw(bytes).cast::<u8>(), len)
}

/// Reserve `len` bytes for the host to write a string into.
#[unsafe(no_mangle)]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    leak(vec![0; len].into_boxed_slice()).0
}

/// Release a string a function below returned.
///
/// # Safety
///
/// `ptr` and `len` must be exactly what a function below returned, and
/// must not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn free(ptr: *mut u8, len: usize) {
    drop(unsafe { Box::from_raw(slice_from_raw_parts_mut(ptr, len)) });
}

/// Take the host's string, run `f`, and hand back the answer.
///
/// Invalid UTF-8 is answered with the empty string, which every caller
/// already treats as "no".
unsafe fn call(ptr: *mut u8, len: usize, f: fn(&str) -> String) -> u64 {
    let input = unsafe { Box::from_raw(slice_from_raw_parts_mut(ptr, len)) };
    let output = std::str::from_utf8(&input).map(f).unwrap_or_default();
    let (out_ptr, out_len) = leak(output.into_bytes().into_boxed_slice());
    ((out_ptr as u64) << 32) | out_len as u64
}

/// # Safety
///
/// `ptr` and `len` must come from [`alloc`]; ownership passes here.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn plan(ptr: *mut u8, len: usize) -> u64 {
    unsafe { call(ptr, len, super::plan) }
}

/// # Safety
///
/// As for [`plan`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pick(ptr: *mut u8, len: usize) -> u64 {
    unsafe { call(ptr, len, super::pick) }
}

/// # Safety
///
/// As for [`plan`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn narinfo(ptr: *mut u8, len: usize) -> u64 {
    unsafe { call(ptr, len, super::narinfo) }
}

/// # Safety
///
/// As for [`plan`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ping(ptr: *mut u8, len: usize) -> u64 {
    unsafe { call(ptr, len, super::ping) }
}

/// # Safety
///
/// As for [`plan`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn policy(ptr: *mut u8, len: usize) -> u64 {
    unsafe { call(ptr, len, super::policy) }
}
