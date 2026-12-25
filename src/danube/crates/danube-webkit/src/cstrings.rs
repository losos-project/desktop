//! Strings between Rust and C: copied out of what WebKit and GLib hand over,
//! and made into what their calls take.

use std::ffi::{c_char, CStr, CString};
use std::path::Path;
use std::ptr;

use crate::ffi::gssize;

/// A borrowed C string as an owned Rust one; `None` for NULL.
pub(super) unsafe fn string(s: *const c_char) -> Option<String> {
    if s.is_null() {
        None
    } else {
        Some(unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned())
    }
}

/// A Rust string as a C one, with any NUL cut off rather than failing: a
/// URL or title never legitimately has one.
pub(super) fn cstring(s: &str) -> CString {
    let s = s.split('\0').next().unwrap_or_default();
    CString::new(s).expect("NUL removed")
}

pub(super) fn cpath(path: &Path) -> CString {
    cstring(&path.to_string_lossy())
}

/// A NULL-terminated array of C strings WebKit keeps, copied out.
pub(super) unsafe fn strings(list: *const *const c_char) -> Vec<String> {
    let mut out = Vec::new();
    if list.is_null() {
        return out;
    }
    let mut at = list;
    while let Some(s) = unsafe { string(*at) } {
        out.push(s);
        at = unsafe { at.add(1) };
    }
    out
}

/// A NULL-terminated array of C strings for a list of patterns; `None`
/// for an empty list, which WebKit reads as "everywhere".
pub(super) struct StringList {
    _owned: Vec<CString>,
    ptrs: Vec<*const c_char>,
}

impl StringList {
    pub(super) fn new(items: &[String]) -> Self {
        let owned: Vec<CString> = items.iter().map(|s| cstring(s)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|s| s.as_ptr()).collect();
        ptrs.push(ptr::null());
        Self {
            _owned: owned,
            ptrs,
        }
    }

    pub(super) fn as_ptr(&self) -> *const *const c_char {
        if self.ptrs.len() == 1 {
            ptr::null()
        } else {
            self.ptrs.as_ptr()
        }
    }
}

/// A length as GLib takes it, where a negative one means "up to the NUL".
/// Nothing in memory is longer than `gssize::MAX`.
pub(super) fn signed_len(len: usize) -> gssize {
    gssize::try_from(len).unwrap_or(gssize::MAX)
}

/// A world name as WebKit takes it: NULL for the page's own.
pub(super) fn world(name: Option<&str>) -> Option<CString> {
    name.map(cstring)
}

pub(super) fn world_ptr(name: Option<&CStr>) -> *const c_char {
    name.map_or(ptr::null(), CStr::as_ptr)
}
