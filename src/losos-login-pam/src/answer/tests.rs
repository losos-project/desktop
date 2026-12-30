use std::{ptr, slice};

use super::*;

#[test]
fn reads_a_typed_answer_and_overwrites_it() {
    // SAFETY: strdup copies a NUL-terminated string to malloc's memory,
    // which only `typed` uses.
    let mut typed = unsafe { Typed::take(libc::strdup(c"old-secret".as_ptr())) }.unwrap();
    assert_eq!(typed.text(), "old-secret");
    typed.overwrite();
    // SAFETY: the ten letters and the NUL are still `typed`'s.
    let left = unsafe { slice::from_raw_parts(typed.0.as_ptr().cast::<u8>(), 11) };
    assert_eq!(left, [0; 11]);
}

#[test]
fn takes_an_empty_answer_and_no_answer() {
    // SAFETY: as above.
    let empty = unsafe { Typed::take(libc::strdup(c"".as_ptr())) }.unwrap();
    assert_eq!(empty.text(), "");
    // SAFETY: null is allowed.
    assert!(unsafe { Typed::take(ptr::null_mut()) }.is_none());
}
