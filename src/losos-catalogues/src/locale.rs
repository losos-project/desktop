//! Where the person is and what they read, as a store asks for it.

use std::path::Path;

/// The person's language and country, which the stores' texts, prices and
/// choice of apps follow.
pub struct Locale {
    language: String,
    country: String,
}

impl Locale {
    pub fn of_session() -> Self {
        let name = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .filter_map(|name| std::env::var(name).ok())
            .find(|value| !value.is_empty())
            .unwrap_or_default();
        let mut locale = Self::named(&name);
        // Many people use English far from the US, and stores offer each
        // country its own apps. The time zone knows better where this is.
        let zones = Path::new("/etc/zoneinfo/zone.tab");
        if let Some(country) = Self::country_of(Path::new("/etc/localtime"), zones) {
            locale.country = country;
        }
        locale
    }

    /// The country of the time zone that `clock` is a link to.
    pub fn country_of(clock: &Path, zones: &Path) -> Option<String> {
        let clock = std::fs::read_link(clock).ok()?;
        let zone = clock.to_str()?.split_once("zoneinfo/")?.1.to_owned();
        let zones = std::fs::read_to_string(zones).ok()?;
        let line = zones.lines().find(|line| {
            let mut fields = line.split('\t');
            !line.starts_with('#') && fields.nth(2) == Some(zone.as_str())
        })?;
        line.split('\t').next().map(str::to_owned)
    }

    pub fn named(name: &str) -> Self {
        let name = name.split(['.', '@']).next().unwrap_or_default();
        let safe = |part: &str| part.chars().all(|c| c.is_ascii_alphanumeric());
        match name.split_once(['_', '-']) {
            Some((language, country)) if safe(language) && safe(country) => Self {
                language: language.to_owned(),
                country: country.to_owned(),
            },
            _ => Self {
                language: "en".to_owned(),
                country: "US".to_owned(),
            },
        }
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn country(&self) -> &str {
        &self.country
    }

    /// As the web writes it: `sk-SK`.
    pub fn tag(&self) -> String {
        format!("{}-{}", self.language, self.country)
    }

    /// As Unix and Android write it: `sk_SK`.
    pub fn name(&self) -> String {
        format!("{}_{}", self.language, self.country)
    }
}
