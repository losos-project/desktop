//! The name of a language, as the files in `locales/` are called.

use std::env;

/// A language tag such as `de-AT` or `zh-TW`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tag(String);

impl Tag {
    /// The tag of a locale, such as `de_AT.UTF-8` or `C`, which is English.
    #[must_use]
    pub fn of(locale: &str) -> Self {
        let name = locale.split(['.', '@']).next().unwrap_or_default();
        Self(match name {
            "" | "C" | "POSIX" => "en".to_owned(),
            name => name.replace('_', "-"),
        })
    }

    /// The tag as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The locale messages are in, found as gettext(3) finds it. In a machine
    /// that LosOS opens an app of, `LOSOS_LANG` names the desktop's instead.
    pub(crate) fn environment() -> Option<String> {
        ["LOSOS_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| env::var(name).ok())
            .find(|locale| !locale.is_empty())
    }
}
