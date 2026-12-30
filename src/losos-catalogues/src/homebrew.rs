//! Homebrew's casks: the apps for macOS, in one JSON file.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::App,
    edition::Edition,
    error::Error,
    http::{Changed, Client},
    lead::Lead,
    part::Part,
    shelf::{Listing, Shelf},
    words::Words,
};

#[derive(Deserialize)]
struct Cask {
    token: String,
    name: Vec<String>,
    desc: Option<String>,
    homepage: Option<String>,
    url: Option<String>,
    version: Option<String>,
    sha256: Option<String>,
    #[serde(default)]
    artifacts: Vec<BTreeMap<String, Value>>,
    #[serde(default)]
    disabled: bool,
    #[serde(default)]
    supported_platforms: Option<Vec<String>>,
    #[serde(default)]
    variations: BTreeMap<String, Variation>,
}

/// What differs on one version of macOS.
#[derive(Clone, Default, Deserialize)]
#[serde(default)]
struct Variation {
    url: Option<String>,
    version: Option<String>,
    sha256: Option<String>,
}

pub struct Homebrew<'a> {
    client: &'a Client,
}

impl<'a> Homebrew<'a> {
    /// The guest's macOS on an Intel processor, as Homebrew names it.
    const GUEST: &'static str = "sequoia";

    pub fn new(client: &'a Client) -> Self {
        Self { client }
    }

    pub fn fetch(&self, last: &Shelf) -> Result<Option<(Listing, String)>, Error> {
        let url = "https://formulae.brew.sh/api/cask.json";
        match self.client.changed(url, &last.stamp(), 128)? {
            Changed::No => Ok(None),
            Changed::Yes { body, etag } => {
                Ok(Some((Self::listing(&body)?, etag.unwrap_or_default())))
            }
        }
    }

    pub fn listing(json: &[u8]) -> Result<Listing, Error> {
        let casks: Vec<Cask> = serde_json::from_slice(json)
            .map_err(|e| Error::Unexpected("Homebrew", e.to_string()))?;
        let apps = casks
            .into_iter()
            .filter_map(Cask::listed)
            .map(|(app, lead)| (Edition::homebrew(&app.id), (app, lead)))
            .collect();
        Ok(Edition::newest(apps))
    }
}

impl Cask {
    /// Whether the guest gets an app from it. Fonts, plug-ins and tools for
    /// a terminal are casks too.
    fn is_app(&self) -> bool {
        let runs = self
            .supported_platforms
            .as_ref()
            .is_none_or(|names| names.iter().any(|name| name == Homebrew::GUEST));
        !self.disabled
            && runs
            && (self.has(&["app", "suite"])
                || (self.has(&["pkg", "installer"]) && !self.installs_a_part()))
    }

    fn has(&self, kinds: &[&str]) -> bool {
        let is_one = |artifact: &BTreeMap<String, Value>| {
            kinds.iter().any(|kind| artifact.contains_key(*kind))
        };
        self.artifacts.iter().any(is_one)
    }

    /// Homebrew does not say what an installer of the maker's own puts on
    /// the Mac. Its name and its description do.
    fn installs_a_part(&self) -> bool {
        self.name
            .iter()
            .chain(&self.desc)
            .map(|text| Part::of(text))
            .any(|part| part.is_part() || part.is_for_terminals())
    }

    fn listed(mut self) -> Option<(App, Lead)> {
        if !self.is_app() {
            return None;
        }
        let variation = self.variations.remove(Homebrew::GUEST).unwrap_or_default();
        // `no_check` is a file its maker replaces under the same address.
        let sha256 = variation
            .sha256
            .or(self.sha256)
            .filter(|sha256| sha256 != "no_check")
            .unwrap_or_default();
        let version = variation.version.or(self.version).unwrap_or_default();
        let mut name = self
            .name
            .into_iter()
            .next()
            .unwrap_or_else(|| self.token.clone());
        // `little-snitch@4` is called Little Snitch, and so is the newest.
        if let Some((_, edition)) = self.token.split_once('@') {
            name = format!("{name} ({edition})");
        }
        let app = App {
            name,
            summary: Words(&self.desc.unwrap_or_default()).line(),
            homepage: self.homepage.unwrap_or_default(),
            // What follows a comma is Homebrew's own, for the address.
            version: version.split(',').next().unwrap_or_default().to_owned(),
            checked: !sha256.is_empty(),
            id: self.token,
            ..App::default()
        };
        let lead = Lead {
            url: variation.url.or(self.url)?,
            sha256,
            ..Lead::default()
        };
        lead.url.starts_with("https://").then_some((app, lead))
    }
}
