//! Where a source's list is kept: /var/lib/losos-catalogues/SOURCE, written
//! by the daily fetch and readable by everyone.

use std::{
    collections::BTreeMap,
    fs,
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

use flate2::{Compression, write::GzEncoder};

use crate::{app::App, error::Error, lead::Lead, source::Source};

pub struct Shelf {
    source: Source,
    folder: PathBuf,
}

/// A list and how to download what is in it.
pub type Listing = Vec<(App, Lead)>;

impl Shelf {
    pub fn of(source: Source) -> Self {
        // systemd names the folder it made for the daily fetch.
        let root = std::env::var_os("STATE_DIRECTORY")
            .map_or_else(|| PathBuf::from("/var/lib/losos-catalogues"), PathBuf::from);
        Self::in_folder(&root, source)
    }

    pub fn in_folder(root: &Path, source: Source) -> Self {
        Self {
            source,
            folder: root.join(source.key()),
        }
    }

    /// What the last list was, as its server names it: an `ETag` or a digest.
    pub fn stamp(&self) -> String {
        fs::read_to_string(self.folder.join("stamp")).unwrap_or_default()
    }

    /// Replaces the list. The stamp goes last, so a list that was cut off
    /// is downloaded again.
    pub fn put(&self, listing: &Listing, stamp: &str) -> Result<(), Error> {
        fs::create_dir_all(&self.folder).map_err(|e| Error::File(self.folder.clone(), e))?;
        let _ = fs::remove_file(self.folder.join("stamp"));
        let apps: Vec<App> = listing.iter().map(|(app, _)| app.clone()).collect();
        let mut packed = GzEncoder::new(Vec::new(), Compression::default());
        let xml = App::catalogue(self.source, &apps);
        let bytes = packed
            .write_all(xml.as_bytes())
            .and_then(|()| packed.finish())
            .map_err(|e| Error::File(self.folder.clone(), e))?;
        let leads: BTreeMap<&str, &Lead> = listing
            .iter()
            .map(|(app, lead)| (app.id.as_str(), lead))
            .collect();
        let leads = serde_json::to_vec(&leads)
            .map_err(|e| Error::Unexpected(self.source.title(), e.to_string()))?;
        self.write("installers.json", &leads)?;
        self.write("appstream.xml.gz", &bytes)?;
        self.write("stamp", stamp.as_bytes())
    }

    pub fn lead(&self, id: &str) -> Result<Lead, Error> {
        let path = self.folder.join("installers.json");
        let unknown = || Error::Unknown(id.to_owned(), self.source.title());
        let bytes = match fs::read(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Err(unknown()),
            read => read.map_err(|e| Error::File(path.clone(), e))?,
        };
        let mut leads: BTreeMap<String, Lead> = serde_json::from_slice(&bytes)
            .map_err(|e| Error::Unexpected(self.source.title(), e.to_string()))?;
        leads.remove(id).ok_or_else(unknown)
    }

    /// In one step, so nobody reads half a list.
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let path = self.folder.join(name);
        let new = self.folder.join(format!(".{name}.new"));
        fs::write(&new, bytes)
            .and_then(|()| fs::rename(&new, &path))
            .map_err(|e| Error::File(path, e))
    }
}
