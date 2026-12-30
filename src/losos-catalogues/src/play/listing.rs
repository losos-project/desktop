// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! An app's page on Google Play.

use crate::{
    app::{App, Detail},
    words::Words,
};

use super::dig::Dig;

pub struct Listing {
    app: App,
    icon: String,
}

impl Listing {
    pub fn read(id: &str, answer: Dig<'_>) -> Option<Self> {
        let page = answer.at(&[1, 2]);
        let name = page.text(&[0, 0]);
        if name.is_empty() {
            return None;
        }
        let icon = page.text(&[95, 0, 3, 2]).to_owned();
        let offer = page.at(&[57, 0, 0, 0, 0, 1, 0]);
        let price = if offer.number(&[0]).unwrap_or_default() == 0.0 {
            ""
        } else {
            offer.text(&[2])
        };
        let app = App::new(id, name).with([
            Detail::Summary(Words::of(page.text(&[73, 0, 1])).line()),
            Detail::Description(Words::of(page.text(&[72, 0, 1])).plain()),
            Detail::Developer(page.text(&[68, 0]).to_owned()),
            Detail::Homepage(page.text(&[69, 0, 5, 2]).to_owned()),
            Detail::Version(page.text(&[140, 0, 0, 0]).to_owned()),
            Detail::Price(price.to_owned()),
            Detail::Game(page.text(&[79, 0, 0, 2]).starts_with("GAME")),
            Detail::Keywords(
                [page.text(&[79, 0, 0, 0])]
                    .into_iter()
                    .filter(|word| !word.is_empty())
                    .map(str::to_owned)
                    .collect(),
            ),
            Detail::Screenshots(
                page.list(&[78, 0])
                    .map(|shot| shot.text(&[3, 2]).to_owned())
                    .filter(|url| !url.is_empty())
                    .collect(),
            ),
            Detail::Icon(!icon.is_empty()),
            Detail::Checked(true),
        ]);
        Some(Self { app, icon })
    }

    pub fn into_app(self) -> App {
        self.app
    }

    /// Where its icon is, if it has one.
    pub fn into_icon(self) -> Option<String> {
        Some(self.icon).filter(|url| !url.is_empty())
    }
}
