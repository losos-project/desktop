//! Which translation a locale reads.

/// A language with its own translation, by its tag: `de`, `pt-BR`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Language(String);

impl Language {
    /// The language of a locale such as `de_AT`, or `None` for English, which
    /// the text in the code is.
    #[must_use]
    pub fn of(locale: &str) -> Option<Self> {
        let locale = locale.split(['.', '@', '/']).next()?;
        let (language, country) = locale.split_once('_').unwrap_or((locale, ""));
        match language {
            "" | "C" | "POSIX" | "en" => None,
            // Chinese is written in two ways, and Portuguese differs in the
            // words that programs need most.
            "zh" | "pt" if !country.is_empty() => Some(Self(format!("{language}-{country}"))),
            _ => Some(Self(language.to_owned())),
        }
    }

    /// The languages of `locales`, each once and in their order.
    pub fn all<'a>(locales: impl IntoIterator<Item = &'a str>) -> Vec<Self> {
        let mut all = Vec::new();
        for language in locales.into_iter().filter_map(Self::of) {
            if !all.contains(&language) {
                all.push(language);
            }
        }
        all
    }

    /// The one with this tag.
    #[must_use]
    pub fn tagged(tag: &str) -> Self {
        Self(tag.to_owned())
    }

    /// Its tag, which its files are called by.
    #[must_use]
    pub fn tag(&self) -> &str {
        &self.0
    }
}
