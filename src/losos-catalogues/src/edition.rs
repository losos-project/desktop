//! Versions of one app that a catalogue lists as apps of their own, such as
//! `Vendor.App.2025`, `Vendor.App.Beta` and `app@8`. The Store shows one.

use std::collections::HashMap;

/// Which of an app's versions this is. A greater one is shown instead.
#[derive(Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Edition {
    /// Not a beta or a nightly build.
    released: bool,
    /// Its number. The one without a number is the one kept up to date.
    number: Vec<u64>,
    /// Without a processor, a format or a language in its name.
    plain: bool,
}

impl Edition {
    /// The app that a winget identifier names, and which version.
    pub fn winget(id: &str) -> (String, Self) {
        let mut family = Vec::new();
        let mut said = Vec::new();
        for (place, part) in id.split('.').enumerate() {
            // The first two are the maker and the app.
            if place > 1 && Self::is_known(part) {
                said.push(part);
            } else {
                family.push(part);
            }
        }
        (family.join(".").to_lowercase(), Self::of(&said))
    }

    /// The same for one of Homebrew's names.
    pub fn homebrew(token: &str) -> (String, Self) {
        let (family, said) = token.split_once('@').unwrap_or((token, ""));
        let said: Vec<&str> = said.split(['.', '-']).filter(|s| !s.is_empty()).collect();
        (family.to_owned(), Self::of(&said))
    }

    /// One of each app, in the order the apps came in.
    pub fn newest<T>(all: Vec<((String, Self), T)>) -> Vec<T> {
        let mut places: HashMap<String, usize> = HashMap::new();
        let mut kept: Vec<(Self, T)> = Vec::new();
        for ((family, edition), app) in all {
            if let Some(&place) = places.get(&family) {
                if edition > kept[place].0 {
                    kept[place] = (edition, app);
                }
            } else {
                places.insert(family, kept.len());
                kept.push((edition, app));
            }
        }
        kept.into_iter().map(|(_, app)| app).collect()
    }

    fn of(said: &[&str]) -> Self {
        let number: Vec<u64> = said.iter().flat_map(|part| Self::numbers(part)).collect();
        Self {
            released: said
                .iter()
                .all(|part| Self::is_number(part) || Self::is_format(part)),
            number: if number.is_empty() {
                vec![u64::MAX]
            } else {
                number
            },
            plain: !said.iter().any(|part| Self::is_format(part)),
        }
    }

    fn is_known(part: &str) -> bool {
        Self::is_number(part) || Self::is_format(part) || Self::is_early(part)
    }

    /// `2025`, `3_1`, `v14`.
    fn is_number(part: &str) -> bool {
        let digits = part.strip_prefix(['v', 'V']).unwrap_or(part);
        digits.starts_with(|c: char| c.is_ascii_digit())
            && digits.chars().all(|c| c.is_ascii_digit() || c == '_')
    }

    fn numbers(part: &str) -> Vec<u64> {
        if !Self::is_number(part) {
            return Vec::new();
        }
        part.split(|c: char| !c.is_ascii_digit())
            .filter_map(|digits| digits.parse().ok())
            .collect()
    }

    fn is_format(part: &str) -> bool {
        matches!(
            part.to_ascii_lowercase().as_str(),
            "x64"
                | "x86"
                | "arm64"
                | "32-bit"
                | "64-bit"
                | "avx"
                | "avx2"
                | "avx512"
                | "sse4"
                | "cpu"
                | "gpu"
                | "portable"
                | "msix"
                | "msi"
                | "appx"
                | "exe"
                | "stable"
                | "release"
        ) || Self::is_language(part)
    }

    /// `pt-br`, `ca-valencia`.
    fn is_language(part: &str) -> bool {
        part.split_once('-').is_some_and(|(language, place)| {
            let small = language.chars().all(|c| c.is_ascii_lowercase());
            let letters = place.chars().all(|c| c.is_ascii_alphabetic());
            language.len() == 2 && small && place.len() > 1 && letters
        })
    }

    fn is_early(part: &str) -> bool {
        matches!(
            part.to_ascii_lowercase().as_str(),
            "beta"
                | "preview"
                | "nightly"
                | "canary"
                | "dev"
                | "development"
                | "alpha"
                | "insider"
                | "insiders"
                | "eap"
                | "prerelease"
                | "pre-release"
                | "candidate"
                | "ptb"
                | "rc"
                | "unstable"
                | "esr"
                | "lts"
                | "ltsr"
        )
    }
}
