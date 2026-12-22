//! Names no page can guess.

/// Makes them: 128 random bits as hex.
pub struct Token;

impl Token {
    /// A new one. There is no fallback: a clock reading in its place, as
    /// there once was, is a token a page could guess.
    pub fn random() -> String {
        let mut bytes = [0u8; 16];
        // SAFETY: `bytes` is 16 writable bytes. getrandom(2) fills a request
        // this small whole, uninterrupted, once the kernel's pool is ready,
        // which it is long before a browser starts.
        let filled = unsafe { libc::getrandom(bytes.as_mut_ptr().cast(), bytes.len(), 0) };
        assert_eq!(filled, bytes.len() as isize, "getrandom fills 16 bytes");
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }
}
