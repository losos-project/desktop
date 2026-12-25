//! Names no page can guess.

use std::collections::HashMap;

/// Makes them: 128 random bits as hex.
pub struct Token;

impl Token {
    /// A new one. There is no fallback: a clock reading in its place, as
    /// there once was, is a token a page could guess.
    ///
    /// # Panics
    /// When the kernel gives no random bytes.
    #[must_use]
    pub fn random() -> String {
        let mut bytes = [0u8; 16];
        // SAFETY: `bytes` is 16 writable bytes. getrandom(2) fills a request
        // this small whole, uninterrupted, once the kernel's pool is ready,
        // which it is long before a browser starts.
        let filled = unsafe { libc::getrandom(bytes.as_mut_ptr().cast(), bytes.len(), 0) };
        assert_eq!(
            usize::try_from(filled),
            Ok(bytes.len()),
            "getrandom fills 16 bytes"
        );
        format!("{:032x}", u128::from_be_bytes(bytes))
    }
}

/// Each extension's secret, by the extension's id: its own, so that one
/// extension's pages cannot pass for another's. It is kept when the
/// extension reloads, or its pages still open could not register again.
#[derive(Default)]
pub struct Secrets(HashMap<String, String>);

impl Secrets {
    /// Gives extension `id` a secret, unless it has one.
    pub fn make(&mut self, id: &str) {
        self.0.entry(id.to_owned()).or_insert_with(Token::random);
    }

    /// Extension `id`'s secret; empty, which proves nothing, before
    /// [`Self::make`].
    pub fn of(&self, id: &str) -> &str {
        self.0.get(id).map_or("", String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_extension_has_a_secret_of_its_own_and_keeps_it() {
        let mut secrets = Secrets::default();
        assert_eq!(secrets.of("a"), "");
        secrets.make("a");
        secrets.make("b");
        let first = secrets.of("a").to_owned();
        assert_eq!(first.len(), 32);
        assert_ne!(first, secrets.of("b"));
        secrets.make("a");
        assert_eq!(first, secrets.of("a"));
    }
}
