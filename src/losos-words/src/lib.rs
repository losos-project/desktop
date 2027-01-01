//! The text of this repository's own programs, in the language of the
//! computer, as `derisk-words` has derisk's. The code holds the English text,
//! `t!("Shut down")`, and a translation in `locales/*/de.toml` is looked up
//! by it, so a text that changes counts as untranslated again. CI fills those
//! files: docs/translations.md.

mod catalogue;
mod tag;

use std::fmt::Display;

pub use tag::Tag;

/// The text, in the language last given to [`Words::speak`].
pub struct Words;

impl Words {
    /// Has every text from now on be in the language of `locale`, as
    /// locale.conf writes it: `de_AT.UTF-8`.
    pub fn speak(locale: &str) {
        rust_i18n::set_locale(Tag::of(locale).as_str());
    }

    /// Speaks the language this program was started in.
    pub fn speak_environment() {
        if let Some(locale) = Tag::environment() {
            Self::speak(&locale);
        }
    }

    /// `english` in the language spoken, or as it is if nobody translated it.
    #[must_use]
    pub fn of(english: &'static str) -> &'static str {
        catalogue::Catalogue::find(&rust_i18n::locale(), english).unwrap_or(english)
    }

    /// `english` in the language spoken, with a value for each `%{name}`.
    #[must_use]
    pub fn filled(english: &'static str, values: &[(&str, &dyn Display)]) -> String {
        let names: Vec<&str> = values.iter().map(|(name, _)| *name).collect();
        let values: Vec<String> = values.iter().map(|(_, value)| value.to_string()).collect();
        rust_i18n::replace_patterns(Self::of(english), &names, &values)
    }
}

/// The text in the language spoken: a `&'static str`, or a `String` when it
/// has values to put in, as in `t!("Delete %{name}?", name = file.name())`.
#[macro_export]
macro_rules! t {
    ($english:literal $(,)?) => {
        $crate::Words::of($english)
    };
    ($english:literal, $($name:ident $(= $value:expr)?),+ $(,)?) => {{
        // Bound, so that the values are not held across an `await`.
        let text = $crate::Words::filled(
            $english,
            &[$((::core::stringify!($name), &$crate::value!($name $(= $value)?))),+],
        );
        text
    }};
}

/// A value of [`t!`]: the one given, or the variable of that name.
#[doc(hidden)]
#[macro_export]
macro_rules! value {
    ($name:ident) => {
        $name
    };
    ($name:ident = $value:expr) => {
        $value
    };
}

/// English text that is translated where it is shown, with [`Words::of`]: for
/// constants, which are made before a language is known.
#[macro_export]
macro_rules! mark {
    ($english:literal) => {
        $english
    };
}

#[cfg(test)]
mod tests;
