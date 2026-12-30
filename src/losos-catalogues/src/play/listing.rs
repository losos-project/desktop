// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! An app's page on Google Play.

use crate::{app::App, words::Words};

use super::dig::Dig;

pub struct Listing {
    pub app: App,
    /// Where its icon is.
    pub icon: String,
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
        let category = page.text(&[79, 0, 0, 2]);
        let app = App {
            id: id.to_owned(),
            name: name.to_owned(),
            summary: Words(page.text(&[73, 0, 1])).line(),
            description: Words(page.text(&[72, 0, 1])).plain(),
            developer: page.text(&[68, 0]).to_owned(),
            homepage: page.text(&[69, 0, 5, 2]).to_owned(),
            version: page.text(&[140, 0, 0, 0]).to_owned(),
            price: price.to_owned(),
            categories: if category.starts_with("GAME") {
                vec!["Game".to_owned()]
            } else {
                Vec::new()
            },
            keywords: [page.text(&[79, 0, 0, 0])]
                .into_iter()
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect(),
            screenshots: page
                .list(&[78, 0])
                .map(|shot| shot.text(&[3, 2]).to_owned())
                .filter(|url| !url.is_empty())
                .take(6)
                .collect(),
            icon: !icon.is_empty(),
            checked: true,
            ..App::default()
        };
        Some(Self { app, icon })
    }
}
