//! An app's icon, downloaded when the Store first shows it and kept.

use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{
    appgallery::AppGallery, digest::Digest, error::Error, http::Client, play::Play, shelf::Shelf,
    source::Source, winget::Winget,
};

pub struct Icon<'a> {
    client: &'a Client,
}

impl<'a> Icon<'a> {
    pub fn new(client: &'a Client) -> Self {
        Self { client }
    }

    /// The program's folder in the person's cache.
    pub fn cache() -> PathBuf {
        std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
            .unwrap_or_else(std::env::temp_dir)
            .join("losos-catalogues")
    }

    pub fn file(&self, source: Source, id: &str) -> Result<PathBuf, Error> {
        let folder = Self::cache().join("icons").join(source.key());
        let path = folder.join(id);
        if path.exists() {
            return Ok(path);
        }
        let none = || Error::Unknown(format!("An icon of {id}"), source.title());
        let (url, sha256) = self.address(source, id)?.ok_or_else(none)?;
        let bytes = self.client.get(&url, 8)?;
        if Digest::hex(&sha256).is_some_and(|sha256| sha256 != Digest::of(&bytes)) {
            return Err(Error::Checksum);
        }
        Self::keep(&folder, id, &bytes)
    }

    /// Writes the picture, whole or not at all.
    pub fn keep(folder: &Path, name: &str, bytes: &[u8]) -> Result<PathBuf, Error> {
        fs::create_dir_all(folder).map_err(|e| Error::File(folder.to_owned(), e))?;
        let path = folder.join(name);
        let new = folder.join(format!(".{name}.{}", std::process::id()));
        fs::write(&new, bytes)
            .and_then(|()| fs::rename(&new, &path))
            .map_err(|e| Error::File(path.clone(), e))?;
        Ok(path)
    }

    /// Where it is, and its digest where the source gives one.
    fn address(&self, source: Source, id: &str) -> Result<Option<(String, String)>, Error> {
        match source {
            Source::Play => {
                let url = Play::new(self.client).icon(id)?;
                // The size the Store draws the largest one at, twice over.
                Ok(url.map(|url| (format!("{url}=w256"), String::new())))
            }
            Source::AppGallery => {
                let icon = AppGallery::open(self.client)?.icon(id)?;
                Ok(icon.map(|url| (url, String::new())))
            }
            Source::Winget => {
                let lead = Shelf::of(source).lead(id)?;
                Winget::new(self.client).icon(id, &lead)
            }
            Source::FDroid | Source::Izzy => {
                let lead = Shelf::of(source).lead(id)?;
                Ok((!lead.icon.is_empty()).then_some((lead.icon, lead.icon_sha256)))
            }
            _ => Ok(None),
        }
    }
}
