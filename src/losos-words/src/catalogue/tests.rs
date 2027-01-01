use std::collections::BTreeSet;

use super::{_rust_i18n_available_locales, _rust_i18n_backend};

/// The `%{name}`s in a text.
struct Names<'a>(BTreeSet<&'a str>);

impl<'a> Names<'a> {
    fn of(text: &'a str) -> Self {
        let after = text.split("%{").skip(1);
        Self(
            after
                .filter_map(|rest| Some(rest.split_once('}')?.0))
                .collect(),
        )
    }
}

#[test]
fn every_translation_has_the_values_of_the_english_text() {
    let catalogue = _rust_i18n_backend();
    for language in _rust_i18n_available_locales() {
        let texts = catalogue.messages_for_locale(&language).unwrap_or_default();
        for (english, text) in texts {
            assert_eq!(
                Names::of(&english).0,
                Names::of(&text).0,
                "{language}: {english:?}"
            );
        }
    }
}
