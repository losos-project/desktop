//! Apple's App Stores, through the search Apple offers for them, the iTunes
//! Search API. An app opens in the guest's own App Store, where the person
//! signs in, buys and downloads. Nothing of that passes through LosOS.

use serde::Deserialize;

use crate::{app::App, error::Error, http::Client, source::Source, words::Words};

pub struct AppleStore<'a> {
    client: &'a Client,
    source: Source,
}

#[derive(Deserialize)]
struct Answer {
    results: Vec<Found>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Found {
    track_id: u64,
    track_name: String,
    description: String,
    seller_name: String,
    version: String,
    price: f64,
    formatted_price: String,
    primary_genre_name: String,
    supported_devices: Vec<String>,
}

impl<'a> AppleStore<'a> {
    pub fn new(client: &'a Client, source: Source) -> Self {
        Self { client, source }
    }

    pub fn search(&self, words: &str) -> Result<Vec<App>, Error> {
        let term = Words(words).encoded();
        let entity = match self.source {
            Source::MacStore => "macSoftware",
            Source::IpadStore => "iPadSoftware",
            Source::TvStore => "tvSoftware",
            // Apple has no search for watch apps, which come with an
            // iPhone's and are picked out of its answer.
            _ => "software",
        };
        self.ask(&format!(
            "search?media=software&entity={entity}&limit=50&term={term}&country={}",
            Self::country()
        ))
    }

    pub fn about(&self, id: &str) -> Result<App, Error> {
        let mut apps = self.ask(&format!("lookup?id={id}&country={}", Self::country()))?;
        apps.pop()
            .ok_or_else(|| Error::Unknown(id.to_owned(), self.source.title()))
    }

    fn ask(&self, question: &str) -> Result<Vec<App>, Error> {
        let url = format!("https://itunes.apple.com/{question}");
        Self::read(self.source, &self.client.get(&url, 16)?)
    }

    pub fn read(source: Source, json: &[u8]) -> Result<Vec<App>, Error> {
        let answer: Answer = serde_json::from_slice(json)
            .map_err(|e| Error::Unexpected(source.title(), e.to_string()))?;
        Ok(answer
            .results
            .into_iter()
            .filter(|found| found.track_id != 0 && found.runs_on(source))
            .map(|found| found.app(source))
            .collect())
    }

    fn country() -> String {
        crate::locale::Locale::of_session().country.to_lowercase()
    }
}

impl Found {
    fn runs_on(&self, source: Source) -> bool {
        source != Source::WatchStore
            || self
                .supported_devices
                .iter()
                .any(|name| name.starts_with("Watch"))
    }

    fn app(self, source: Source) -> App {
        App {
            id: self.track_id.to_string(),
            name: self.track_name,
            summary: Words(&self.description).line(),
            description: Words(&self.description).plain(),
            developer: self.seller_name,
            version: self.version,
            price: if self.price > 0.0 {
                self.formatted_price
            } else {
                String::new()
            },
            categories: if self.primary_genre_name == "Games" {
                vec!["Game".to_owned()]
            } else {
                Vec::new()
            },
            keywords: vec![self.primary_genre_name],
            // Apple lets its icons be shown only beside its own badge.
            icon: false,
            checked: true,
            problem: Self::problem(source).to_owned(),
            ..App::default()
        }
    }

    /// Said before anyone pays for something that will not start.
    fn problem(source: Source) -> &'static str {
        match source {
            Source::MacStore => "",
            _ => "Apple encrypts this app for its own devices, so it does not start here.",
        }
    }
}
