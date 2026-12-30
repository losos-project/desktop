//! winget's community repository. Its whole index is one signed package that
//! Microsoft serves, a database of every app's name, tags and newest version.
//! What an installer is and where is in a manifest per app, reached through
//! digests that start in that index.

pub mod database;
pub mod manifest;
pub mod versions;
pub mod window;

use crate::{
    app::App,
    digest::Digest,
    error::Error,
    http::{Changed, Client},
    lead::{Lead, Part},
    shelf::{Listing, Shelf},
};

use database::Database;
use manifest::Manifest;
use versions::Versions;

pub struct Winget<'a> {
    client: &'a Client,
}

impl<'a> Winget<'a> {
    pub fn new(client: &'a Client) -> Self {
        Self { client }
    }

    fn address() -> &'static str {
        "https://cdn.winget.microsoft.com/cache"
    }

    pub fn fetch(&self, last: &Shelf) -> Result<Option<(Listing, String)>, Error> {
        let url = format!("{}/source2.msix", Self::address());
        match self.client.changed(&url, &last.stamp(), 64)? {
            Changed::No => Ok(None),
            Changed::Yes { body, etag } => {
                Ok(Some((Database::listing(&body)?, etag.unwrap_or_default())))
            }
        }
    }

    /// Details the index does not have: the summary, the description and
    /// the licence.
    pub fn about(&self, id: &str, lead: &Lead) -> Result<App, Error> {
        Ok(self.manifest(id, lead)?.app(id))
    }

    pub fn part(&self, id: &str, lead: &Lead) -> Result<Part, Error> {
        self.manifest(id, lead)?.part(id)
    }

    /// The icon's address, for the few apps with one.
    pub fn icon(&self, id: &str, lead: &Lead) -> Result<Option<(String, String)>, Error> {
        Ok(self.manifest(id, lead)?.icon())
    }

    /// Each step's digest is in the one before.
    fn manifest(&self, id: &str, lead: &Lead) -> Result<Manifest, Error> {
        let short = lead.sha256().get(..8).unwrap_or_default();
        let url = format!(
            "{}/packages/{id}/{short}/versionData.mszyml",
            Self::address()
        );
        let packed = self.client.get(&url, 8)?;
        Self::check(&packed, lead.sha256())?;
        let newest = Versions::newest(&packed)?;
        let url = format!("{}/{}", Self::address(), newest.path());
        let manifest = self.client.get(&url, 8)?;
        Self::check(&manifest, newest.sha256())?;
        Manifest::read(&manifest)
    }

    fn check(bytes: &[u8], sha256: &str) -> Result<(), Error> {
        if Digest::hex(sha256) == Some(Digest::of(bytes)) {
            Ok(())
        } else {
            Err(Error::Checksum)
        }
    }
}
