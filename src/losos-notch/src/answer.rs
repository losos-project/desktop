//! What SearXNG answers.

use std::collections::HashSet;

use serde::Deserialize;

use crate::{error::Error, laptop::Laptop};

#[derive(Debug, Deserialize)]
pub struct Answer {
    results: Vec<Hit>,
    /// The engines that did not answer, each with why.
    #[serde(default)]
    unresponsive_engines: Vec<(String, String)>,
}

/// A picture that an engine found.
#[derive(Debug, Deserialize)]
struct Hit {
    #[serde(default)]
    title: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    url: String,
    /// The engine's own small copy. Fetching it tells no other website.
    #[serde(default)]
    thumbnail_src: Option<String>,
}

impl Answer {
    /// Reads the whole reply, its HTTP head included.
    pub fn from_reply(reply: &[u8]) -> Result<Self, Error> {
        let end = reply.windows(4).position(|four| four == b"\r\n\r\n");
        let (head, body) = reply.split_at(end.unwrap_or(reply.len()));
        let status =
            String::from_utf8_lossy(head.split(|byte| *byte == b'\r').next().unwrap_or(head));
        if !status.contains(" 200 ") {
            return Err(Error::NoAnswer(status.into_owned()));
        }
        let answer: Self =
            serde_json::from_slice(body).map_err(|error| Error::NoAnswer(error.to_string()))?;
        if answer.results.is_empty() {
            let why = answer.unresponsive_engines.iter();
            let why: Vec<_> = why
                .map(|(engine, why)| format!("{engine}: {why}"))
                .collect();
            return Err(Error::NothingFound(why.join(", ")));
        }
        Ok(answer)
    }

    /// The addresses of the small copies of pictures said to be of this
    /// laptop: a search finds other models too.
    pub fn of(self, laptop: &Laptop) -> Vec<String> {
        let named = |hit: &Hit| {
            let about = [
                &hit.title,
                hit.content.as_deref().unwrap_or_default(),
                &hit.url,
            ];
            let about: HashSet<_> = about.into_iter().flat_map(Laptop::split).collect();
            laptop.words().all(|word| about.contains(&word))
        };
        let hits = self.results.into_iter().filter(named);
        hits.filter_map(|hit| hit.thumbnail_src).collect()
    }
}
