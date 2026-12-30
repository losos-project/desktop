//! Homebrew's casks: the apps for macOS, in one JSON file.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

use crate::{
    app::App,
    error::Error,
    http::{Changed, Client},
    lead::Lead,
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
        Ok(casks.into_iter().filter_map(Cask::listed).collect())
    }
}

impl Cask {
    /// Whether the guest can open what it downloads. Fonts, plug-ins and
    /// tools for a terminal are casks too.
    fn is_app(&self) -> bool {
        let opens = |artifact: &BTreeMap<String, Value>| {
            ["app", "pkg", "suite", "installer"]
                .iter()
                .any(|kind| artifact.contains_key(*kind))
        };
        let runs = self
            .supported_platforms
            .as_ref()
            .is_none_or(|names| names.iter().any(|name| name == Homebrew::GUEST));
        !self.disabled
            && runs
            && !self.token.starts_with("font-")
            && self.artifacts.iter().any(opens)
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
        // `dotnet-sdk@8` is called .NET SDK, and so is every other one.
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
