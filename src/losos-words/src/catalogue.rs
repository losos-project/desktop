//! Every translation in `locales/`, built into the program.

use std::borrow::Cow;

rust_i18n::i18n!("../../locales");

/// The translations.
pub struct Catalogue;

impl Catalogue {
    /// What `english` is in `locale`, or in its language without the country.
    pub fn find(locale: &str, english: &str) -> Option<&'static str> {
        if locale.starts_with("en") {
            return None;
        }
        match _rust_i18n_try_translate(locale, english)? {
            Cow::Borrowed(text) => Some(text),
            // Only translations loaded while running are owned, and there are none.
            Cow::Owned(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;
