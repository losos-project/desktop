// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! Where a free app's files are.

use crate::{digest::Digest, error::Error, http::Client, lead::Part};

use super::{
    session::Session,
    wire::{Fields, Message},
};

pub struct Delivery<'a> {
    client: &'a Client,
    session: &'a Session<'a>,
}

impl<'a> Delivery<'a> {
    pub fn new(client: &'a Client, session: &'a Session<'a>) -> Self {
        Self { client, session }
    }

    pub fn parts(&self, id: &str) -> Result<Vec<Part>, Error> {
        let version = self.version(id)?;
        let url = format!("https://play.googleapis.com/fdfe/delivery?doc={id}&vc={version}&ot=1");
        let answer = match self.client.get_with(&url, &self.session.headers(), 8) {
            // What it says to a phone without an account about a paid app.
            Err(Error::Refused(_, 403) | Error::RefusedTor(_, 403)) => {
                return Err(Error::SignedInOnly);
            }
            answer => answer?,
        };
        Self::read(&answer)
    }

    /// The version Google Play offers this phone.
    fn version(&self, id: &str) -> Result<u64, Error> {
        let name = Message::default().bytes(1, id);
        let info = Message::default().message(1, &name);
        let item = Message::default().message(1, &info);
        let request = Message::default().message(2, &item).done();
        let mut headers = self.session.headers();
        headers.push(("Content-Type", "application/x-protobuf".to_owned()));
        // Field 2 of an app's own fields, and nothing else: its version.
        // Base64 of a message with the bytes `04` in field 4.
        headers.push(("x-dfe-item-field-mask", "IgEE".to_owned()));
        let url = "https://play.googleapis.com/fdfe/getItems";
        let answer = self.client.post(url, &headers, &request, 8)?;
        Fields(&answer)
            .at(&[11, 2, 3, 2])
            .and_then(|version| version.number(1))
            .ok_or(Error::NotForGuest)
    }

    pub fn read(answer: &[u8]) -> Result<Vec<Part>, Error> {
        let wrong = || Error::Unexpected("Google Play", "an app without files".into());
        let delivery = Fields(answer).at(&[1, 21]).ok_or_else(wrong)?;
        match delivery.number(1) {
            Some(1) => {}
            // Not in this country, or not for this phone; Google says no more.
            Some(2 | 9) => return Err(Error::NotForGuest),
            Some(3) => return Err(Error::SignedInOnly),
            Some(status) => {
                return Err(Error::Unexpected("Google Play", format!("status {status}")));
            }
            None => return Err(wrong()),
        }
        let app = delivery.at(&[2]).ok_or_else(wrong)?;
        // Files beside the APKs, for old large games, and code an app
        // brings along encrypted. Neither can be installed from here.
        if app.all(4).next().is_some() || app.all(12).next().is_some() {
            return Err(Error::SignedInOnly);
        }
        let base = Self::part(app, 3, 19, 1);
        let splits = app.all(15).map(|split| Self::part(split, 5, 9, 2));
        std::iter::once(base)
            .chain(splits)
            .collect::<Option<Vec<_>>>()
            .ok_or_else(wrong)
    }

    fn part(file: Fields<'_>, url: u32, sha256: u32, size: u32) -> Option<Part> {
        Some(Part {
            url: file.text(url).filter(|url| !url.is_empty())?.to_owned(),
            sha256: Some(Digest::base64_url(file.text(sha256)?)?),
            size: file.number(size),
            signer: None,
        })
    }
}
