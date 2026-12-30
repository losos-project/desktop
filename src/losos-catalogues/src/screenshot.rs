//! A screenshot of an app, downloaded when the Store shows it.

use std::{fs, path::PathBuf};

use crate::{digest::Digest, error::Error, http::Client, icon::Icon, source::Source};

pub struct Screenshot;

enum Kept {
    /// How many files are kept, a megabyte or so each.
    Files = 40,
}

impl Screenshot {
    /// The file that has the one at `address`, as the app's page gave it.
    pub fn file(client: &Client, source: Source, address: &str) -> Result<PathBuf, Error> {
        let folder = Icon::cache().join("screenshots");
        let name = Digest::of(address.as_bytes()).to_string();
        let path = folder.join(&name);
        if path.exists() {
            return Ok(path);
        }
        if !Self::is_of(source, address) {
            let what = "A screenshot at that address".to_owned();
            return Err(Error::Unknown(what, source.title()));
        }
        // Google makes any size, and sends a small one when it isn't told.
        let size = if source == Source::Play { "=w1280" } else { "" };
        let bytes = client.get(&format!("{address}{size}"), 16)?;
        if fs::read_dir(&folder).is_ok_and(|kept| kept.count() >= Kept::Files as usize) {
            fs::remove_dir_all(&folder).map_err(|e| Error::File(folder.clone(), e))?;
        }
        Icon::keep(&folder, &name, &bytes)
    }

    /// Whether `address` is on the server that `source` has its pictures on.
    /// What a store's answer says never sends this program anywhere else.
    pub fn is_of(source: Source, address: &str) -> bool {
        let rest = address.strip_prefix("https://").unwrap_or_default();
        let host = rest.split('/').next().unwrap_or_default();
        // `?`, `#`, `@` and `:` would make another part of it the server.
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
        if !host.chars().all(is_name) {
            return false;
        }
        match source {
            Source::FDroid => host == "f-droid.org",
            Source::Izzy => host == "apt.izzysoft.de",
            Source::Play => host == "play-lh.googleusercontent.com",
            Source::AppGallery => host.ends_with(".dbankcdn.com"),
            _ => false,
        }
    }
}
