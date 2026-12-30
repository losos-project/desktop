// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! Searching Google Play and reading its pages.

use crate::{app::App, error::Error, http::Client, locale::Locale};

use super::{
    dig::Dig,
    listing::Listing,
    rpc::{Question, Rpc},
};

pub struct Web<'a> {
    client: &'a Client,
    locale: Locale,
}

impl<'a> Web<'a> {
    /// Aurora asks for at most this many apps at once.
    const TOGETHER: usize = 20;

    pub fn new(client: &'a Client) -> Self {
        Self {
            client,
            locale: Locale::of_session(),
        }
    }

    fn rpc(&self) -> Rpc<'_> {
        Rpc {
            client: self.client,
            locale: &self.locale,
        }
    }

    /// A search answers with names of packages alone, so the apps are asked
    /// for after it.
    pub fn search(&self, words: &str) -> Result<Vec<App>, Error> {
        let answers = self.rpc().ask(&[Question::search(words)])?;
        let mut ids = Self::found(Dig(answers.get(words)));
        // Two requests' worth, which is more than anyone scrolls through.
        ids.truncate(2 * Self::TOGETHER);
        let listings = self.about(&ids)?;
        Ok(listings.into_iter().map(|listing| listing.app).collect())
    }

    /// The packages in a search's answer, in Google Play's order.
    pub fn found(answer: Dig<'_>) -> Vec<String> {
        let sections = answer.at(&[0]);
        // An app that fits the words exactly comes in a section of its own
        // first.
        let sections = if sections.text(&[0, 1]) == "Apps" {
            sections
        } else {
            sections.at(&[1, 0])
        };
        sections
            .list(&[0, 0])
            .map(|entry| entry.text(&[12, 0]).to_owned())
            .filter(|id| !id.is_empty())
            .collect()
    }

    /// The pages of these apps, without those Google Play has none for here.
    pub fn about(&self, ids: &[String]) -> Result<Vec<Listing>, Error> {
        let mut listings = Vec::new();
        for some in ids.chunks(Self::TOGETHER) {
            let questions: Vec<_> = some.iter().map(|id| Question::app(id)).collect();
            let answers = self.rpc().ask(&questions)?;
            listings.extend(
                some.iter()
                    .filter_map(|id| Listing::read(id, Dig(answers.get(id)))),
            );
        }
        Ok(listings)
    }
}
