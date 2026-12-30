//! LosOS cloud, which answers at the box's own root as Nextcloud's apps
//! expect (`/remote.php`, `/ocs`): signing in for an app password, and the
//! WebDAV requests a run makes.
//!
//! Files go under `Backups/<computer>/` in the person's own files, at their
//! path in the home, with their modification time (`X-OC-MTime`). A file
//! deleted from the home is deleted there too, and lands in LosOS cloud's
//! trash, which with the old versions LosOS cloud keeps of every file that
//! changed is how an older copy comes back. A file larger than
//! [`CHUNKED_ABOVE`] goes up in chunks (Nextcloud's chunked upload v2),
//! since the box's web server takes a request of at most 512 MiB.

use std::{fs, io::Read, path::Path};

use base64::Engine;

use crate::{encode_path, encode_segment, Error};

mod account;
mod chunked;

pub use account::{sign_in, sign_out};
pub use chunked::CHUNK;

/// Files larger than this are uploaded in chunks.
pub const CHUNKED_ABOVE: u64 = 128 << 20;

/// The folder in the person's files that backups go into.
pub const FOLDER: &str = "Backups";

/// `Basic` authorization for `login` and `secret`.
#[must_use]
pub fn basic(login: &str, secret: &str) -> String {
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{login}:{secret}"))
    )
}

/// LosOS cloud's address on `box_name`.
#[must_use]
pub fn base(box_name: &str) -> String {
    format!("https://{box_name}")
}

/// A person's files in LosOS cloud, under `Backups/<computer>`.
pub struct Cloud<'a> {
    agent: &'a ureq::Agent,
    base: String,
    user: String,
    auth: String,
    /// `Backups/<computer>`, encoded.
    root: String,
}

impl<'a> Cloud<'a> {
    /// The files of `user`, signed in as `login` with `app_password`, for
    /// the computer named `host`.
    #[must_use]
    pub fn new(
        agent: &'a ureq::Agent,
        base: String,
        login: &str,
        user: &str,
        app_password: &str,
        host: &str,
    ) -> Self {
        Self {
            agent,
            base,
            user: user.to_owned(),
            auth: basic(login, app_password),
            root: format!("{}/{}", encode_segment(FOLDER), encode_segment(host)),
        }
    }

    /// The WebDAV URL of `rel`, a path relative to the home.
    #[must_use]
    pub fn url(&self, rel: &str) -> String {
        let mut url = format!(
            "{}/remote.php/dav/files/{}/{}",
            self.base,
            encode_segment(&self.user),
            self.root
        );
        if !rel.is_empty() {
            url.push('/');
            url.push_str(&encode_path(rel));
        }
        url
    }

    fn request(&self, method: &str, url: &str) -> ureq::Request {
        self.agent
            .request(method, url)
            .set("Authorization", &self.auth)
    }

    /// Makes `Backups` and `Backups/<computer>` if they are not there.
    ///
    /// # Errors
    /// When the box cannot be reached or refuses to make one.
    pub fn prepare(&self) -> Result<(), Error> {
        let folder = format!(
            "{}/remote.php/dav/files/{}/{}",
            self.base,
            encode_segment(&self.user),
            encode_segment(FOLDER)
        );
        self.mkcol_url(&folder)?;
        self.mkcol_url(&self.url(""))
    }

    fn mkcol_url(&self, url: &str) -> Result<(), Error> {
        match self.request("MKCOL", url).call() {
            // 405: it is already there.
            Ok(_) | Err(ureq::Error::Status(405, _)) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Makes the folder `rel`, whose parent is there.
    ///
    /// # Errors
    /// When the box cannot be reached or refuses to make it.
    pub fn mkcol(&self, rel: &str) -> Result<(), Error> {
        self.mkcol_url(&self.url(rel))
    }

    /// Deletes `rel`, a file or a folder with everything in it.
    ///
    /// # Errors
    /// When the box cannot be reached or refuses. `rel` may be gone already.
    pub fn delete(&self, rel: &str) -> Result<(), Error> {
        match self.request("DELETE", &self.url(rel)).call() {
            Ok(_) | Err(ureq::Error::Status(404, _)) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// Uploads `path` as `rel`, `size` bytes changed at `mtime` (seconds),
    /// in one request or, when large, in chunks.
    ///
    /// # Errors
    /// When the file cannot be read, or the box is out of reach or refuses it.
    pub fn put(&self, rel: &str, path: &Path, size: u64, mtime: i64) -> Result<(), Error> {
        if size > CHUNKED_ABOVE {
            return self.put_chunked(rel, path, size, mtime);
        }
        let file = fs::File::open(path)?;
        self.request("PUT", &self.url(rel))
            .set("Content-Length", &size.to_string())
            .set("X-OC-MTime", &mtime.to_string())
            .send(file.take(size))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_go_under_backups_and_the_computer() {
        let agent = ureq::agent();
        let cloud = Cloud::new(
            &agent,
            base("mattbox.local"),
            "matus@example.com",
            "matus",
            "x",
            "losos desktop",
        );
        assert_eq!(
            cloud.url("Documents/a b.txt"),
            "https://mattbox.local/remote.php/dav/files/matus/Backups/losos%20desktop/Documents/a%20b.txt"
        );
        assert_eq!(
            cloud.url(""),
            "https://mattbox.local/remote.php/dav/files/matus/Backups/losos%20desktop"
        );
        assert_eq!(basic("a", "b"), "Basic YTpi");
    }
}
