//! The index, `index-v2.json`: every app with its texts and versions.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{app::App, lead::Lead, part::Part, shelf::Listing, source::Source, words::Words};

use super::choose::Version;

#[derive(Deserialize)]
pub struct Index {
    packages: BTreeMap<String, Package>,
}

/// Text or a file by language, `en-US` first in almost every app.
type Localized<T> = BTreeMap<String, T>;

#[derive(Deserialize)]
struct Package {
    metadata: Metadata,
    versions: BTreeMap<String, Version>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Metadata {
    name: Localized<String>,
    summary: Localized<String>,
    description: Localized<String>,
    icon: Localized<Image>,
    screenshots: Screenshots,
    author_name: String,
    license: String,
    web_site: String,
    source_code: String,
    categories: Vec<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Screenshots {
    phone: Localized<Vec<Image>>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Image {
    name: String,
    sha256: String,
}

impl Index {
    /// The apps that have a version for the guest.
    pub fn listing(self, address: &str) -> Listing {
        self.packages
            .into_iter()
            .filter_map(|(id, package)| package.listed(id, address))
            .collect()
    }
}

impl Package {
    fn listed(self, id: String, address: &str) -> Option<(App, Lead)> {
        if !Source::FDroid.names(&id) {
            return None;
        }
        let version = Version::best(self.versions.into_values())?;
        let Metadata {
            name,
            summary,
            description,
            icon,
            screenshots,
            author_name,
            license,
            web_site,
            source_code,
            categories,
        } = self.metadata;
        let name = Self::local(name).unwrap_or_else(|| id.clone());
        let summary = Words(&Self::local(summary).unwrap_or_default()).line();
        if Self::is_part(&id, &name, &summary) {
            return None;
        }
        let icon = Self::local(icon).unwrap_or_default();
        let lead = Lead {
            signer: version.signer(),
            version: version.manifest.version_name.clone(),
            url: format!("{address}{}", version.file.name),
            sha256: version.file.sha256,
            icon: if icon.name.is_empty() {
                String::new()
            } else {
                format!("{address}{}", icon.name)
            },
            icon_sha256: icon.sha256,
        };
        let shots = Self::local(screenshots.phone).unwrap_or_default();
        let app = App {
            name,
            summary,
            description: Words(&Self::local(description).unwrap_or_default()).plain(),
            developer: author_name,
            license,
            homepage: if web_site.is_empty() {
                source_code
            } else {
                web_site
            },
            version: version.manifest.version_name,
            // The Store has categories of its own and places apps by words.
            categories: Self::game(&categories),
            keywords: categories,
            screenshots: shots
                .iter()
                .take(6)
                .map(|shot| format!("{address}{}", shot.name))
                .collect(),
            icon: !lead.icon.is_empty(),
            checked: true,
            id,
            ..App::default()
        };
        Some((app, lead))
    }

    /// Whether it only adds to another app. The index does not say if an app
    /// has an icon to open it by, but its texts and its ID say what it is.
    fn is_part(id: &str, name: &str, summary: &str) -> bool {
        let is_kind = |part: &str| {
            matches!(
                part,
                "plugin" | "languagepack" | "theme" | "module" | "iconpack"
            )
        };
        id.split('.').skip(1).any(is_kind)
            || Part::of(name).is_addition()
            || Part::of(summary).is_addition()
    }

    fn game(categories: &[String]) -> Vec<String> {
        let is_game = categories.iter().any(|name| name.contains("Game"));
        if is_game {
            vec!["Game".into()]
        } else {
            Vec::new()
        }
    }

    /// English, which most apps have and the Store's lists are read in, or
    /// whichever there is.
    fn local<T>(mut texts: Localized<T>) -> Option<T> {
        ["en-US", "en", "en-GB"]
            .into_iter()
            .find_map(|language| texts.remove(language))
            .or_else(|| texts.into_values().next())
    }
}
