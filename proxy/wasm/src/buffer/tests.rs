use super::*;

/// What the host does: asks for memory, writes `text` there, calls, copies
/// the answer, and frees it.
fn call(text: &[u8], decide: fn(&str) -> String) -> Vec<u8> {
    let (ptr, len) = Buffer::zeroed(text.len()).into_host();
    assert_eq!(len, text.len());
    // SAFETY: `len` bytes were just reserved at `ptr`.
    unsafe { ptr.copy_from_nonoverlapping(text.as_ptr(), len) };
    // SAFETY: `into_host` gave both, and neither is used again.
    let (ptr, len) = unsafe { Buffer::from_host(ptr, len) }
        .answer(decide)
        .into_host();
    // SAFETY: as above.
    unsafe { Buffer::from_host(ptr, len) }.0.into_vec()
}

#[test]
fn a_string_goes_in_and_another_comes_out() {
    let plan = call(b"no/such/page", losos_proxy::plan);
    assert_eq!(plan, losos_proxy::plan("no/such/page").into_bytes());
    assert_eq!(call("ä".as_bytes(), |s| s.repeat(3)), "äää".as_bytes());
}

#[test]
fn an_empty_string_and_an_empty_answer_cross() {
    assert_eq!(call(b"", |s| format!("[{s}]")), b"[]");
    assert_eq!(call(b"text", |_| String::new()), b"");
}

#[test]
fn text_that_is_not_utf8_is_answered_with_nothing() {
    assert_eq!(call(b"\xff\xfe", |_| "called".into()), b"");
}
