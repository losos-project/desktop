// SPDX-FileCopyrightText: 2026 Aurora OSS
// SPDX-FileCopyrightText: 2026 Matus Mastena
// SPDX-License-Identifier: GPL-3.0-or-later
//
// Ported from Aurora OSS's gplayapi 4.0.1, which Aurora Store is built on
// (https://gitlab.com/AuroraOSS/gplayapi).

//! Google Play, asked the way Aurora Store asks it and without an account:
//! `web` searches and describes apps as play.google.com's own pages do, and
//! `delivery` finds a free app's files for the virtual phone here, which is
//! described as what it is. Paid apps stay with Google Play in the guest.

pub mod delivery;
pub mod device;
pub mod dig;
pub mod listing;
pub mod rpc;
pub mod session;
pub mod web;
pub mod wire;

pub use device::Device;

use crate::{app::App, error::Error, http::Client, lead::Part};

use delivery::Delivery;
use session::Session;
use web::Web;

pub struct Play<'a> {
    client: &'a Client,
}

impl<'a> Play<'a> {
    pub fn new(client: &'a Client) -> Self {
        Self { client }
    }

    pub fn search(&self, words: &str) -> Result<Vec<App>, Error> {
        Web::new(self.client).search(words)
    }

    pub fn about(&self, id: &str) -> Result<App, Error> {
        let mut apps = Web::new(self.client).about(&[id.to_owned()])?;
        apps.pop()
            .map(|listing| listing.app)
            .ok_or_else(|| Error::Unknown(id.to_owned(), "Google Play"))
    }

    pub fn icon(&self, id: &str) -> Result<Option<String>, Error> {
        let mut apps = Web::new(self.client).about(&[id.to_owned()])?;
        Ok(apps
            .pop()
            .map(|listing| listing.icon)
            .filter(|url| !url.is_empty()))
    }

    /// The APK files of a free app: its own, and the parts for this phone's
    /// processor, screen and language.
    pub fn parts(&self, id: &str, device: &Device) -> Result<Vec<Part>, Error> {
        let session = Session::open(self.client, device)?;
        Delivery::new(self.client, &session).parts(id)
    }
}
