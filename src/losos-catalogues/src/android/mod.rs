//! F-Droid's and IzzyOnDroid's repositories, which have one format: a
//! signed `entry.jar` with the digest of the index, and the index itself.

pub mod choose;
pub mod entry;
pub mod index;

use crate::{
    digest::Digest,
    error::Error,
    http::Client,
    shelf::{Listing, Shelf},
    source::Source,
};

use entry::Entry;
use index::Index;

pub struct Repository<'a> {
    client: &'a Client,
    source: Source,
}

impl<'a> Repository<'a> {
    pub fn new(client: &'a Client, source: Source) -> Self {
        Self { client, source }
    }

    fn address(&self) -> &'static str {
        match self.source {
            Source::Izzy => "https://apt.izzysoft.de/fdroid/repo",
            _ => "https://f-droid.org/repo",
        }
    }

    /// The certificate its index must be signed with, as each project
    /// publishes it on its own site.
    fn fingerprint(&self) -> &'static str {
        match self.source {
            Source::Izzy => "3bf0d6abfeae2f401707b6d966be743bf0eee49c2561b9ba39073711f628937a",
            _ => "43238d512c1e5eb2d6569f4a3afbf5523418b82e0a3ed1552770abb9a9c9ccab",
        }
    }

    /// The whole list, or nothing when the shelf has this one already.
    pub fn fetch(&self, last: &Shelf) -> Result<Option<(Listing, String)>, Error> {
        let jar = self
            .client
            .get(&format!("{}/entry.jar", self.address()), 4)?;
        let entry = Entry::verified(&jar, self.fingerprint(), self.source.title())?;
        let digest = entry.index_digest(self.source.title())?;
        let stamp = digest.to_string();
        if last.stamp() == stamp {
            return Ok(None);
        }
        let url = format!("{}{}", self.address(), entry.index_path());
        let bytes = self.client.get(&url, 256)?;
        if Digest::of(&bytes) != digest {
            return Err(Error::Signature(self.source.title()));
        }
        let index: Index = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Unexpected(self.source.title(), e.to_string()))?;
        Ok(Some((index.listing(self.address()), stamp)))
    }
}
